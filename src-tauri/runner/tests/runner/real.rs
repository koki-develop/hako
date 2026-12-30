//! With the real Claude Code, which is told by a server in here what to do, so
//! nobody has to be signed in and nothing is paid for. They notice when an update
//! of Claude Code changes what the runner relies on, and what the Bots do: that it
//! signs in with a token of a Claude plan, and reads the CLAUDE.md of the user. What
//! a plan pays for they cannot see (`VERSION` in `src/base/ai/claude_code.rs`).
//! `HAKO_CLAUDE_CODE` is the path of the one to try:
//!
//! ```sh
//! HAKO_CLAUDE_CODE="$(which claude)" cargo test -p hako-runner real -- --ignored
//! ```

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

use hako_runner::messages::{
    Ask, Choice, Event, INITIALIZED, NotStarted, Session, Start, What, Worker, Workers,
};
use serde_json::{Value, json};

use crate::host::{Host, ID, LIMIT, one_at_a_time};
use crate::workers::{Hako, worker};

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
/// `use <tool> <input>`, it uses that, when it is `limit`, the plan of the user is
/// used up, and else it says "fine".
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
    if told(&body)?.iter().any(|told| told == "limit") {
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
    // Two answers with one ID would be one to Claude Code.
    let number = {
        let mut asked = asked.lock().unwrap();
        asked.push(Question { signed_in, body });
        asked.len()
    };
    let (start, delta) = if let Some((name, input)) = &block {
        (
            json!({"type": "tool_use", "id": format!("toolu_{number}"), "name": name, "input": {}}),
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
            "id": format!("msg_{number}"), "type": "message", "role": "assistant", "model": "claude", "content": [],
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

/// What the model is told to do. Claude Code puts a line of its own before what no
/// person said.
fn told(question: &Value) -> Option<Vec<String>> {
    let said = last_said(question)?;
    let last = said.iter().filter_map(|text| text.lines().last());
    Some(last.map(String::from).collect())
}

/// The tool the model uses next, if any.
fn next_block(question: &Value) -> Option<(String, Value)> {
    let bash = |command: &str, leave: bool| {
        let input = json!({"command": command, "description": "test", "run_in_background": leave});
        ("Bash".to_string(), input)
    };
    told(question)?.iter().find_map(|text| {
        let (how, what) = text.split_once(' ')?;
        match how {
            "run" => Some(bash(what, false)),
            "leave" => Some(bash(what, true)),
            "use" => {
                let (tool, input) = what.split_once(' ')?;
                Some((tool.into(), serde_json::from_str(input).unwrap()))
            }
            _ => None,
        }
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
    for (has, servers) in [(true, 1), (false, 0)] {
        let host = Host::new();
        host.write("home/x", "");
        host.ask(Ask::Start(Start {
            workers: has.then(|| {
                Box::new(Workers {
                    arguments: Vec::new(),
                    logs: host.folder().join("home/.claude/projects"),
                    worktrees: host.folder().join("worktrees"),
                    known: Vec::new(),
                })
            }),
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

/// A Bot whose workers are real too, in the folder `a`, which is in a git
/// repository when it is to be.
fn team(in_repository: bool) -> (Hako, Start, Asked) {
    let host = Hako::new();
    host.write("home/x", "");
    let (start, asked) = real(&host, Session::New(ID.into()));
    host.write("a/claude.sh", &host.read("claude.sh"));
    if in_repository {
        let mut git = std::process::Command::new("sh");
        git.args([
            "-c",
            "git init -q && git -c user.name=t -c user.email=t@example.com \\
                 -c commit.gpgsign=false commit -q --allow-empty -m x",
        ])
        .current_dir(host.folder().join("a"));
        assert!(one_at_a_time(|| git.status()).unwrap().success());
    }
    let allowed = ["--allowedTools".into(), "Bash".into()];
    let start = Start {
        arguments: allowed.to_vec(),
        workers: Some(Box::new(Workers {
            arguments: allowed.to_vec(),
            logs: host.folder().join("home/.claude/projects"),
            worktrees: host.folder().join("worktrees"),
            known: Vec::new(),
        })),
        ..start
    };
    (host, start, asked)
}

fn starts_worker(host: &Hako, id: &str, prompt: &str) {
    let task = json!({"title": "t", "folder": host.folder().join("a"), "prompt": prompt});
    host.say(id, &format!("use mcp__hako__start_worker {task}"));
}

/// What the model was asked with this in what was said last. What no person said
/// is only to be seen there.
fn asked_with(asked: &Asked, part: &str) -> (String, Value) {
    let since = Instant::now();
    loop {
        for Question { body, .. } in asked.lock().unwrap().iter() {
            let said = last_said(body).unwrap().join("\n");
            if said.contains(part) && body["tools"][0].is_object() {
                return (said, body["tools"].clone());
            }
        }
        assert!(since.elapsed() < LIMIT, "nothing with {part}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn has(tools: &Value, name: &str) -> bool {
    let mut tools = tools.as_array().unwrap().iter();
    tools.any(|tool| tool["name"] == name)
}

#[test]
#[ignore = "needs Claude Code"]
fn has_a_worker_do_something_and_hears_of_it() {
    let (host, start, asked) = team(true);
    host.ask(Ask::Start(start));
    starts_worker(&host, A, "run touch made");

    let (text, of_bot) = asked_with(&asked, "<worker id=\"w1\"");
    assert!(
        text.contains("state=\"done\"") && text.contains("\nfine\n"),
        "{text}"
    );
    let mut parts = text.split(['<', '>']);
    let log = parts.find(|part| part.ends_with(".jsonl")).unwrap();
    assert!(std::fs::read_to_string(log).unwrap().contains("touch made"));
    // The answers to the user and to the worker.
    host.line("bot", r#""result":"fine""#);
    host.line("bot", r#""result":"fine""#);

    let is = host.workers(|all| all[0].begun && !all[0].working && !all[0].unread);
    let apart = is[0].works_in.clone();
    assert!(apart.join("made").exists() && !host.folder().join("a/made").exists());
    assert!(has(&of_bot, "AskUserQuestion") && has(&of_bot, "mcp__hako__stop_worker"));
    let (_, of_worker) = asked_with(&asked, "]\nrun touch made");
    for tool in [
        "AskUserQuestion",
        "ScheduleWakeup",
        "CronCreate",
        "ListAgents",
    ] {
        assert!(!has(&of_worker, tool), "{tool}");
    }

    // It goes on where it was.
    host.ask_in("bot/w1", Ask::Stop);
    host.ended("bot/w1");
    host.say_to("bot/w1", B, "run touch more");
    asked_with(&asked, "The user wrote to it: run touch more");
    assert!(apart.join("more").exists());
    let messages = format!("{:?}", host.messages.borrow());
    assert!(!messages.contains("can_use_tool"));
}

#[test]
#[ignore = "needs Claude Code"]
fn lets_the_bot_know_of_a_worker_without_an_answer() {
    let (host, start, asked) = team(false);
    host.ask(Ask::Start(start));
    starts_worker(&host, A, "limit");
    host.line("bot", r#""result":"fine""#);
    host.line("bot", r#""num_turns":0"#);
    host.workers(|all| all[0].begun && !all[0].working && !all[0].unread);

    host.say(B, "hello");
    let (text, _) = asked_with(&asked, "usage limit");
    assert!(text.contains("hello"), "{text}");
}

#[test]
#[ignore = "needs Claude Code"]
fn keeps_what_a_worker_said_when_the_bot_is_stopped() {
    let (host, start, asked) = team(false);
    host.ask(Ask::Start(start));
    starts_worker(&host, A, "run sleep 1");
    host.line("bot", r#""result":"fine""#);
    host.say(B, "run sleep 60");
    host.workers(|all| all[0].unread);
    host.ask(Ask::Send {
        line: json!({"type": "control_request", "request_id": "1",
            "request": {"subtype": "interrupt", "cancel_queued": true}})
        .to_string(),
    });
    host.line("bot", r#""num_turns":0"#);
    host.workers(|all| !all[0].unread);

    // And when it no longer knows of anyone.
    host.say("0a8f5d3e-86a5-4a5f-9f43-1f6c2b0d7a03", "/clear");
    host.line("bot", r#""num_turns":0"#);
    host.line("bot", r#""num_turns":0"#);
    host.say(D, "who is there?");
    let (text, _) = asked_with(&asked, "cleared the conversation");
    assert!(
        text.contains("who is there?") && !text.contains("<worker id"),
        "{text}"
    );
}

#[test]
#[ignore = "needs Claude Code"]
fn puts_a_worker_in_the_folder_of_hako_and_keeps_it_from_the_one_of_the_user() {
    let (host, start, asked) = team(true);
    host.ask(Ask::Start(start.clone()));
    starts_worker(&host, A, "run pwd > where");
    let (told, _) = asked_with(&asked, "<worker id");
    let is = host.workers(|all| all.iter().all(|is| !is.working && is.begun));
    let apart = host.folder().join("worktrees/a");
    assert_eq!(is[0].works_in.parent(), Some(&*apart), "{told}");
    assert!(is[0].works_in.join("where").exists());
    assert!(!host.folder().join("a/.claude").exists());

    // Also once it was resumed.
    host.ask_in("bot/w1", Ask::Stop);
    host.ended("bot/w1");
    let file = host.folder().join("a/mine");
    let write = json!({"file_path": file, "content": "x"});
    host.say(
        B,
        &format!(
            "use mcp__hako__message_worker {}",
            json!({"worker": "w1", "message": format!("use Write {write}")})
        ),
    );
    host.line("bot/w1", "isolated in the worktree");
    assert!(!file.exists());
}

#[test]
#[ignore = "needs Claude Code"]
fn says_so_when_there_is_no_worktree_to_have() {
    let (host, start, asked) = team(false);
    host.write("a/.git/x", "");
    host.ask(Ask::Start(start));
    starts_worker(&host, A, "run pwd");
    asked_with(&asked, "not a git repository");
}

/// Which is while its worktree is made, too.
#[test]
#[ignore = "needs Claude Code"]
fn hears_of_a_worker_that_was_stopped_before_it_began() {
    let (host, start, asked) = team(true);
    host.ask(Ask::Start(start));
    starts_worker(&host, A, "run sleep 60");
    host.event("said", "bot/w1", |event| {
        matches!(event, Event::Said { .. }).then_some(())
    });
    let line = json!({"type": "control_request", "request_id": "1",
        "request": {"subtype": "interrupt", "cancel_queued": true}});
    let line = line.to_string();
    host.ask_in("bot/w1", Ask::Send { line });
    host.line("bot", r#""num_turns":0"#);
    host.say(B, "how is it?");
    asked_with(&asked, "stopped by the user");
}

/// The user can open its conversation while it is at work, and write in it when it is
/// long done.
#[test]
#[ignore = "needs Claude Code"]
fn has_the_user_talk_to_a_worker() {
    let (host, mut start, asked) = team(false);
    let workers = start.workers.as_mut().unwrap();
    workers.arguments.push("--include-partial-messages".into());
    host.ask(Ask::Start(start));
    starts_worker(&host, A, "run sleep 1");
    host.line("bot/w1", "content_block_delta");
    host.line("bot/w1", r#""tool_use_id""#);
    host.ask_in("bot/w1", Ask::CatchUp { after: 0 });
    let kept = host.next_of("caught", |message| match &message.what {
        What::CaughtUp {
            kept, forgotten, ..
        } => Some((format!("{kept:?}"), *forgotten)),
        _ => None,
    });
    assert!(!kept.0.contains("content_block_delta"), "{}", kept.0);
    assert!(kept.0.contains("sleep 1") && kept.1 == 0, "{}", kept.0);

    let idle = |all: &[Worker]| !all[0].working && !all[0].unread;
    host.workers(|all| all[0].begun && idle(all));
    host.ask_in("bot/w1", Ask::Stop);
    host.ended("bot/w1");
    host.ask_in(
        "bot/w1",
        Ask::Choose(Choice {
            model: Some("haiku".into()),
            effort: None,
        }),
    );
    host.say_to("bot/w1", B, "two");
    asked_with(&asked, "The user wrote to it: two");
    assert!(asked_as(&asked, "two").0.contains("haiku"));
    let ran_with = |all: &[Worker]| all[0].ran_with.model.clone().unwrap_or_default();
    host.workers(|all| idle(all) && ran_with(all).contains("haiku"));

    // Before it runs, they take something back.
    let line = |id: &str, request: Value| {
        let line = json!({"type": "control_request", "request_id": id, "request": request});
        line.to_string()
    };
    host.ask_in("bot/w1", Ask::Stop);
    host.say_to("bot/w1", C, "three");
    host.say_to("bot/w1", D, "run touch made");
    let take_back = json!({"subtype": "cancel_async_message", "message_uuid": D});
    let take_back = line("1", take_back);
    host.ask_in("bot/w1", Ask::Send { line: take_back });
    host.line("bot/w1", r#""cancelled":true"#);
    asked_with(&asked, "The user wrote to it: three");
    host.workers(idle);

    // And they stop it, and get back what they said.
    host.ask_in("bot/w1", Ask::Stop);
    host.say_to("bot/w1", E, "run touch made");
    let stop = line("2", json!({"subtype": "interrupt", "cancel_queued": true}));
    host.ask_in("bot/w1", Ask::Send { line: stop });
    let answer = host.line("bot/w1", r#""cancelled":["#);
    assert_eq!(answer["response"]["response"]["cancelled"], json!([E]));
    host.workers(idle);
    assert!(!host.folder().join("a/made").exists());
}

#[test]
#[ignore = "needs Claude Code"]
fn says_so_when_there_is_no_worker_to_go_on_with() {
    let (host, start, _) = team(false);
    let gone = Worker {
        sessions: vec![B.into()],
        ..worker(&host, 1)
    };
    let start = Start {
        workers: start.workers.map(|workers| {
            Box::new(Workers {
                known: vec![gone],
                ..*workers
            })
        }),
        ..start
    };
    host.ask(Ask::Start(start));
    host.say(
        A,
        r#"use mcp__hako__message_worker {"worker":"w1","message":"go on"}"#,
    );
    let line = host.line("bot", "tool_result").to_string();
    assert!(
        line.contains("No conversation found") && line.contains("Start another"),
        "{line}"
    );
}

/// The next time that it says what it runs with.
fn runs(host: &Host) -> (String, Option<String>) {
    loop {
        match host.happens().event {
            Event::Runs { model, effort } => return (model, effort),
            Event::Started | Event::Output { .. } => {}
            other => panic!("{other:?}"),
        }
    }
}

/// What the model was asked with last, when this was said.
fn asked_as(asked: &Asked, said: &str) -> (String, Option<String>) {
    let asked = asked.lock().unwrap();
    let Question { body, .. } = asked
        .iter()
        .rfind(|question| {
            told(&question.body)
                .unwrap()
                .iter()
                .any(|told| told == said)
        })
        .unwrap();
    let text = |value: &Value| value.as_str().map(String::from);
    (
        text(&body["model"]).unwrap(),
        text(&body["output_config"]["effort"]),
    )
}

const C: &str = "0a8f5d3e-86a5-4a5f-9f43-1f6c2b0d7a03";
const D: &str = "0a8f5d3e-86a5-4a5f-9f43-1f6c2b0d7a04";
const E: &str = "0a8f5d3e-86a5-4a5f-9f43-1f6c2b0d7a05";

/// It goes by the settings as they are now, just as a new conversation does, also
/// after it had something else. Claude Code itself does neither.
#[test]
#[ignore = "needs Claude Code"]
fn runs_with_what_the_settings_say_unless_something_was_chosen() {
    for settings in [
        json!({}),
        json!({"model": "opus", "effortLevel": "low"}),
        json!({"model": "opus", "modelSettings": {"claude-opus-5-6": {"effortLevel": "low"}}}),
        json!({"model": "opus", "env": {"ANTHROPIC_MODEL": "haiku"}}),
        json!({"env": {"CLAUDE_CODE_EFFORT_LEVEL": "low"}}),
    ] {
        let host = Host::new();
        host.write("home/.claude/settings.json", &settings.to_string());
        let (start, asked) = real(&host, Session::New(ID.into()));
        host.ask(Ask::Start(start));
        let expected = runs(&host);
        // The model that is `opus` changes with Claude Code.
        if settings["modelSettings"].is_object() {
            assert_eq!(expected.1.as_deref(), Some("low"), "{settings}");
        }
        host.say(A, "one");
        host.line_with(r#""state":"idle""#);
        assert_eq!(asked_as(&asked, "one"), expected, "{settings}");

        let chosen = Choice {
            model: Some("sonnet".into()),
            effort: Some("max".into()),
        };
        host.ask(Ask::Choose(chosen));
        let told = runs(&host);
        host.say(B, "two");
        host.line_with(r#""state":"idle""#);
        assert_eq!(asked_as(&asked, "two"), told, "{settings}");
        let (model, effort) = told;
        assert!(model.contains("sonnet"), "{model}");
        let fixed = settings["env"]["CLAUDE_CODE_EFFORT_LEVEL"].as_str();
        assert_eq!(effort.as_deref(), Some(fixed.unwrap_or("max")));
        host.ask(Ask::Choose(Choice::default()));
        host.say(C, "three");
        host.line_with(r#""state":"idle""#);
        assert_eq!(asked_as(&asked, "three"), expected, "{settings}");

        // The conversation has another model than the settings.
        host.ask(Ask::Choose(Choice {
            model: Some("sonnet".into()),
            effort: None,
        }));
        host.say(D, "four");
        host.line_with(r#""state":"idle""#);
        host.ask(Ask::Stop);
        host.end();
        let (start, asked) = real(&host, Session::Resume(ID.into()));
        host.ask(Ask::Start(start));
        host.say(E, "five");
        assert_eq!(runs(&host), expected, "{settings}");
        host.line_with(r#""state":"idle""#);
        assert_eq!(asked_as(&asked, "five"), expected, "{settings}");
        let all = format!("{:?}", host.catch_up(0).kept);
        assert!(!all.contains("hako-runner-runs"), "{all}");
    }
}

/// Claude Code answers out of order, so a choice waits for the one before to be set.
#[test]
#[ignore = "needs Claude Code"]
fn runs_with_the_last_of_many_choices() {
    let host = Host::new();
    host.write("home/.claude/settings.json", r#"{"model":"sonnet"}"#);
    let (start, asked) = real(&host, Session::New(ID.into()));
    host.ask(Ask::Start(start));
    let settled = runs(&host);
    for number in 0..10 {
        for model in ["opus", "haiku"] {
            host.ask(Ask::Choose(Choice {
                model: Some(model.into()),
                effort: Some("max".into()),
            }));
        }
        host.ask(Ask::Choose(Choice::default()));
        let said = format!("say {number}");
        host.say(
            &format!("0a8f5d3e-86a5-4a5f-9f43-1f6c2b0d7b0{number}"),
            &said,
        );
        let mut told = None;
        loop {
            match host.happens().event {
                Event::Runs { model, effort } => told = Some((model, effort)),
                Event::Output { line } if line.contains(r#""state":"idle""#) => break,
                _ => {}
            }
        }
        assert_eq!(told.as_ref(), Some(&settled));
        assert_eq!(asked_as(&asked, &said), settled);
    }
}

#[test]
#[ignore = "needs Claude Code"]
fn starts_with_what_was_chosen_and_changes_it_in_the_middle_of_an_answer() {
    let host = Host::new();
    host.write("home/x", "");
    let (start, asked) = real(&host, Session::New(ID.into()));
    host.ask(Ask::Start(Start {
        runs: Choice {
            model: Some("opus".into()),
            effort: Some("max".into()),
        },
        arguments: vec!["--allowedTools".into(), "Bash".into()],
        ..start
    }));
    let (model, effort) = runs(&host);
    assert!(model.contains("opus") && effort.as_deref() == Some("max"));
    host.say(A, "run sleep 1");
    host.line_with(r#""tool_use""#);

    // It goes on answering, whatever became of its settings.
    host.write("home/.claude/settings.json", "{");
    host.ask(Ask::Choose(Choice {
        model: Some("haiku".into()),
        effort: Some("max".into()),
    }));
    assert!(runs(&host).0.contains("haiku"));
    host.line_with(r#""state":"idle""#);
    let asked = asked.lock().unwrap();
    assert!(
        asked.last().unwrap().body["model"]
            .as_str()
            .unwrap()
            .contains("haiku")
    );
    drop(asked);

    host.say(B, "/model sonnet");
    assert!(runs(&host).0.contains("sonnet"));
}
