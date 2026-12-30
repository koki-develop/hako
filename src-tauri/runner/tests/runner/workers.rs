//! A Bot and its workers, all fake. Each worker does what is in the `claude.sh` of
//! its folder.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::ops::{Deref, DerefMut};
use std::os::unix::fs::symlink;
use std::time::{Duration, Instant};

use hako_runner::Said;
use hako_runner::messages::{
    Ask, Choice, Ended, Event, Message, NotStarted, Session, Start, What, Worker, Workers,
};
use serde_json::{Value, json};

use crate::host::{Host, ID, LIMIT};

/// A worker that answers each time with what it was told.
const ECHO: &str = r#"settings; echo "$@" >>arguments; pwd >>started
    while hears; do n=$((n + 1)); answers "answer $n"; done"#;

/// The rest of a Bot, which only listens.
pub const LISTENS: &str = "while hears; do answers ok; done";

/// Starts a worker in the folder of this name.
fn starts(host: &Host, folder: &str) -> String {
    let task = json!({"title": folder, "folder": host.folder().join(folder), "prompt": "do it"});
    format!("calls start_worker '{task}'\n")
}

/// One that has workers has a conversation to go on with too.
pub fn bot(host: &Host, script: &str, known: Vec<Worker>) -> Start {
    let session = if known.is_empty() {
        Session::New(ID.into())
    } else {
        Session::Resume(ID.into())
    };
    Start {
        session,
        workers: Some(Box::new(Workers {
            arguments: vec!["--model".into(), "opus".into()],
            logs: host.folder().join("projects"),
            worktrees: host.folder().join("worktrees"),
            known,
        })),
        ..host.fake(script)
    }
}

/// Hako, which looks at each conversation, and at each kind of thing in it, by
/// itself: a Bot and its workers say things in no set order.
pub struct Hako {
    host: Host,
    pub messages: RefCell<Vec<Message>>,
    /// How far it has looked for each.
    seen: RefCell<HashMap<String, usize>>,
}

impl Deref for Hako {
    type Target = Host;

    fn deref(&self) -> &Host {
        &self.host
    }
}

impl DerefMut for Hako {
    fn deref_mut(&mut self) -> &mut Host {
        &mut self.host
    }
}

impl Hako {
    pub fn new() -> Hako {
        Hako {
            host: Host::new(),
            messages: RefCell::default(),
            seen: RefCell::default(),
        }
    }

    /// Starts a Bot that has these workers once it was told something, and does
    /// this after that.
    pub fn with(workers: &[(&str, &str)], then: &str) -> Hako {
        let host = Hako::new();
        let mut script = String::from("settings; hears\n");
        for (folder, does) in workers {
            host.write(&format!("{folder}/claude.sh"), does);
            script.push_str(&starts(&host, folder));
        }
        script.push_str(then);
        host.ask(Ask::Start(bot(&host, &script, Vec::new())));
        host.say("u1", "go");
        host
    }

    /// The next of this kind.
    pub fn next_of<T>(&self, kind: &str, is: impl Fn(&Message) -> Option<T>) -> T {
        let mut at = self.seen.borrow().get(kind).copied().unwrap_or(0);
        loop {
            if at == self.messages.borrow().len() {
                self.messages.borrow_mut().push(self.host.message());
            }
            let found = is(&self.messages.borrow()[at]);
            at += 1;
            if let Some(found) = found {
                self.seen.borrow_mut().insert(kind.into(), at);
                return found;
            }
        }
    }

    pub fn event<T>(&self, kind: &str, conversation: &str, is: impl Fn(&Event) -> Option<T>) -> T {
        self.next_of(kind, |message| match &message.what {
            What::Happened(numbered) if message.conversation == conversation => is(&numbered.event),
            _ => None,
        })
    }

    /// The next line in this conversation with this in it.
    pub fn line(&self, conversation: &str, part: &str) -> Value {
        self.event(conversation, conversation, |event| {
            line(event).filter(|line| line.to_string().contains(part))
        })
    }

    /// What the Bot hears of its workers next, and whether it is to answer.
    pub fn letter(&self) -> (String, bool) {
        let said = self.event("letters", "bot", |event| {
            line(event).filter(|line| line["isSynthetic"] == true)
        });
        assert_eq!(said["client_composed"], true);
        let text = said["message"]["content"].as_str().unwrap().to_string();
        (text, said["shouldQuery"] != false)
    }

    /// Whether the Bot heard of a worker, besides in the answers of tools.
    pub fn has_letter(&self) -> bool {
        let messages = self.messages.borrow();
        let mut of_bot = messages.iter().filter(|said| said.conversation == "bot");
        of_bot.any(|message| format!("{message:?}").contains("isSynthetic"))
    }

    /// The answer of the next tool, with all that comes with it, and whether it is an error.
    pub fn told(&self) -> (String, bool) {
        let told = self.event("tools", "bot", |event| {
            line(event).filter(|line| line["type"] == "told")
        });
        let result = &told["answer"]["response"]["response"]["mcp_response"]["result"];
        let texts = result["content"].as_array().unwrap().iter();
        let texts: Vec<_> = texts.map(|part| part["text"].as_str().unwrap()).collect();
        (texts.join("\n\n"), result["isError"] == true)
    }

    /// The workers once this is so of them.
    pub fn workers(&self, are: impl Fn(&[Worker]) -> bool) -> Vec<Worker> {
        self.event("workers", "bot", |event| match event {
            Event::Workers(workers) if are(workers) => Some(workers.clone()),
            _ => None,
        })
    }

    pub fn ended(&self, conversation: &str) -> Ended {
        self.event("ends", conversation, |event| match event {
            Event::Ended(ended) => Some(ended.clone()),
            _ => None,
        })
    }

    /// Waits until all that was asked is done.
    pub fn is_heard(&self, conversation: &str) {
        self.ask_in(conversation, Ask::CatchUp { after: u64::MAX });
        self.next_of("answers", |message| {
            matches!(message.what, What::CaughtUp { .. }).then_some(())
        });
    }

    pub fn say_to(&self, conversation: &str, id: &str, text: &str) {
        self.ask_in(
            conversation,
            Ask::Send {
                line: json!({"type": "user", "message": {"role": "user", "content": text},
                    "parent_tool_use_id": null, "uuid": id})
                .to_string(),
            },
        );
    }
}

pub fn line(event: &Event) -> Option<Value> {
    let Event::Output { line } = event else {
        return None;
    };
    serde_json::from_str(line).ok()
}

pub fn worker(host: &Host, number: u64) -> Worker {
    Worker {
        number,
        title: format!("t{number}"),
        prompt: "do it".into(),
        folder: host.folder().join("a"),
        works_in: host.folder().join("a"),
        sessions: vec![format!("s{number}")],
        worked: 5000,
        begun: true,
        working: false,
        cut_off: false,
        unread: false,
        stopped: false,
        chosen: Choice::default(),
        ran_with: Choice::default(),
    }
}

#[test]
fn answers_for_the_tools_and_tells_nobody() {
    let host = Hako::new();
    host.ask(Ask::Start(bot(
        &host,
        r#"settings
        for message in \
          '{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-11-25"}}' \
          '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
          '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' \
          '{"jsonrpc":"2.0","id":"p","method":"ping"}' \
          '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"start_worker","arguments":{"title":"x \ud83d"}}}' \
          '{"jsonrpc":"2.0","id":3,"method":"resources/list"}'
        do
          asks_hako m1 "$message"
          echo "$answer" >>answers
          # What it is sent comes back.
          say "$answer"
        done
        say '{"type":"control_request","request_id":"q1","request":{"subtype":"can_use_tool","input":{}}}'
        stay"#,
        Vec::new(),
    )));

    let question = host.line_with("");
    assert_eq!(question.number, 2, "{question:?}");
    assert_eq!(host.catch_up(0).unanswered, [question]);

    let answers: Vec<Value> = host
        .read("answers")
        .lines()
        .map(|line| {
            let answer: Value = serde_json::from_str(line).unwrap();
            assert_eq!(answer["type"], "control_response");
            assert_eq!(answer["response"]["subtype"], "success");
            assert_eq!(answer["response"]["request_id"], "m1");
            answer["response"]["response"]["mcp_response"].clone()
        })
        .collect();
    let [begun, heard, tools, ping, called, unknown] = &answers[..] else {
        panic!("{answers:?}");
    };
    assert_eq!(begun["id"], 0);
    assert_eq!(begun["result"]["protocolVersion"], "2025-11-25");
    assert_eq!(begun["result"]["capabilities"], json!({"tools": {}}));
    assert_eq!(begun["result"]["serverInfo"]["name"], "hako");
    assert_eq!(heard["result"], json!({}));
    assert_eq!(tools["id"], 1);
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| {
            assert_eq!(tool["_meta"]["anthropic/alwaysLoad"], true);
            tool["name"].as_str().unwrap()
        })
        .collect();
    assert_eq!(
        names,
        [
            "start_worker",
            "message_worker",
            "stop_worker",
            "list_bots",
            "create_bot",
            "update_bot",
            "message_bot",
            "list_schedules",
            "create_schedule",
            "update_schedule",
            "delete_schedule"
        ]
    );
    assert_eq!((&ping["id"], &ping["result"]), (&json!("p"), &json!({})));
    assert_eq!(
        (&called["id"], &called["result"]["isError"]),
        (&json!(2), &json!(true))
    );
    assert_eq!(
        (&unknown["id"], &unknown["error"]["code"]),
        (&json!(3), &json!(-32601))
    );
}

#[test]
fn starts_a_worker_with_what_the_bot_has_and_what_is_for_workers() {
    let host = Hako::with(&[("a", ECHO)], "echo \"$@\" >arguments; answers ok");
    let name = "bot/w1";
    let (id, text) = host.event(name, name, |event| match event {
        Event::Said { id, text } => Some((id.clone(), text.clone())),
        _ => None,
    });
    assert_eq!(text, "do it");
    let heard = host.line(name, "do it");
    assert_eq!(
        (&heard["uuid"], &heard["isSynthetic"]),
        (&json!(id), &json!(true))
    );

    let of_worker = host.written("a/arguments");
    assert!(of_worker.contains("--model opus"), "{of_worker}");
    assert!(
        of_worker.contains("--disallowedTools ScheduleWakeup,CronCreate,AskUserQuestion"),
        "{of_worker}"
    );
    assert!(!of_worker.contains("mcp__hako"), "{of_worker}");
    assert!(
        of_worker.contains(r#""crossSessionInbound":"refuse""#),
        "{of_worker}"
    );
    let of_bot = host.written("arguments");
    // What it does with the Bots besides listing them is for the check of auto mode, and so is
    // what it is to do later.
    let tools = [
        "start_worker",
        "message_worker",
        "stop_worker",
        "list_bots",
        "list_schedules",
        "delete_schedule",
    ];
    let tools = tools.map(|name| format!("mcp__hako__{name}")).join(",");
    let ends = format!("--allowedTools {tools} --disallowedTools CronCreate");
    assert!(of_bot.trim_end().ends_with(&ends), "{of_bot}");
}

#[test]
fn has_the_bot_answer_when_a_worker_is_done() {
    let host = Hako::with(&[("a", ECHO)], &format!("answers started\n{LISTENS}"));
    let (text, error) = host.told();
    assert!(text.starts_with("w1 was started") && !error, "{text}");

    let (text, wakes) = host.letter();
    assert!(wakes);
    let folder = host.folder().join("a");
    assert_eq!(
        text,
        format!(
            "<worker id=\"w1\" title=\"a\" state=\"done\" folder=\"{}\">\nanswer 1\n</worker>",
            folder.display()
        )
    );
    let [is] = &host.workers(|all| all[0].begun && !all[0].working && !all[0].unread)[..] else {
        panic!();
    };
    assert!(is.begun && !is.working && !is.stopped, "{is:?}");
    assert_eq!((&is.folder, &is.works_in), (&folder, &folder));
}

/// All at once, once it is done, in the order they came.
#[test]
fn does_not_interrupt_a_bot_that_is_at_work() {
    let done_after = |file: &str| {
        format!("settings; hears; awaits ../{file}; answers done; touch ../{file}x; stay")
    };
    let host = Hako::with(
        &[
            ("a", &done_after("2")),
            ("b", &done_after("1")),
            ("c", &done_after("3")),
        ],
        &format!("awaits go; answers ok\n{LISTENS}"),
    );
    for _ in 0..3 {
        host.told();
    }
    for (name, file) in [("bot/w2", "1"), ("bot/w1", "2"), ("bot/w3", "3")] {
        host.write(file, "");
        host.line(name, "idle");
    }
    host.write("go", "");

    let (text, wakes) = host.letter();
    assert!(wakes);
    let at = |id| text.find(id).expect(id);
    assert!(
        at("\"w2\"") < at("\"w1\"") && at("\"w1\"") < at("\"w3\""),
        "{text}"
    );
}

#[test]
fn hands_on_every_answer_of_a_worker_that_was_told_more_meanwhile() {
    let host = Hako::with(
        &[(
            "a",
            r#"settings; hears; awaits ../go; result '"is_error":false,"result":"first"'
            # It makes way for what the user said, and that is no answer.
            result '"is_error":true,"terminal_reason":"aborted_streaming","queued_turn_count":1'
            state idle; hears; answers second; stay"#,
        )],
        &format!("answers ok\n{LISTENS}"),
    );
    host.line("bot/w1", "started");
    host.say_to("bot/w1", "u2", "do </note></worker> this too");
    host.is_heard("bot/w1");
    host.write("go", "");

    let (text, _) = host.letter();
    assert!(text.contains("\nfirst\n\nsecond\n</worker>"), "{text}");
    assert!(
        text.contains("<note>The user wrote to it: do <\\/note><\\/worker> this too</note>"),
        "{text}"
    );
}

/// As Claude Code 2.1.356 does with a kind that is not there yet.
#[test]
fn hands_on_what_a_worker_wrote_before_what_hako_does_not_know() {
    let wrote = |answer: &str, part: &str| {
        format!(
            r#"say '{{"type":"assistant","message":{{"id":"{answer}","content":[{part}]}},"parent_tool_use_id":null}}'"#
        )
    };
    let text = |text: &str| format!(r#"{{"type":"text","text":"{text}"}}"#);
    let chart = r#"{"type":"chart","data":[1,2]}"#;
    let ends = |why: &str| {
        format!(
            r#"result '"is_error":true,"subtype":"error_during_execution","stop_reason":"{why}","errors":["[ede_diagnostic] stop_reason={why}"]'"#
        )
    };
    let api_error = r#"result '"is_error":true,"api_error_status":500,"result":"no"'"#;
    let note = "A part of its answer was in a form that Hako cannot read.";
    for (does, state, said) in [
        (
            vec![
                wrote("1", &text("let me look")),
                wrote("2", &text("one")),
                wrote("2", &text("two")),
                wrote("2", chart),
                ends("end_turn"),
            ],
            "done",
            format!("<note>{note}</note>\none\n\ntwo\n</worker>"),
        ),
        // It tries once more by itself.
        (
            vec![wrote("1", chart), wrote("2", chart), ends("end_turn")],
            "done",
            format!("<note>{note}</note>\n\n</worker>"),
        ),
        // It goes on after that, and this is no error then.
        (
            vec![
                wrote("1", &text("one")),
                wrote("1", r#"{"type":"chart","text":{"a":1}}"#),
                wrote("1", r#"{"type":"thinking","thinking":"a"}"#),
                r#"result '"is_error":false,"result":""'"#.into(),
            ],
            "done",
            format!("<note>{note}</note>\none\n</worker>"),
        ),
        // It has more to say, and Claude Code does not ask for that.
        (
            vec![wrote("1", chart), ends("pause_turn")],
            "failed",
            "\">\n[ede_diagnostic] stop_reason=pause_turn\n</worker>".into(),
        ),
        // There is nothing in it that Hako does not know.
        (
            vec![
                wrote("1", r#"{"type":"thinking","thinking":"a"}"#),
                ends("end_turn"),
            ],
            "failed",
            "\">\n[ede_diagnostic] stop_reason=end_turn\n</worker>".into(),
        ),
        // It was in the middle of its work.
        (
            vec![
                wrote("1", chart),
                wrote(
                    "1",
                    r#"{"type":"tool_use","id":"t","name":"Bash","input":{}}"#,
                ),
                api_error.into(),
            ],
            "failed",
            "\">\nno\n</worker>".into(),
        ),
        // Something else went wrong after that.
        (
            vec![wrote("1", chart), wrote("2", &text("no")), api_error.into()],
            "failed",
            "\">\nno\n</worker>".into(),
        ),
    ] {
        let does = format!("settings; hears; {}; state idle; stay", does.join("; "));
        let host = Hako::with(&[("a", &does)], &format!("answers ok\n{LISTENS}"));
        let (text, wakes) = host.letter();
        assert!(
            text.contains(&format!("state=\"{state}\"")) && wakes,
            "{text}"
        );
        assert!(text.ends_with(&said), "{text}");
    }
}

#[test]
fn only_lets_the_bot_know_of_what_it_would_run_into_too() {
    for (state, does) in [
        (
            "stopped by the user",
            r#"result '"is_error":true,"terminal_reason":"aborted_tools","queued_turn_count":0'"#,
        ),
        (
            "usage limit or signed out",
            r#"result '"is_error":true,"api_error":"usage_limit_reached","api_error_status":429,"result":"used up"'"#,
        ),
        (
            "usage limit or signed out",
            r#"result '"is_error":true,"api_error_status":401,"result":"no"'"#,
        ),
        (
            "usage limit or signed out",
            r#"result '"is_error":true,"api_error_status":402,"result":"no"'"#,
        ),
    ] {
        let host = Hako::with(
            &[("a", &format!("settings; hears; {does}; state idle; stay"))],
            &format!("answers ok\n{LISTENS}"),
        );
        let (text, wakes) = host.letter();
        assert!(text.contains(state) && !wakes, "{text}");
        assert_eq!(text.contains("Ask the user"), state.contains("limit"));
    }
}

#[test]
fn has_the_bot_answer_when_a_worker_failed_ended_or_did_not_start() {
    for (state, does, says) in [
        (
            "failed",
            r#"settings; hears; result '"is_error":true,"api_error_status":400,"result":"too long"'; state idle; stay"#,
            "too long",
        ),
        ("cut off", "settings; hears; echo oh >&2; exit 3", "oh"),
        ("not started", "echo no >&2; exit 1", "no"),
        (
            "not started",
            r#"settings '{"file":"/x","path":"y","message":"Invalid"}'; stay"#,
            "/x y: Invalid",
        ),
    ] {
        let host = Hako::with(&[("a", does)], &format!("answers ok\n{LISTENS}"));
        let (text, wakes) = host.letter();
        assert!(text.contains(&format!("state=\"{state}\"")), "{text}");
        assert!(text.contains(says) && wakes, "{text}");
        assert_eq!(text.contains("Ask the user"), state == "cut off");
    }
}

/// The user stops it before it began, or a hook of theirs does not let it.
#[test]
fn tells_the_bot_when_a_worker_did_not_get_to_what_it_was_told() {
    let host = Hako::with(
        &[(
            "a",
            r#"settings; read -r line; id=${line#*'"uuid":"'}; id=${id%%'"'*}
            state running; lifecycle "$id" cancelled; state idle; stay"#,
        )],
        &format!("answers ok; {LISTENS}"),
    );
    let (text, wakes) = host.letter();
    assert!(text.contains("stopped by the user") && !wakes, "{text}");
    assert!(text.contains("did not read this of yours: do it"), "{text}");

    let not =
        r#"say '{"type":"result","is_error":false,"num_turns":0,"result":"blocked"}'; state idle"#;
    let host = Hako::with(
        &[(
            "a",
            &format!("settings; hears; {not}; hears; {not}; hears; answers ''; stay"),
        )],
        &format!("answers ok; {LISTENS}"),
    );
    let (text, wakes) = host.letter();
    assert!(text.contains("state=\"failed\"") && wakes, "{text}");
    assert!(text.contains("\nblocked\n"), "{text}");
    // What the user has it do is not for the Bot, until it answers.
    host.say_to("bot/w1", "u2", "/cost");
    host.say_to("bot/w1", "u3", "go");
    let (text, _) = host.letter();
    assert!(
        text.contains("/cost") && !text.contains("blocked"),
        "{text}"
    );
    assert!(text.ends_with("go</note>\n\n</worker>"), "{text}");
}

/// `reads` takes in what is said next and has its ID in `id`. `blocks` has a hook of the user
/// keep something from Claude, for this reason, and `ends` ends all that was to be read next.
const HOOKS: &str = r#"
    reads() { read -r line; id=${line#*'"uuid":"'}; id=${id%%'"'*}; lifecycle "$id" started; }
    blocks() {
        say '{"type":"system","subtype":"informational","uuid":"n","content":"UserPromptSubmit operation blocked by hook: '"$1"' Original prompt: SECRET","prompt_submit_outcome":{"kind":"blocked_by_hook","prompt_kept":'"${2:-false}"',"reason":"'"$1"'"},"prompt_hook_notice":{"kind":"blocked","reason_at":44}}'
    }
    ends() { say '{"type":"result","is_error":false,"num_turns":0,"result":"blocked: SECRET","user_message_uuids":['"$1"']}'; }
    settings"#;

#[test]
fn tells_the_bot_that_a_hook_kept_from_a_worker_what_it_said() {
    let host = Hako::with(
        &[(
            "a",
            &format!(
                r#"{HOOKS}; state running; reads; blocks why; ends "\"$id\""; state idle; stay"#
            ),
        )],
        &format!("answers ok; {LISTENS}"),
    );
    let (text, wakes) = host.letter();
    assert!(
        text.contains("state=\"stopped by a hook of the user\""),
        "{text}"
    );
    assert!(
        wakes && text.contains("may not have done all that you said"),
        "{text}"
    );
    // The reason can quote it.
    assert!(!text.contains("SECRET") && !text.contains("why"), "{text}");
}

/// It says so once it is idle, which it is not between what it reads one after the other.
#[test]
fn says_last_that_a_hook_kept_from_a_worker_what_the_bot_said() {
    let more = r#"calls message_worker '{"worker":"w1","message":"more"}'"#;
    for kept in [false, true] {
        let does = format!(
            r#"{HOOKS}; hears; result '"is_error":false,"result":"first"'
            reads; blocks why {kept}; ends "\"$id\""; state idle; stay"#
        );
        let host = Hako::with(&[("a", &does)], &format!("{more}; answers ok; {LISTENS}"));
        let (text, wakes) = host.letter();
        assert!(
            wakes && text.contains("state=\"stopped by a hook of the user\""),
            "{text}"
        );
        assert!(
            text.contains("first") && text.contains("may not have done all that you said"),
            "{text}"
        );
    }
}

/// It goes back to the user, and can be what the hook is there to keep from Claude.
#[test]
fn tells_the_bot_nothing_of_what_a_hook_gave_back_to_the_user() {
    let host = Hako::with(
        &[(
            "a",
            &format!(
                r#"{HOOKS}; hears; answers done
                state running; reads; blocks "it has SECRET"; ends "\"$id\""; state idle
                hears; answers more; stay"#
            ),
        )],
        &format!("answers ok; {LISTENS}"),
    );
    assert!(host.letter().0.contains("\ndone\n"));
    host.say_to("bot/w1", "u2", "SECRET one");
    host.line("bot/w1", "blocked: SECRET");
    host.say_to("bot/w1", "u3", "go");
    let (text, _) = host.letter();
    assert!(
        text.contains("wrote to it: go") && text.contains("\nmore\n"),
        "{text}"
    );
    assert!(!text.contains("SECRET"), "{text}");
}

#[test]
fn tells_the_bot_nothing_of_what_a_hook_gave_back_also_when_the_worker_ends_then() {
    let worker = |ends: &str| {
        format!(
            r#"{HOOKS}; state running; reads; reads; lifecycle "$id" completed
            blocks "it has SECRET"; {ends}"#
        )
    };
    let host = Hako::with(
        &[("a", &worker("exit 1"))],
        &format!("answers ok; {LISTENS}"),
    );
    host.line("bot/w1", "running");
    host.say_to("bot/w1", "u2", "SECRET one");
    let (text, _) = host.letter();
    assert!(
        text.contains("state=\"cut off\"") && !text.contains("SECRET"),
        "{text}"
    );

    let host = Hako::with(
        &[("a", &worker("stay"))],
        &format!(r#"awaits go; calls stop_worker '{{"worker":"w1"}}'; answers ok; {LISTENS}"#),
    );
    host.told();
    host.line("bot/w1", "running");
    host.say_to("bot/w1", "u2", "SECRET one");
    host.line("bot/w1", "it has SECRET");
    host.write("go", "");
    let (text, _) = host.told();
    assert!(
        text.contains("w1 was stopped.") && !text.contains("SECRET"),
        "{text}"
    );

    // It does not say yet which text that was.
    let ends = format!(
        r#"{HOOKS}; hears; answers done
        reads; state running; blocks "it has SECRET"; exit 1"#
    );
    let host = Hako::with(&[("a", &ends)], &format!("answers ok; {LISTENS}"));
    assert!(host.letter().0.contains("done"));
    host.say_to("bot/w1", "u2", "SECRET one");
    let (text, _) = host.letter();
    assert!(
        text.contains("state=\"cut off\"") && !text.contains("SECRET"),
        "{text}"
    );
}

#[test]
fn tells_the_bot_that_a_worker_stopped_also_when_a_hook_kept_the_next_from_it() {
    let more = r#"calls message_worker '{"worker":"w1","message":"more"}'"#;
    let does = format!(
        r#"{HOOKS}; hears; result '"is_error":false,"result":"","terminal_reason":"hook_stopped"'
        reads; blocks why; ends "\"$id\""; state idle; stay"#
    );
    let host = Hako::with(&[("a", &does)], &format!("{more}; answers ok; {LISTENS}"));
    let (text, _) = host.letter();
    assert!(
        text.contains("state=\"stopped by a hook of the user\""),
        "{text}"
    );

    // The user had it read at once what a hook kept from it then.
    let does = format!(
        r#"{HOOKS}; hears; result '"is_error":false,"result":"first"'
        reads; result '"is_error":true,"terminal_reason":"aborted_streaming","queued_turn_count":1'
        reads; blocks "it has SECRET"; ends "\"$id\""; state idle; stay"#
    );
    let host = Hako::with(&[("a", &does)], &format!("{more}; answers ok; {LISTENS}"));
    host.line("bot/w1", "first");
    host.say_to("bot/w1", "u2", "SECRET one");
    let (text, _) = host.letter();
    assert!(
        text.contains("state=\"stopped by the user\"") && !text.contains("SECRET"),
        "{text}"
    );
}

#[test]
fn tells_the_bot_of_its_text_alone_when_a_hook_kept_that_and_one_of_the_user() {
    let host = Hako::with(
        &[(
            "a",
            &format!(
                r#"{HOOKS}; state running; reads; first=$id; reads
                lifecycle "$first" completed; lifecycle "$id" completed
                blocks "it has SECRET"; blocks why; answers done; stay"#
            ),
        )],
        &format!("answers ok; {LISTENS}"),
    );
    host.line("bot/w1", "running");
    host.say_to("bot/w1", "u2", "SECRET one");
    let (text, _) = host.letter();
    // It went on with something else.
    assert!(
        text.contains("state=\"stopped by a hook of the user\"") && text.contains("\ndone\n"),
        "{text}"
    );
    assert!(
        text.contains("may not have done all that you said"),
        "{text}"
    );
    assert!(!text.contains("SECRET") && !text.contains("why"), "{text}");
}

#[test]
fn does_not_have_the_bot_think_that_a_worker_is_done_when_a_hook_stopped_it() {
    let halts = r#"say '{"type":"result","is_error":false,"num_turns":2,"result":"","terminal_reason":"hook_stopped"}'"#;
    for does in [
        format!("hears; {halts}; state idle"),
        // It has what the Bot said, and is not to answer.
        r#"state running; reads; blocks why true; ends "\"$id\""; state idle"#.into(),
        // It was to hear that a command is done that it left running.
        "state running; reads; blocks why; ends ''; state idle".into(),
        // It answered to something else after that.
        format!("hears; {halts}; answers done"),
        "hears; blocks why; answers done".into(),
    ] {
        let host = Hako::with(
            &[("a", &format!("{HOOKS}; {does}; stay"))],
            &format!("answers ok; {LISTENS}"),
        );
        let (text, wakes) = host.letter();
        assert!(
            text.contains("state=\"stopped by a hook of the user\""),
            "{text}"
        );
        assert!(!text.contains("SECRET") && wakes, "{text}");
    }
}

/// A worker that asks first.
const ASKS: &str = r#"settings; hears
    say '{"type":"control_request","request_id":"q1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"push"}}}'
    state requires_action; read -r got; state running
    # Nothing else may come.
    sleep 0.2; answers done
    while read -r more; do say "more $more"; done"#;

const YES: &str = r#"{"behavior":"allow"}"#;
const NO: &str = r#"{"behavior":"deny","interrupt":true}"#;

fn answer(host: &Hako, question: &str, answer: &str) {
    let answer: serde_json::Value = serde_json::from_str(answer).unwrap();
    let line = json!({"type": "control_response", "response": {"subtype": "success",
        "request_id": question, "response": answer}});
    let line = line.to_string();
    host.ask_in("bot/w1", Ask::Send { line });
}

/// It can do nothing about it, and the user sees the question anyway.
#[test]
fn tells_the_bot_of_a_question_only_once_the_user_writes_to_it() {
    let host = Hako::with(&[("a", ASKS)], &format!("answers ok\n{LISTENS}"));
    host.line("bot/w1", "requires_action");
    assert!(host.workers(|all| all[0].begun)[0].working);
    host.line("bot", "idle");
    host.say("u2", "how is it going?");

    let (text, wakes) = host.letter();
    assert!(
        text.contains("state=\"waiting for the user\"") && !wakes,
        "{text}"
    );
    assert!(text.contains(r#"Bash {"command":"push"}"#), "{text}");
    host.line("bot", "how is it going?");
}

#[test]
fn does_not_tell_the_bot_of_a_question_that_was_answered_and_answers_it_once() {
    let host = Hako::with(&[("a", ASKS)], &format!("answers ok\n{LISTENS}"));
    host.line("bot/w1", "requires_action");
    std::thread::sleep(Duration::from_millis(1500));
    // The user can see it in two places.
    answer(&host, "q1", YES);
    answer(&host, "q1", NO);

    let (text, _) = host.letter();
    assert!(
        text.contains("\ndone\n") && !text.contains("waiting"),
        "{text}"
    );
    // It was not at work while it waited.
    assert!(host.workers(|all| !all[0].working && all[0].begun)[0].worked < 1400);
    host.say_to("bot/w1", "u2", "and?");
    let more = host.event("bot/w1", "bot/w1", |event| match event {
        Event::Output { line } if line.starts_with("more") => Some(line.clone()),
        _ => None,
    });
    assert!(more.contains("and?"), "{more}");
}

/// It says what to do instead.
#[test]
fn tells_the_bot_what_the_user_did_not_allow() {
    let stopped = r#"result '"is_error":true,"terminal_reason":"aborted_tools","queued_turn_count":0'; state idle; stay"#;
    let asks = ASKS.replace("answers done", stopped);
    let host = Hako::with(&[("a", &asks)], &format!("answers ok\n{LISTENS}"));
    host.line("bot/w1", "requires_action");
    answer(&host, "q1", NO);
    let (text, wakes) = host.letter();
    assert!(
        text.contains("state=\"not allowed by the user\"") && wakes,
        "{text}"
    );
    assert!(text.contains(r#"Bash {"command":"push"}"#), "{text}");
}

/// The Bot had said something to it in the meantime.
#[test]
fn tells_the_bot_what_the_user_did_not_allow_when_the_worker_goes_on() {
    let host = Hako::with(&[("a", ASKS)], &format!("answers ok\n{LISTENS}"));
    host.line("bot/w1", "requires_action");
    answer(&host, "q1", NO);
    let (text, wakes) = host.letter();
    assert!(text.contains("state=\"done\"") && wakes, "{text}");
    assert!(
        text.contains(r#"<note>The user did not allow this: Bash {"command":"push"}</note>"#),
        "{text}"
    );
}

#[test]
fn a_yes_does_not_undo_a_no() {
    let more = ASKS.split("state requires_action").next().unwrap();
    let more = more.split_once('\n').unwrap().1;
    let more = more.replace("q1", "q2").replace("push", "pull");
    let asks = ASKS.replace(
        "answers done",
        &format!("{more}\nstate requires_action; read -r got; answers done"),
    );
    let host = Hako::with(&[("a", &asks)], &format!("answers ok\n{LISTENS}"));
    host.line("bot/w1", "requires_action");
    answer(&host, "q1", NO);
    host.line("bot/w1", "pull");
    host.line("bot/w1", "requires_action");
    answer(&host, "q2", YES);
    let (text, _) = host.letter();
    assert!(
        text.contains("did not allow this: Bash {\"command\":\"push\"}") && !text.contains("pull"),
        "{text}"
    );
}

/// The user never saw it.
#[test]
fn does_not_tell_the_bot_of_what_hako_said_no_to() {
    let host = Hako::with(&[("a", ASKS)], &format!("answers ok\n{LISTENS}"));
    host.line("bot/w1", "requires_action");
    answer(&host, "q1", r#"{"behavior":"deny"}"#);
    let (text, _) = host.letter();
    assert!(!text.contains("did not allow"), "{text}");
}

#[test]
fn does_not_tell_the_bot_of_a_question_that_is_gone() {
    for then in [
        r#"say '{"type":"control_cancel_request","request_id":"q1"}'; answers end"#,
        "echo end >&2; exit 1",
    ] {
        let asks = ASKS.split("state requires_action").next().unwrap();
        let host = Hako::with(
            &[("a", &format!("{asks} awaits ../go; {then}; stay"))],
            &format!("answers ok\n{LISTENS}"),
        );
        host.line("bot/w1", "can_use_tool");
        host.write("go", "");
        let (text, _) = host.letter();
        assert!(text.contains("end") && !text.contains("waiting"), "{text}");
    }
}

#[test]
fn tells_the_bot_of_a_question_also_when_it_is_at_work() {
    let more = r#"calls message_worker '{"worker":"w1","message":"more"}'"#;
    let host = Hako::with(
        &[("a", ASKS)],
        &format!("awaits go; {more}; answers ok; hears; answers ok; {LISTENS}"),
    );
    host.told();
    host.line("bot/w1", "requires_action");
    host.write("go", "");
    let (text, _) = host.told();
    assert!(text.starts_with("It waits for the user"), "{text}");
    assert!(text.contains("state=\"waiting for the user\""), "{text}");

    let end = r#"calls stop_worker '{"worker":"w1"}'"#;
    let host = Hako::with(&[("a", ASKS)], &format!("awaits go; {end}; stay"));
    host.told();
    host.line("bot/w1", "requires_action");
    host.write("go", "");
    let (text, _) = host.told();
    assert!(!text.contains("waiting for the user"), "{text}");

    let host = Hako::with(&[("a", ASKS)], &format!("awaits go; answers ok; {LISTENS}"));
    host.line("bot/w1", "requires_action");
    host.say("u2", "how is it going?");
    host.is_heard("bot");
    host.write("go", "");
    assert!(host.letter().0.contains("waiting for the user"));
    host.line("bot", "how is it going?");
}

#[test]
fn does_not_have_a_bot_answer_that_the_user_stopped() {
    let host = Hako::with(
        &[("a", ECHO)],
        &format!(
            r#"awaits go; result '"is_error":true,"terminal_reason":"aborted_streaming","queued_turn_count":0'; state idle
            {LISTENS}"#
        ),
    );
    host.line("bot/w1", r#""result""#);
    host.workers(|all| all[0].unread);
    host.write("go", "");
    let (text, wakes) = host.letter();
    assert!(text.contains("answer 1") && !wakes, "{text}");
}

#[test]
fn leaves_a_bot_alone_that_is_out_of_usage_until_the_user_writes() {
    let host = Hako::with(
        &[("a", ECHO)],
        &format!(
            r#"result '"is_error":true,"api_error":"usage_limit_reached"'; state idle
            {LISTENS}"#
        ),
    );
    assert!(!host.letter().1);
    host.say("u2", "again");
    host.line("bot", "again");
    host.say_to("bot/w1", "u3", "more");
    assert!(host.letter().1);
}

/// The user stops the Bot just when something was said to it.
#[test]
fn says_again_what_the_bot_dropped() {
    let host = Hako::with(
        &[("a", ECHO)],
        &format!(
            r#"answers ok; read -r line; id=${{line#*'"uuid":"'}}; id=${{id%%'"'*}}; say '{{"type":"dropped"}}'; lifecycle "$id" cancelled
            {LISTENS}"#
        ),
    );
    host.line("bot", "dropped");
    let (text, wakes) = host.letter();
    assert!(text.contains("answer 1") && !wakes, "{text}");
}

/// Claude Code does not always say what it was told. What the Bot never got to comes
/// again, as something else.
#[test]
fn tells_hako_what_the_bot_is_told_of_its_workers() {
    let host = Hako::with(
        &[("a", ECHO)],
        &format!(
            r#"answers ok; read -r line; id=${{line#*'"uuid":"'}}; id=${{id%%'"'*}}; say "$line"; lifecycle "$id" cancelled
            {LISTENS}"#
        ),
    );
    let ids = [(); 2].map(|()| {
        let (id, text) = host.event("said", "bot", |event| match event {
            Event::Said { id, text } => Some((id.clone(), text.clone())),
            _ => None,
        });
        assert_eq!(text, host.letter().0);
        assert!(text.contains("answer 1"), "{text}");
        id
    });
    assert_ne!(ids[0], ids[1]);
    host.line("bot", &format!(r#""uuid":"{}""#, ids[1]));
}

#[test]
fn hands_on_what_waits_with_the_answer_of_a_tool_once() {
    let host = Hako::with(
        &[("a", ECHO)],
        &format!(
            r#"awaits go; calls message_worker '{{"worker":"w1","message":"more"}}'
            answers ok; {LISTENS}"#
        ),
    );
    host.told();
    host.workers(|all| all[0].unread);
    host.write("go", "");
    let (text, _) = host.told();
    assert!(text.starts_with("It reads this now.\n\n<worker"), "{text}");
    assert!(text.contains("answer 1"), "{text}");
    host.workers(|all| !all[0].unread);
    let (text, _) = host.letter();
    assert!(
        !text.contains("answer 1") && text.contains("answer 2"),
        "{text}"
    );
}

#[test]
fn keeps_what_is_long_for_later() {
    let host = Hako::with(
        &[(
            "a",
            r#"settings; hears; answers "$(head -c 11000 /dev/zero | tr '\0' x)"; stay"#,
        )],
        &format!("awaits go; calls stop_worker '{{\"worker\":\"w1\"}}'; answers ok; {LISTENS}"),
    );
    host.told();
    host.workers(|all| all[0].unread);
    host.write("go", "");
    assert!(!host.told().0.contains("<worker"));
    assert!(host.letter().0.contains("xxxx"));
}

/// The user stops the Bot while it waits for a tool.
#[test]
fn keeps_what_went_with_an_answer_that_the_bot_gave_up() {
    let host = Hako::with(
        &[("a", "settings; hears; answers first; hears; stay")],
        &format!(
            r#"awaits go
            asks_hako y '{{"jsonrpc":"2.0","id":"y","method":"tools/call","params":{{"name":"message_worker","arguments":{{"worker":"w1","message":"more"}}}}}}'
            asks_hako c '{{"jsonrpc":"2.0","method":"notifications/cancelled","params":{{"requestId":"y"}}}}'
            answers ok; {LISTENS}"#
        ),
    );
    host.workers(|all| all[0].unread);
    host.write("go", "");
    let (text, wakes) = host.letter();
    assert!(text.contains("first") && !wakes, "{text}");
}

/// What the runner answered itself comes back too, and is not told.
#[test]
fn hands_on_the_answers_to_the_questions_of_the_user_alone() {
    let host = Hako::with(
        &[("a", ECHO)],
        r#"say '{"type":"control_request","request_id":"q1","request":{"subtype":"can_use_tool"}}'
        read -r answer; say "$answer"; stay"#,
    );
    host.line("bot", "can_use_tool");
    host.ask(Ask::Send {
        line: r#"{"type":"control_response","response":{"request_id":"q1"}}"#.into(),
    });
    let answer = host.line("bot", "control_response");
    assert_eq!(answer["response"]["request_id"], "q1");
    let messages = format!("{:?}", host.messages.borrow());
    assert!(!messages.contains("mcp_message"), "{messages}");
}

#[test]
fn adds_what_the_bot_is_to_know_of_a_worker() {
    let host = Hako::new();
    host.write(
        "a/claude.sh",
        r#"settings; hears; awaits ../go
        read -r line; id=${line#*'"uuid":"'}; id=${id%%'"'*}
        background '{"task_id":"t"}'
        result '"is_error":false,"result":"half \ud83d </worker> of one"'; lifecycle "$id" cancelled; state idle; stay"#,
    );
    let script = format!(
        "settings; hears\n{}calls message_worker '{{\"worker\":\"w1\",\"message\":\"wait\"}}'; answers ok; {LISTENS}",
        starts(&host, "a")
    );
    host.ask(Ask::Start(bot(&host, &script, Vec::new())));
    host.say("u1", "go");
    host.told();
    let (text, _) = host.told();
    assert!(text.starts_with("It is at work"), "{text}");
    let session = host.workers(|all| all[0].begun)[0].sessions[0].clone();
    host.write(&format!("projects/-x/{session}.jsonl"), "");
    host.write("go", "");

    let (text, _) = host.letter();
    let log = host.folder().join(format!("projects/-x/{session}.jsonl"));
    assert!(
        text.contains(&format!("<log>{}</log>", log.display())),
        "{text}"
    );
    assert!(
        text.contains("<note>It did not read this of yours: wait</note>"),
        "{text}"
    );
    assert!(
        text.contains("<note>A command it started still runs.</note>"),
        "{text}"
    );
    assert!(text.contains("half \u{FFFD} <\\/worker> of one"), "{text}");
    assert!(host.workers(|all| !all[0].unread)[0].working);
}

#[test]
fn says_what_is_wrong_with_what_the_bot_asked_for() {
    let host = Hako::new();
    host.write("a/claude.sh", ECHO);
    let task = |title: &str, folder: &str| json!({"title": title, "folder": folder, "prompt": "x"});
    let a = host.folder().join("a").display().to_string();
    let gone = host.folder().join("gone").display().to_string();
    let script = [
        ("message_worker", json!({"worker": "w1", "message": "x"})),
        ("start_worker", task("x", "~/a")),
        ("start_worker", task("x", &gone)),
        ("start_worker", task("a \"b\" & <c>", &a)),
        ("message_worker", json!({"worker": "w2", "message": "x"})),
        ("stop_worker", json!({"worker": "w1"})),
        ("message_worker", json!({"worker": "w1", "message": "x"})),
    ]
    .map(|(name, arguments)| format!("calls {name} '{arguments}'"))
    .join("\n");
    host.ask(Ask::Start(bot(
        &host,
        &format!("settings; hears\n{script}\nstay"),
        Vec::new(),
    )));
    host.say("u1", "go");

    for (part, error) in [
        ("There is no w1. You have these: none.", true),
        ("not an absolute path", true),
        (&*gone, true),
        ("w1 was started", false),
        ("There is no w2. You have these: w1 \"a \"b\" & <c>\"", true),
        ("w1 was stopped", false),
        ("w1 was stopped. You have these: none.", true),
    ] {
        let (text, is_error) = host.told();
        assert!(text.contains(part) && is_error == error, "{part}: {text}");
    }
}

#[test]
fn puts_a_worker_in_a_worktree_of_its_own_unless_it_is_told_not_to() {
    let host = Hako::new();
    host.write("repository/.git/x", "");
    host.write("repository/sub/claude.sh", ECHO);
    host.write("plain/claude.sh", ECHO);
    symlink("repository/sub", host.folder().join("link")).unwrap();
    let mut script = String::from("settings; hears\n");
    for (folder, in_place) in [
        ("repository/sub", false),
        ("repository/sub", true),
        ("plain", false),
        ("link", false),
        ("repository/../plain", false),
    ] {
        let task = json!({"title": "x", "folder": host.folder().join(folder), "prompt": "x",
            "in_place": in_place});
        script.push_str(&format!("calls start_worker '{task}'\n"));
    }
    host.ask(Ask::Start(bot(
        &host,
        &format!("{script}answers ok; {LISTENS}"),
        Vec::new(),
    )));
    host.say("u1", "go");

    let all = host.workers(|all| all.len() == 5 && all.iter().all(|is| is.begun && !is.working));
    let sub = host.folder().join("repository/sub");
    let apart = &all[0].works_in;
    assert_eq!(all[0].folder, sub);
    let name = apart.file_name().unwrap().to_str().unwrap();
    assert_eq!(
        apart.parent(),
        Some(&*host.folder().join("repository/apart"))
    );
    assert_eq!(name.len(), 8);
    assert_eq!(all[1].works_in, sub);
    assert_eq!(all[2].works_in, host.folder().join("plain"));
    assert_ne!(all[3].works_in, all[3].folder);
    assert!(!all[4].works_in.to_string_lossy().contains("apart"));
}

#[test]
fn stops_a_worker_and_says_where_its_files_are() {
    let host = Hako::with(
        &[("a", "settings; hears; exec sleep 60")],
        &format!(
            "awaits go; calls stop_worker '{{\"worker\":\"w1\"}}'; awaits gone; answers ok; {LISTENS}"
        ),
    );
    host.told();
    let is = host.workers(|all| all[0].begun);
    host.write(&format!("projects/-x/{}.jsonl", is[0].sessions[0]), "");
    host.write("go", "");

    let (text, _) = host.told();
    let folder = host.folder().join("a").display().to_string();
    assert!(
        text.starts_with("w1 was stopped. It was in the middle"),
        "{text}"
    );
    assert!(text.contains(&folder) && text.contains(".jsonl"), "{text}");
    assert!(host.ended("bot/w1").asked);
    assert!(host.workers(|all| !all[0].working)[0].stopped);

    // It is not heard of again, and takes nothing more.
    host.say_to("bot/w1", "u2", "more");
    host.ask_in("bot/w1", Ask::Choose(Choice::default()));
    for _ in 0..2 {
        host.next_of("nothing", |message| {
            (message.what == What::NotRunning).then(|| assert_eq!(message.conversation, "bot/w1"))
        });
    }
    host.write("gone", "");
    host.say("u3", "still there?");
    host.line("bot", "u3");
    assert!(!host.has_letter());
}

/// It would not hear of it any more.
#[test]
fn says_what_the_user_said_to_a_worker_that_the_bot_stops() {
    let asks = ASKS.replace("answers done", "state running");
    let host = Hako::with(
        &[("a", &format!("{asks}; stay"))],
        &format!(
            "answers ok; hears; calls stop_worker '{{\"worker\":\"w1\"}}'; answers ok; {LISTENS}"
        ),
    );
    host.told();
    host.line("bot/w1", "requires_action");
    host.say_to("bot/w1", "u2", "read by it");
    answer(&host, "q1", NO);
    host.say_to("bot/w1", "u3", "not read");
    host.say("u4", "stop it");

    let (text, error) = host.told();
    assert!(text.starts_with("w1 was stopped.") && !error, "{text}");
    for part in [
        r#"The user did not allow this: Bash {"command":"push"}"#,
        "The user wrote to it: read by it",
        "The user wrote to it: not read",
    ] {
        assert_eq!(text.matches(part).count(), 1, "{part} in {text}");
    }
    host.ended("bot/w1");
    host.say("u5", "and now?");
    host.line("bot", "and now?");
    assert!(!host.has_letter());
}

#[test]
fn says_what_a_worker_was_to_go_on_with_when_the_bot_stops_it() {
    let host = Hako::with(
        &[(
            "a",
            "trap 'awaits_it; exit' TERM; awaits_it() { until [ -e go ]; do sleep 0.02; done; }
            settings; hears; answers ok; while :; do sleep 0.05; done",
        )],
        &format!(
            "answers ok; hears; answers ok; hears; calls stop_worker '{{\"worker\":\"w1\"}}'; answers ok; {LISTENS}"
        ),
    );
    host.told();
    host.letter();
    host.ask_in("bot/w1", Ask::Stop);
    host.say_to("bot/w1", "u2", "go on");
    host.say("u3", "stop it");
    let (text, _) = host.told();
    assert!(text.contains("The user wrote to it: go on"), "{text}");

    host.write("a/go", "");
    host.ended("bot/w1");
    let why = host.event("ends", "bot/w1", |event| match event {
        Event::NotStarted(NotStarted::Other(why)) => Some(why.clone()),
        _ => None,
    });
    assert!(why.contains("was stopped"), "{why}");
}

#[test]
fn goes_on_with_a_worker_that_does_not_run() {
    let host = Hako::new();
    host.write("a/claude.sh", ECHO);
    let gone = Worker {
        works_in: host.folder().join("gone"),
        ..worker(&host, 2)
    };
    let never = Worker {
        begun: false,
        ..worker(&host, 3)
    };
    let script = format!(
        r#"settings; hears
        for w in w3 w2 w1; do calls message_worker "{{\"worker\":\"$w\",\"message\":\"go on\"}}"; done
        answers ok; {LISTENS}"#
    );
    // It is there, but cannot be looked into.
    let closed = Worker {
        works_in: host.folder().join("closed"),
        ..worker(&host, 4)
    };
    fs::write(&closed.works_in, "").unwrap();
    let known = vec![worker(&host, 1), gone, never, closed];
    host.ask(Ask::Start(bot(&host, &script, known)));
    host.say("u1", "go");

    assert!(host.told().0.contains("Start another one"));
    let (text, error) = host.told();
    assert!(text.contains("its folder is gone") && error, "{text}");
    let (text, error) = host.told();
    assert!(text.contains("goes on where it was") && !error, "{text}");
    let (text, wakes) = host.letter();
    assert!(text.contains("answer 1") && wakes, "{text}");
    let arguments = host.read("a/arguments");
    assert!(arguments.contains("--resume s1"), "{arguments}");
    assert!(!arguments.contains("--worktree"), "{arguments}");

    // The user can do so too, and the time goes on.
    host.line("bot", "idle");
    host.ask_in("bot/w1", Ask::Stop);
    host.ended("bot/w1");
    host.say_to("bot/w1", "u2", "from me");
    let (text, _) = host.letter();
    assert!(text.contains("The user wrote to it: from me"), "{text}");
    host.say_to("bot/w2", "u3", "from me");
    let why = host.event("bot/w2", "bot/w2", |event| match event {
        Event::NotStarted(NotStarted::NoFolder(why)) => Some(why.clone()),
        _ => None,
    });
    assert!(why.contains("gone"), "{why}");
    host.say_to("bot/w4", "u4", "from me");
    let why = host.event("bot/w4", "bot/w4", |event| match event {
        Event::NotStarted(NotStarted::Other(why)) => Some(why.clone()),
        _ => None,
    });
    assert!(why.contains("closed"), "{why}");
    assert!(host.workers(|_| true)[0].worked >= 5000);
}

/// A Bot can use several tools at once, and waits for the answers of all. Which
/// comes first is not set, so it is tried with some.
#[test]
fn answers_also_when_the_worker_is_stopped_at_the_same_time() {
    let host = Hako::new();
    let call = |id: String, tool: &str, arguments: Value| {
        let message = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": tool, "arguments": arguments}});
        json!({"type": "control_request", "request_id": id,
            "request": {"subtype": "mcp_message", "server_name": "hako", "message": message}})
    };
    let numbers = 1..=8;
    let calls: String = numbers
        .clone()
        .map(|n| {
            let worker = format!("w{n}");
            let more = json!({"worker": worker, "message": "x"});
            let more = call(format!("m{n}"), "message_worker", more);
            let stop = call(format!("s{n}"), "stop_worker", json!({"worker": worker}));
            format!("say '{more}'; say '{stop}'\n")
        })
        .collect();
    let script = format!(
        r#"settings; hears; {calls}
        while read -r answer; do say "{{\"type\":\"told\",\"answer\":$answer}}"; done"#
    );
    host.write(
        "a/claude.sh",
        "echo x >>starts; trap 'echo x >>ends; exit' TERM; settings; while :; do sleep 0.05; done",
    );
    let known = numbers.map(|n| worker(&host, n)).collect();
    host.ask(Ask::Start(bot(&host, &script, known)));
    host.say("u1", "go");

    let answers: Vec<String> = (0..16).map(|_| host.told().0).collect();
    let stopped = |n| format!("w{n} was stopped");
    for n in 1..=8 {
        let of_it = answers.iter().filter(|text| text.contains(&stopped(n)));
        assert!(of_it.count() > 0, "{answers:?}");
    }
    // None goes on after it was stopped.
    let since = Instant::now();
    while host.read("a/starts") != host.read("a/ends") {
        assert!(since.elapsed() < LIMIT, "one still runs");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Of a Hako Bots that is gone.
#[test]
fn says_what_became_of_the_workers_before_anything_else() {
    let host = Hako::new();
    let known = vec![
        Worker {
            title: "t \"1\" & <x>\n".into(),
            working: true,
            unread: true,
            ..worker(&host, 1)
        },
        Worker {
            unread: true,
            ..worker(&host, 2)
        },
        // On its way out, and with something that was never heard.
        Worker {
            working: true,
            unread: true,
            stopped: true,
            ..worker(&host, 4)
        },
    ];
    host.write("a/claude.sh", ECHO);
    let script = format!(
        "settings; hears; answers ok; hears; {}answers ok; {LISTENS}",
        starts(&host, "a")
    );
    host.ask(Ask::Start(bot(&host, &script, known)));
    host.say("u1", "go");

    let all = host.workers(|_| true);
    assert!(
        all[0].cut_off && !all[0].working && all[1].unread,
        "{all:?}"
    );
    let (text, wakes) = host.letter();
    assert!(!wakes);
    assert!(
        text.contains("title=\"t &quot;1&quot; &amp; &lt;x> \" state=\"cut off\""),
        "{text}"
    );
    assert!(text.contains("title=\"t2\" state=\"reply lost\""), "{text}");
    let lost = text.matches("What it said last could not reach you.");
    assert_eq!(lost.count(), 2, "{text}");
    assert!(!text.contains("t4"), "{text}");
    // No number is used twice.
    assert!(host.told().0.starts_with("w5 was started"));
}

/// Else it asks the user whether they are to go on.
#[test]
fn tells_the_bot_that_the_user_had_a_worker_go_on() {
    let host = Hako::new();
    let known = Worker {
        cut_off: true,
        ..worker(&host, 1)
    };
    host.write("a/claude.sh", ECHO);
    let script = format!("settings; hears; answers ok; {LISTENS}");
    host.ask(Ask::Start(bot(&host, &script, vec![known])));
    host.say_to("bot/w1", "u2", "go");
    host.say("u1", "go");
    let (text, wakes) = host.letter();
    assert!(text.contains("state=\"cut off\"") && !wakes, "{text}");
    let (text, wakes) = host.letter();
    assert!(
        text.contains("state=\"goes on, as the user wants\"") && !wakes,
        "{text}"
    );
}

/// It takes a moment to stop, and two at once would mix up the conversation.
#[test]
fn does_not_go_on_with_a_worker_before_the_last_one_is_gone() {
    let host = Hako::with(
        &[(
            "a",
            r#"trap 'sleep 0.5; echo gone >>log; exit' TERM; settings; echo "start $*" >>log
            hears; answers ok; read -r line || :; answers more; while :; do sleep 0.05; done"#,
        )],
        r#"answers ok; hears; answers ok; hears; calls message_worker '{"worker":"w1","message":"of the Bot"}'
        answers ok; while hears; do answers ok; done"#,
    );
    host.told();
    host.letter();
    host.ask_in("bot/w1", Ask::Stop);
    host.say_to("bot/w1", "u2", "of the user");
    host.say("u3", "tell it");

    let (text, error) = host.told();
    assert!(text.starts_with("It goes on") && !error, "{text}");
    host.line("bot/w1", "of the user");
    let log = host.read("a/log");
    let log: Vec<&str> = log.lines().collect();
    assert!(
        log[0].contains("--session-id") && log[1] == "gone",
        "{log:?}"
    );
    assert!(log[2].contains("--resume") && log.len() == 3, "{log:?}");
}

/// The user can stop it, or take something back, before it runs.
#[test]
fn hands_on_all_that_was_asked_while_a_worker_starts_in_order() {
    let host = Hako::with(
        &[(
            "a",
            r#"trap 'sleep 0.3; exit' TERM; settings; hears; answers ok
            if mkdir again 2>/dev/null; then while :; do sleep 0.05; done; fi
            while read -r line; do say "gets $line"; done"#,
        )],
        &format!("answers ok; {LISTENS}"),
    );
    host.letter();
    let line = |id: &str| json!({"type": "control_request", "request_id": id}).to_string();
    // Nobody asks for anything there.
    host.ask_in("bot/w1", Ask::Stop);
    host.ask_in(
        "bot/w1",
        Ask::Send {
            line: line("early"),
        },
    );
    host.next_of("nothing", |message| {
        (message.what == What::NotRunning).then_some(())
    });

    host.say_to("bot/w1", "u2", "first");
    host.say_to("bot/w1", "u3", "one");
    host.ask_in("bot/w1", Ask::Send { line: line("back") });
    host.say_to("bot/w1", "u4", "two");
    host.ask_in("bot/w1", Ask::Send { line: line("stop") });
    for part in ["\"one\"", "back", "\"two\"", "stop"] {
        let next = host.event("gets", "bot/w1", |event| match event {
            Event::Output { line } => line.strip_prefix("gets ").map(String::from),
            _ => None,
        });
        assert!(next.contains(part), "{part} before {next}");
    }
    let messages = format!("{:?}", host.messages.borrow());
    assert_eq!(messages.matches("NotRunning").count(), 1, "{messages}");
}

/// The Bot was to have it go on, and is gone: what else was asked is nothing to
/// start it for.
#[test]
fn starts_no_worker_only_to_stop_it() {
    let host = Hako::with(
        &[(
            "a",
            r#"echo x >>starts; trap 'until [ -e go ]; do sleep 0.02; done; exit' TERM
            settings; hears; answers ok; while :; do sleep 0.05; done"#,
        )],
        r#"answers ok; hears; answers ok; hears; calls message_worker '{"worker":"w1","message":"more"}'"#,
    );
    host.letter();
    host.line("bot", "idle");
    host.ask_in("bot/w1", Ask::Stop);
    host.say("u2", "have it go on");
    host.line("bot", "have it go on");
    host.workers(|all| all[0].working);
    std::thread::sleep(Duration::from_millis(200));
    let line = json!({"type": "control_request", "request_id": "stop"}).to_string();
    host.ask_in("bot/w1", Ask::Send { line });
    host.ask(Ask::Stop);
    host.ended("bot");
    host.write("a/go", "");
    host.ended("bot/w1");
    assert!(!host.workers(|all| !all[0].working)[0].stopped);
    host.is_heard("bot/w1");
    assert_eq!(host.read("a/starts"), "x\n");
}

/// What the user chose for it, and what it ran with, also while nothing of it runs.
#[test]
fn a_worker_runs_with_what_the_user_chose_for_it() {
    let choice = |model: &str, effort: &str| Choice {
        model: Some(model.into()),
        effort: Some(effort.into()),
    };
    let host = Hako::with(
        &[(
            "a",
            r#"echo "$@" >>arguments
            for is; do
              case "$before" in
                --model) model=${first:=$is} ;;
                --effort) effort=\"$is\" ;;
              esac
              before=$is
            done
            settings
            while hears; do answers ok; done"#,
        )],
        &format!("answers ok; {LISTENS}"),
    );
    let ran = host.workers(|all| all[0].ran_with.model.is_some());
    assert_eq!(ran[0].chosen, Choice::default());
    assert_eq!(ran[0].ran_with.model.as_deref(), Some("opus"));
    host.letter();

    host.ask_in("bot/w1", Ask::Choose(choice("haiku", "high")));
    let is = host.workers(|all| all[0].ran_with == choice("haiku", "high"));
    assert_eq!(is[0].chosen, choice("haiku", "high"));

    host.ask_in("bot/w1", Ask::Stop);
    host.ended("bot/w1");
    host.say_to("bot/w1", "u2", "go on");
    host.letter();
    host.ask_in("bot/w1", Ask::Stop);
    host.ended("bot/w1");
    host.ask_in("bot/w1", Ask::Choose(choice("opus", "low")));
    // It did not run with that yet.
    let is = host.workers(|all| all[0].chosen == choice("opus", "low"));
    assert_eq!(is[0].ran_with, choice("haiku", "high"));
    host.say_to("bot/w1", "u3", "go on");
    host.letter();
    let arguments = host.read("a/arguments");
    let arguments: Vec<&str> = arguments.lines().collect();
    assert_eq!(arguments.len(), 3, "{arguments:?}");
    assert!(!arguments[0].contains("--effort"), "{arguments:?}");
    for (at, with) in [
        (1, "--model haiku --effort high"),
        (2, "--model opus --effort low"),
    ] {
        assert!(arguments[at].contains(with), "{arguments:?}");
    }
    assert!(!format!("{:?}", host.messages.borrow()).contains("NotRunning"));
}

/// Of a Hako that did not know of it.
#[test]
fn reads_a_worker_that_an_older_hako_kept() {
    let host = Host::new();
    let mut kept = json!(worker(&host, 1));
    for new in ["chosen", "ran_with"] {
        kept.as_object_mut().unwrap().remove(new).unwrap();
    }
    assert_eq!(
        serde_json::from_value::<Worker>(kept).unwrap(),
        worker(&host, 1)
    );
}

/// Claude Code deletes it after some time.
#[test]
fn says_so_when_the_conversation_of_a_worker_is_gone() {
    let host = Hako::new();
    host.write("a/claude.sh", "echo 'No conversation found' >&2; exit 1");
    let script = format!(
        r#"settings; hears; calls message_worker '{{"worker":"w1","message":"more"}}'; answers ok
        {LISTENS}"#
    );
    let known = vec![worker(&host, 1)];
    host.ask(Ask::Start(bot(&host, &script, known)));
    host.say("u1", "go");
    let (text, error) = host.told();
    assert!(text.contains("No conversation found") && error, "{text}");
    assert!(text.contains("Start another one"), "{text}");

    // The user sees it where they wrote.
    host.say_to("bot/w1", "u2", "more");
    for _ in 0..2 {
        host.event("ends", "bot/w1", |event| {
            matches!(event, Event::NotStarted(_)).then_some(())
        });
    }
    host.say("u3", "hello");
    host.line("bot", "hello");
    let messages = format!("{:?}", host.messages.borrow());
    assert!(!messages.contains("not started"), "{messages}");
}

#[test]
fn starts_several_workers_at_once() {
    let host = Hako::new();
    let mut calls = String::new();
    for id in ["x", "y", "z"] {
        let task = json!({"title": id, "folder": host.folder().join(id), "prompt": id});
        let message = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": "start_worker", "arguments": task}});
        let call = json!({"type": "control_request", "request_id": id,
            "request": {"subtype": "mcp_message", "server_name": "hako", "message": message}});
        calls.push_str(&format!("say '{call}'\n"));
        host.write(&format!("{id}/claude.sh"), ECHO);
    }
    let script = format!(
        r#"settings; hears; {calls}
        while read -r answer; do say "{{\"type\":\"told\",\"answer\":$answer}}"; done"#
    );
    host.ask(Ask::Start(bot(&host, &script, Vec::new())));
    host.say("u1", "go");
    let mut answers = [(); 3].map(|()| host.told().0);
    answers.sort();
    for (answer, name) in answers.iter().zip(["w1", "w2", "w3"]) {
        assert!(
            answer.starts_with(&format!("{name} was started")),
            "{answer}"
        );
    }
}

/// A command does not have the Bot answer, and `/clear` has it forget.
#[test]
fn does_not_say_what_waits_with_a_command_of_the_user() {
    for (command, session) in [("/cost", ""), ("/clear", "session=new;")] {
        let host = Hako::with(
            &[("a", "settings; hears; awaits ../done; answers first; stay")],
            &format!("awaits go; answers ok; {session} hears; answers ok; {LISTENS}"),
        );
        host.told();
        host.write("done", "");
        host.workers(|all| all[0].unread);
        host.say("u2", command);
        host.is_heard("bot");
        host.write("go", "");

        host.line("bot", command);
        let (text, wakes) = host.letter();
        assert!(text.contains("\nfirst\n") && wakes, "{text}");
        assert_eq!(text.starts_with("<workers>"), command == "/clear", "{text}");
        host.line("bot", "<worker id");
    }
}

#[test]
fn tells_a_bot_in_a_new_conversation_who_there_is() {
    let host = Hako::new();
    let known = vec![
        worker(&host, 1),
        Worker {
            begun: false,
            ..worker(&host, 2)
        },
    ];
    let start = bot(&host, &format!("settings; {LISTENS}"), known);
    host.ask(Ask::Start(Start {
        session: Session::New(ID.into()),
        ..start
    }));
    let (text, wakes) = host.letter();
    assert!(text.contains("w1 \"t1\"") && !wakes, "{text}");
    assert!(text.contains("which never started"), "{text}");
}

/// The second one was asked while the first still waited for the Bot.
#[test]
fn tells_the_bot_of_each_question_with_what_the_user_says_next() {
    let host = Hako::with(
        &[
            ("a", &format!("awaits ../a2; {ASKS}")),
            ("b", &format!("awaits ../b2; {ASKS}")),
        ],
        &format!("awaits go; answers ok; {LISTENS}"),
    );
    host.told();
    host.told();
    host.write("a2", "");
    host.line("bot/w1", "requires_action");
    host.say("u2", "one");
    host.is_heard("bot");
    host.write("b2", "");
    host.line("bot/w2", "requires_action");
    host.say("u3", "two");
    host.is_heard("bot");
    host.write("go", "");
    assert!(host.letter().0.contains("id=\"w1\""));
    assert!(host.letter().0.contains("id=\"w2\""));
}

/// Hako quits. As the real one does, a worker says on its way out that all is
/// done.
#[test]
fn knows_what_the_end_of_all_cut_off() {
    let mut host = Hako::with(
        &[(
            "a",
            r#"trap 'background; state idle; exit' TERM; settings; hears; background '{"task_id":"t"}'
            answers ok; while :; do sleep 0.05; done"#,
        )],
        &format!("answers ok; {LISTENS}"),
    );
    host.letter();
    host.is_heard("bot");
    host.close();
    // It may be gone before it told of it. Then it was at work, last.
    while let Said::Message(message) = host.said() {
        if let What::Happened(numbered) = message.what
            && let Event::Workers(all) = numbered.event
        {
            assert!(all[0].working || all[0].cut_off, "{all:?}");
        }
    }
}

#[test]
fn tells_of_a_worker_before_what_is_said_to_it() {
    let host = Hako::with(&[("a", ECHO)], "answers ok");
    let mut is_known = false;
    loop {
        let Said::Message(message) = host.said() else {
            continue;
        };
        let What::Happened(numbered) = message.what else {
            continue;
        };
        match numbered.event {
            Event::Workers(all) => is_known = all[0].working,
            Event::Said { .. } if message.conversation == "bot/w1" => break,
            _ => {}
        }
    }
    assert!(is_known);
}

/// By Hako, and not by its Bot.
#[test]
fn only_lets_the_bot_know_of_a_worker_that_was_stopped() {
    let host = Hako::with(
        &[("a", "settings; hears; exec sleep 60")],
        &format!("answers ok; {LISTENS}"),
    );
    host.line("bot/w1", "started");
    host.ask_in("bot/w1", Ask::Stop);
    let (text, wakes) = host.letter();
    assert!(text.contains("state=\"cut off\"") && !wakes, "{text}");
}

/// While it was said to the Bot, or came with the answer of a tool.
#[test]
fn keeps_what_a_bot_got_that_ended_at_once() {
    let more = json!({"jsonrpc": "2.0", "id": "y", "method": "tools/call", "params":
        {"name": "message_worker", "arguments": {"worker": "w1", "message": "more"}}});
    for then in [
        "answers ok; read -r _; exit 1".to_string(),
        format!("awaits go; asks_hako y '{more}'; exit 1"),
    ] {
        let host = Hako::with(
            &[("a", "settings; hears; answers first; hears; stay")],
            &then,
        );
        host.workers(|all| all[0].unread);
        host.write("go", "");
        host.ended("bot");

        host.ask(Ask::Start(bot(
            &host,
            &format!("settings; {LISTENS}"),
            Vec::new(),
        )));
        let (text, wakes) = host.letter();
        assert!(text.contains("\nfirst\n") && !wakes, "{text}");
    }
}

/// It answers to that once it was started again, or to what the user says then.
#[test]
fn keeps_what_a_bot_that_ended_did_not_hear() {
    for says in [false, true] {
        let host = Hako::with(
            &[("a", "settings; hears; awaits ../go; answers done; stay")],
            "exit 1",
        );
        host.ended("bot");
        host.write("go", "");
        host.workers(|all| all[0].unread);

        host.ask(Ask::Start(bot(
            &host,
            &format!("settings; {LISTENS}"),
            Vec::new(),
        )));
        if says {
            host.say("u2", "more");
        }
        let (text, wakes) = host.letter();
        assert!(text.contains("\ndone\n") && wakes != says, "{text}");
    }
}

#[test]
fn tells_a_bot_whose_conversation_was_cleared_who_there_is() {
    let host = Hako::with(
        &[("a", ECHO)],
        &format!("answers ok; hears; answers ok; session=new; hears; answers ok; {LISTENS}"),
    );
    host.letter();
    host.say("u2", "/clear");
    let (text, wakes) = host.letter();
    assert!(text.starts_with("<workers>") && !wakes, "{text}");
    assert!(
        text.contains("w1 \"a\"") && text.contains("do it"),
        "{text}"
    );
}

#[test]
fn keeps_the_new_conversation_of_a_worker_that_was_cleared() {
    let host = Hako::with(
        &[(
            "a",
            "settings; hears; answers ok; session=new; cwd=/elsewhere; hears; answers ok; stay",
        )],
        &format!("answers ok; {LISTENS}"),
    );
    host.letter();
    host.say_to("bot/w1", "u2", "/clear");
    let all = host.workers(|all| all[0].sessions.len() == 2);
    assert_eq!(all[0].sessions[1], "new");
    assert_eq!(all[0].works_in, host.folder().join("a"));
}

/// The user deletes the Bot. It may have ended by itself before.
#[test]
fn stops_the_workers_with_their_bot() {
    for (then, runs) in [("stay", true), ("exit 1", false)] {
        let host = Hako::with(&[("a", "settings; hears; exec sleep 60")], then);
        host.line("bot/w1", "started");
        if !runs {
            host.write("claude.sh", "");
            host.workers(|all| all[0].begun);
        }
        host.ask(Ask::Stop);
        assert!(host.ended("bot/w1").asked);
    }
}

#[test]
fn has_the_workers_go_on_when_only_their_bot_stops() {
    let worker =
        "settings; hears; until [ -e go ]; do sleep 0.02; done; answers done; exec sleep 60";
    let host = Hako::with(&[("a", worker)], "exec sleep 60");
    host.line("bot/w1", "started");
    host.ask(Ask::StopOne);
    assert!(host.ended("bot").asked);
    host.write("a/go", "");
    host.line("bot/w1", "done");
    host.workers(|all| all[0].unread);
}

/// One that is to go on, once it has stopped, and one that the Bot asks for on
/// its way out.
#[test]
fn starts_no_worker_once_the_bot_is_to_stop() {
    let host = Hako::new();
    let task = json!({"title": "b", "folder": host.folder().join("b"), "prompt": "x"});
    let message = json!({"jsonrpc": "2.0", "id": "b", "method": "tools/call",
        "params": {"name": "start_worker", "arguments": task}});
    let call = json!({"type": "control_request", "request_id": "b",
        "request": {"subtype": "mcp_message", "server_name": "hako", "message": message}});
    host.write("call", &format!("{call}\n"));
    host.write("b/claude.sh", "touch ../started");
    host.write(
        "a/claude.sh",
        "trap 'sleep 0.5; exit' TERM; echo x >>starts; settings; hears; answers ok
        while :; do sleep 0.05; done",
    );
    let script = format!(
        "trap 'cat call; sleep 1; exit' TERM; settings; hears\n{}answers ok; hears; answers ok
        while :; do sleep 0.05; done",
        starts(&host, "a")
    );
    host.ask(Ask::Start(bot(&host, &script, Vec::new())));
    host.say("u1", "go");
    host.letter();
    host.ask_in("bot/w1", Ask::Stop);
    host.say_to("bot/w1", "u2", "more");
    host.ask(Ask::Stop);

    host.ended("bot");
    host.is_heard("bot");
    assert!(!host.folder().join("started").exists());
    assert_eq!(host.read("a/starts"), "x\n");
}

/// The user takes back what they said before the worker got to it.
#[test]
fn does_not_tell_the_bot_what_the_worker_was_not_told() {
    let host = Hako::with(
        &[(
            "a",
            r#"settings; hears; awaits ../go; lifecycle u2 cancelled; answers done; stay"#,
        )],
        &format!("answers ok; {LISTENS}"),
    );
    host.line("bot/w1", "started");
    host.say_to("bot/w1", "u2", "never mind");
    host.is_heard("bot/w1");
    host.write("go", "");
    let (text, _) = host.letter();
    assert!(!text.contains("never mind"), "{text}");
}

#[test]
fn keeps_a_conversation_that_is_to_go_on_under_its_id() {
    let host = Hako::new();
    let start = Start {
        session: Session::Resume("s1".into()),
        ..bot(
            &host,
            "settings; hears; answers ok; stay",
            vec![worker(&host, 1)],
        )
    };
    host.ask(Ask::Start(start));
    host.say("u1", "go");
    host.line("bot", "idle");
    // It would have been told who there is.
    host.say("u2", "more");
    let kept = host.catch_up(0).kept;
    assert!(!format!("{kept:?}").contains("isSynthetic"), "{kept:?}");
}
