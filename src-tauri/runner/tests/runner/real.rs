//! With the real Claude Code, which is told by a server in here what to do, so
//! nobody has to be signed in and nothing is paid for. They notice when an update
//! of Claude Code changes what the runner relies on. `HAKO_CLAUDE_CODE` is the
//! path of the one to try:
//!
//! ```sh
//! HAKO_CLAUDE_CODE="$(which claude)" cargo test -p hako-runner real -- --ignored
//! ```

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use hako_runner::messages::{Ask, Event, NotStarted, Session, Start};
use serde_json::{Value, json};

use crate::host::{Host, ID};

/// What Claude Code asked the model so far.
type Asked = Arc<Mutex<Vec<Value>>>;

/// Stands in for the server of Anthropic. When what was said last is
/// `run <command>` or `leave <command>`, the model has it run that, and else it
/// says "fine".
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
    loop {
        let mut header = String::new();
        from.read_line(&mut header).ok()?;
        if header.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().ok()?;
        }
    }
    let mut body = vec![0; length];
    from.read_exact(&mut body).ok()?;
    if !first.starts_with("POST /v1/messages?") {
        let none = "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
        return to.write_all(none.as_bytes()).ok();
    }

    let question: Value = serde_json::from_slice(&body).ok()?;
    let block = next_block(&question);
    asked.lock().unwrap().push(question);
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

/// What the model has Bash do next, if anything, from what was said after its
/// last answer. Claude Code adds things of its own around it.
fn next_block(question: &Value) -> Option<Value> {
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
    messages
        .iter()
        .rev()
        .take_while(|message| message["role"] != "assistant")
        .flat_map(said)
        .find_map(|text| {
            let (command, leave) = match text.strip_prefix("run ") {
                Some(command) => (command, false),
                None => (text.strip_prefix("leave ")?, true),
            };
            Some(json!({
                "command": command, "description": "test", "run_in_background": leave,
            }))
        })
}

/// How Claude Code is started, with a home of its own and `serve` to ask.
fn real(host: &Host, session: Session) -> (Start, Asked) {
    let program = std::env::var("HAKO_CLAUDE_CODE").expect("HAKO_CLAUDE_CODE is its path");
    let (address, asked) = serve();
    let start = host.fake(&format!(
        "export HOME='{}/home' ANTHROPIC_BASE_URL='{address}' ANTHROPIC_API_KEY=none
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
    let asked = asked.lock().unwrap().last().unwrap()["messages"].to_string();
    assert!(asked.contains("run touch made"), "{asked}");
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
        while host.read("alive").is_empty() {
            thread::sleep(Duration::from_millis(50));
        }
        assert!(is_alive(&host));

        host.ask(Ask::Stop);
        let ended = host.end();
        assert_eq!((ended.cut_off, ended.background), expected, "{ended:?}");
        assert!(!is_alive(&host), "{how}: the command goes on");
    }
}
