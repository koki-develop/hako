//! With the real Claude Code, which is told by a server in here what to do, so
//! nobody has to be signed in and nothing is paid for. They notice when an update
//! of Claude Code changes what the runner relies on, and what the Bots do: that it
//! signs in with a token of a Claude plan, and reads the CLAUDE.md of the user. What
//! a plan pays for they cannot see (`VERSION` in `src/bots/claude_code.rs`).
//! `HAKO_CLAUDE_CODE` is the path of the one to try:
//!
//! ```sh
//! HAKO_CLAUDE_CODE="$(which claude)" cargo test -p hako-runner real -- --ignored
//! ```

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, UNIX_EPOCH};

use hako_runner::messages::{Ask, Event, INITIALIZED, NotStarted, Session, Start};
use serde_json::{Value, json};

use crate::host::{Host, ID};

/// Signs in with a Claude plan, as `claude setup-token` would have it. Made up, and
/// sent to the server in here alone.
const TOKEN: &str = "made-up-for-tests";

/// What Claude Code asked the model so far.
type Asked = Arc<Mutex<Vec<Question>>>;

struct Question {
    /// The `Authorization` it came with.
    signed_in: String,
    body: Value,
}

/// Stands in for the server of Anthropic. When what was said last is
/// `run <command>` or `leave <command>`, the model has it run that, when it is
/// `limit`, the plan of the user is used up, and else it says "fine".
fn serve() -> (String, Asked) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Asked::default();
    let all = asked.clone();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let asked = asked.clone();
            thread::spawn(move || answer(stream, &asked));
        }
    });
    (address, all)
}

fn answer(stream: TcpStream, asked: &Asked) -> Option<()> {
    let mut from = BufReader::new(stream.try_clone().ok()?);
    let mut to = stream;
    let mut first = String::new();
    from.read_line(&mut first).ok()?;
    let mut length = 0;
    let mut signed_in = String::new();
    loop {
        let mut header = String::new();
        from.read_line(&mut header).ok()?;
        if header.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            match name.to_ascii_lowercase().as_str() {
                "content-length" => length = value.trim().parse().ok()?,
                "authorization" => signed_in = value.trim().into(),
                _ => {}
            }
        }
    }
    let mut body = vec![0; length];
    from.read_exact(&mut body).ok()?;
    if !first.starts_with("POST /v1/messages?") {
        let none = "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
        return to.write_all(none.as_bytes()).ok();
    }

    let body: Value = serde_json::from_slice(&body).ok()?;
    if last_said(&body)?.iter().any(|text| text == "limit") {
        let error =
            json!({"type": "error", "error": {"type": "rate_limit_error", "message": "used up"}})
                .to_string();
        let reset = UNIX_EPOCH.elapsed().ok()?.as_secs() + 3600;
        let limited = format!(
            "HTTP/1.1 429 Too Many Requests\r\ncontent-type: application/json\r\n\
             content-length: {}\r\nconnection: close\r\n\
             anthropic-ratelimit-unified-status: rejected\r\n\
             anthropic-ratelimit-unified-representative-claim: five_hour\r\n\
             anthropic-ratelimit-unified-reset: {reset}\r\n\r\n{error}",
            error.len()
        );
        return to.write_all(limited.as_bytes()).ok();
    }
    let block = next_block(&body);
    asked.lock().unwrap().push(Question { signed_in, body });
    let (start, delta) = if let Some(input) = &block {
        (
            json!({"type": "tool_use", "id": "toolu_1", "name": "Bash", "input": {}}),
            json!({"type": "input_json_delta", "partial_json": input.to_string()}),
        )
    } else {
        (
            json!({"type": "text", "text": ""}),
            json!({"type": "text_delta", "text": "fine"}),
        )
    };
    let stop = if block.is_some() {
        "tool_use"
    } else {
        "end_turn"
    };
    let events = [
        json!({"type": "message_start", "message": {
            "id": "msg_1", "type": "message", "role": "assistant", "model": "claude", "content": [],
            "stop_reason": null, "stop_sequence": null,
            "usage": {"input_tokens": 1, "output_tokens": 1},
        }}),
        json!({"type": "content_block_start", "index": 0, "content_block": start}),
        json!({"type": "content_block_delta", "index": 0, "delta": delta}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "message_delta", "delta": {"stop_reason": stop, "stop_sequence": null},
            "usage": {"output_tokens": 1}}),
        json!({"type": "message_stop"}),
    ];
    let mut text = String::from(
        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n",
    );
    for event in events {
        let name = event["type"].as_str()?;
        text.push_str(&format!("event: {name}\ndata: {event}\n\n"));
    }
    to.write_all(text.as_bytes()).ok()
}

/// What was said after the last answer of the model. Claude Code adds things of
/// its own around it.
fn last_said(question: &Value) -> Option<Vec<String>> {
    let said = |message: &Value| match &message["content"] {
        Value::String(text) => vec![text.clone()],
        blocks => blocks
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|block| block["text"].as_str().map(String::from))
            .collect(),
    };
    let messages = question["messages"].as_array()?;
    Some(
        messages
            .iter()
            .rev()
            .take_while(|message| message["role"] != "assistant")
            .flat_map(said)
            .collect(),
    )
}

/// What the model has Bash do next, if anything.
fn next_block(question: &Value) -> Option<Value> {
    last_said(question)?.iter().find_map(|text| {
        let (command, leave) = match text.strip_prefix("run ") {
            Some(command) => (command, false),
            None => (text.strip_prefix("leave ")?, true),
        };
        Some(json!({
            "command": command, "description": "test", "run_in_background": leave,
        }))
    })
}

/// How Claude Code is started, with a home of its own and `serve` to ask. That is
/// its proxy too, which lets nothing through: were it to ask Anthropic, nothing
/// would leave this machine.
fn real(host: &Host, session: Session) -> (Start, Asked) {
    let program = std::env::var("HAKO_CLAUDE_CODE").expect("HAKO_CLAUDE_CODE is its path");
    let (address, asked) = serve();
    let start = host.fake(&format!(
        "unset ANTHROPIC_API_KEY ANTHROPIC_AUTH_TOKEN CLAUDE_CONFIG_DIR
        export HOME='{}/home' ANTHROPIC_BASE_URL='{address}' CLAUDE_CODE_OAUTH_TOKEN={TOKEN}
        export https_proxy='{address}' no_proxy=127.0.0.1 NO_PROXY=127.0.0.1
        export CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1
        exec '{program}' \"$@\"",
        host.folder().display()
    ));
    let start = Start {
        path: std::env::var("PATH").unwrap(),
        session,
        ..start
    };
    (start, asked)
}

fn new(host: &Host) -> Start {
    real(host, Session::New(ID.into())).0
}

/// The IDs of what is said.
const A: &str = "0a8f5d3e-86a5-4a5f-9f43-1f6c2b0d7a01";
const B: &str = "0a8f5d3e-86a5-4a5f-9f43-1f6c2b0d7a02";

#[test]
#[ignore = "needs Claude Code"]
fn asks_first_answers_and_remembers_when_it_is_resumed() {
    let host = Host::new();
    host.write("home/x", "");
    host.ask(Ask::Start(new(&host)));
    host.say(A, "run touch made");

    let question = host.line_with(r#""subtype":"can_use_tool""#);
    let Event::Output { line } = &question.event else {
        panic!();
    };
    let question: Value = serde_json::from_str(line).unwrap();
    assert_eq!(host.catch_up(0).unanswered.len(), 1);
    assert!(!host.folder().join("made").exists());
    host.ask(Ask::Send {
        line: json!({"type": "control_response", "response": {
            "subtype": "success",
            "request_id": question["request_id"],
            "response": {"behavior": "allow", "updatedInput": question["request"]["input"]},
        }})
        .to_string(),
    });
    host.line_with(r#""subtype":"success""#);
    host.line_with(r#""state":"idle""#);
    assert!(host.folder().join("made").exists());

    host.ask(Ask::Stop);
    let ended = host.end();
    assert!(
        ended.asked && !ended.cut_off && !ended.background,
        "{ended:?}"
    );

    let (start, asked) = real(&host, Session::Resume(ID.into()));
    host.ask(Ask::Start(start));
    host.say(B, "what was it?");
    host.line_with(r#""type":"result""#);
    let asked = asked.lock().unwrap().last().unwrap().body["messages"].to_string();
    assert!(asked.contains("run touch made"), "{asked}");
}

/// What Claude Code says to a "hello" at its end, and what it asked for that.
fn greeted(arguments: &[&str]) -> (String, Asked) {
    let host = Host::new();
    host.write("home/.claude/CLAUDE.md", "The user likes tea.");
    host.write("CLAUDE.md", "The project is a boat.");
    let (start, asked) = real(&host, Session::New(ID.into()));
    host.ask(Ask::Start(Start {
        arguments: arguments.iter().map(ToString::to_string).collect(),
        ..start
    }));
    host.say(A, "hello");
    let Event::Output { line } = host.line_with(r#""type":"result""#).event else {
        panic!();
    };
    (line, asked)
}

/// When this fails, `--print` may have become `--bare`, which does neither. The
/// Bots cannot work in such a version.
#[test]
#[ignore = "needs Claude Code"]
fn uses_the_plan_of_the_user_and_reads_their_instructions() {
    let (said, asked) = greeted(&[]);

    let asked = asked.lock().unwrap();
    let question = asked.last().unwrap_or_else(|| panic!("{said}"));
    assert_eq!(question.signed_in, format!("Bearer {TOKEN}"));
    let body = question.body.to_string();
    assert!(body.contains("The user likes tea."), "{body}");
    assert!(body.contains("The project is a boat."), "{body}");
}

/// So the test above does notice it. When this fails, `--bare` has changed. What it
/// says of the sign-in depends on where it runs.
#[test]
#[ignore = "needs Claude Code"]
fn does_not_use_the_plan_of_the_user_when_it_is_bare() {
    let (said, asked) = greeted(&["--bare"]);

    assert!(said.contains(r#""is_error":true"#), "{said}");
    assert!(asked.lock().unwrap().is_empty());
}

#[test]
#[ignore = "needs Claude Code"]
fn connects_to_the_tools_of_hako_and_says_which_models_there_are() {
    for (tools, servers) in [(true, 1), (false, 0)] {
        let host = Host::new();
        host.write("home/x", "");
        host.ask(Ask::Start(Start {
            tools,
            ..new(&host)
        }));
        host.say(A, "hello");

        let read = |part| {
            let Event::Output { line } = host.line_with(part).event else {
                panic!();
            };
            serde_json::from_str::<Value>(&line).unwrap()
        };
        let begun = read(INITIALIZED);
        assert!(begun["response"]["response"]["models"][0]["value"].is_string());
        let of_hako: Vec<Value> = read(r#""subtype":"init""#)["mcp_servers"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|server| server["name"] == "hako")
            .cloned()
            .collect();
        assert_eq!(of_hako.len(), servers, "{of_hako:?}");
        assert!(of_hako.iter().all(|server| server["status"] == "connected"));
        host.line_with(r#""state":"idle""#);

        let caught = host.catch_up(0);
        assert!(caught.unanswered.is_empty());
        assert!(!format!("{:?}", caught.kept).contains("jsonrpc"));
    }
}

/// It would wait for hours, and go on by itself once the limit is over.
#[test]
#[ignore = "needs Claude Code"]
fn ends_its_answer_when_the_plan_is_used_up() {
    let host = Host::new();
    host.write("home/x", "");
    host.ask(Ask::Start(new(&host)));
    host.say(A, "limit");

    let Event::Output { line } = host.line_with(r#""type":"result""#).event else {
        panic!();
    };
    assert!(
        line.contains(r#""api_error":"usage_limit_reached""#),
        "{line}"
    );
}

#[test]
#[ignore = "needs Claude Code"]
fn goes_by_what_it_is_told_to_be_when_it_is_resumed() {
    let host = Host::new();
    host.write("home/x", "");
    let told = |start: Start, what: &str| Start {
        arguments: vec!["--append-system-prompt".into(), what.into()],
        ..start
    };
    host.ask(Ask::Start(told(new(&host), "You are the first.")));
    host.say(A, "hello");
    host.line_with(r#""state":"idle""#);
    host.ask(Ask::Stop);
    host.end();

    let (start, asked) = real(&host, Session::Resume(ID.into()));
    host.ask(Ask::Start(told(start, "You are the second.")));
    host.say(B, "hello");
    host.line_with(r#""type":"result""#);
    let system = asked.lock().unwrap().last().unwrap().body["system"].to_string();
    assert!(system.contains("the second") && !system.contains("the first"));
}

/// What no person said may not come back as said, as everything else does.
#[test]
#[ignore = "needs Claude Code"]
fn knows_that_it_got_to_what_no_person_said() {
    let host = Host::new();
    host.write("home/x", "");
    host.ask(Ask::Start(new(&host)));
    host.ask(Ask::Send {
        line: json!({"type": "user", "message": {"role": "user", "content": "done"},
            "parent_tool_use_id": null, "uuid": A, "isSynthetic": true, "client_composed": true})
        .to_string(),
    });
    host.line_with(r#""type":"result""#);
    host.line_with(r#""state":"idle""#);

    host.ask(Ask::Stop);
    assert!(!host.end().cut_off);
}

#[test]
#[ignore = "needs Claude Code"]
fn says_which_settings_it_cannot_read() {
    for (file, text, path) in [
        (
            "home/.claude/settings.json",
            r#"{"permissions":{"defaultMode":"new"}}"#,
            "permissions.defaultMode",
        ),
        (
            ".claude/settings.json",
            r#"{"cleanupPeriodDays":"soon"}"#,
            "cleanupPeriodDays",
        ),
        (".claude/settings.local.json", "{", ""),
    ] {
        let host = Host::new();
        host.write(file, text);
        host.ask(Ask::Start(new(&host)));

        let NotStarted::Settings(unread) = host.does_not_start() else {
            panic!("{file}");
        };
        assert_eq!(unread.len(), 1, "{unread:?}");
        assert!(unread[0].file.ends_with(file), "{unread:?}");
        assert_eq!(unread[0].path, path);
    }

    let host = Host::new();
    host.write("home/.claude.json", "{");
    host.ask(Ask::Start(new(&host)));
    let NotStarted::Other(why) = host.does_not_start() else {
        panic!();
    };
    assert!(why.contains(".claude.json"), "{why}");
}

#[test]
#[ignore = "needs Claude Code"]
fn says_so_when_there_is_nothing_to_resume() {
    let host = Host::new();
    host.write("home/x", "");
    host.ask(Ask::Start(real(&host, Session::Resume(ID.into())).0));

    let NotStarted::Other(why) = host.does_not_start() else {
        panic!();
    };
    assert!(why.contains("No conversation found"), "{why}");
}

#[test]
#[ignore = "needs Claude Code"]
fn knows_that_what_it_was_told_to_drop_was_not_cut_off() {
    let host = Host::new();
    host.write("home/x", "");
    host.ask(Ask::Start(Start {
        arguments: vec!["--allowedTools".into(), "Bash".into()],
        ..new(&host)
    }));
    host.say(A, "run sleep 60");
    host.line_with(r#""tool_use""#);
    host.say(B, "and then");
    host.line_with(r#""queued""#);
    host.ask(Ask::Send {
        line: json!({"type": "control_request", "request_id": "1",
            "request": {"subtype": "interrupt", "cancel_queued": true}})
        .to_string(),
    });
    host.line_with(r#""state":"idle""#);

    host.ask(Ask::Stop);
    assert!(!host.end().cut_off);
}

/// Whether the command that is told to write to `alive` now and then still does.
fn is_alive(host: &Host) -> bool {
    let before = host.read("alive").len();
    thread::sleep(Duration::from_millis(500));
    host.read("alive").len() > before
}

#[test]
#[ignore = "needs Claude Code"]
fn stops_what_it_runs_and_says_what_was_cut_off() {
    for (how, expected) in [("run", (true, false)), ("leave", (false, true))] {
        let host = Host::new();
        host.write("home/x", "");
        host.ask(Ask::Start(Start {
            arguments: vec!["--allowedTools".into(), "Bash".into()],
            ..new(&host)
        }));
        host.say(
            A,
            &format!("{how} while :; do echo x >>alive; sleep 0.1; done"),
        );
        if how == "leave" {
            host.line_with(r#""state":"idle""#);
        }
        host.written("alive");
        assert!(is_alive(&host));

        host.ask(Ask::Stop);
        let ended = host.end();
        assert_eq!((ended.cut_off, ended.background), expected, "{ended:?}");
        assert!(!is_alive(&host), "{how}: the command goes on");
    }
}
