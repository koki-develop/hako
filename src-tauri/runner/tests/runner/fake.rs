//! With a fake Claude Code, which can be made to do what the real one does only
//! now and then.

use std::fs::File;
use std::time::{Duration, Instant, SystemTime};

use hako_runner::messages::{
    Ask, Ended, Event, INITIALIZED, Keep, NotStarted, Numbered, Session, Start, Unread, What,
};
use serde_json::{Value, json};

use crate::host::{Host, ID};

const QUESTION: &str = r#"{"type":"control_request","request_id":"q1","request":{"subtype":"can_use_tool","input":{"command":"x \ud83d"}}}"#;

fn numbers(events: &[Numbered]) -> Vec<u64> {
    events.iter().map(|event| event.number).collect()
}

#[test]
fn starts_claude_code_where_and_as_it_is_told() {
    let host = Host::new();
    let start = host.fake(
        r#"settings
        printf '%s\n' "$@" >arguments
        { pwd; echo "$PATH"; echo "$CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS"; echo "$DISABLE_UPDATES"; } >about
        echo "$CLAUDE_CODE_RETRY_WATCHDOG $CLAUDE_CODE_RETRY_WATCHDOG_MAX_USAGE_LIMIT_WAIT_MS" >>about
        exit 3"#,
    );
    let arguments = |session: &str| {
        format!(
            "--print\n--verbose\n--input-format\nstream-json\n--output-format\nstream-json\n\
             --replay-user-messages\n--permission-prompt-tool\nstdio\n--system-prompt-snapshot\noff\n{session}\n{ID}\n\
             --model\nopus\n"
        )
    };
    let start = Start {
        path: "/opt/tools:/usr/bin:/bin".into(),
        arguments: vec!["--model".into(), "opus".into()],
        ..start
    };

    host.ask(Ask::Start(start.clone()));
    assert_eq!(host.happens().event, Event::Started);
    let ended = host.end();
    assert!(ended.status.contains('3'), "{ended:?}");
    assert_eq!(host.read("arguments"), arguments("--session-id"));
    assert_eq!(
        host.read("about"),
        format!(
            "{}\n/opt/tools:/usr/bin:/bin\n1\n1\n1 1\n",
            host.folder().display()
        )
    );

    host.ask(Ask::Start(Start {
        session: Session::Resume(ID.into()),
        ..start
    }));
    host.end();
    assert_eq!(host.read("arguments"), arguments("--resume"));
}

#[test]
fn sends_nothing_before_the_settings_are_known_to_be_read() {
    let host = Host::new();
    host.start(
        r#"read -r first
        # Nothing else may come before the answer.
        sleep 0.3
        say '{"type":"control_response","response":{"subtype":"success","request_id":"hako-runner-settings","response":{}}}'
        while read -r line; do say "got $line"; done"#,
    );
    host.say("a", "one");
    host.say("b", "two");

    assert_eq!(host.happens().event, Event::Started);
    for text in [INITIALIZED, "one", "two"] {
        let Event::Output { line } = host.happens().event else {
            panic!();
        };
        assert!(line.starts_with("got ") && line.contains(text), "{line}");
    }
}

#[test]
fn does_not_start_with_settings_that_cannot_be_read() {
    let host = Host::new();
    host.start(
        r#"settings '{"file":"/x/settings.json","path":"permissions.defaultMode","message":"Invalid value"}'
        while read -r line; do echo "$line" >>got; done"#,
    );
    host.say("a", "rm -rf");

    assert_eq!(
        host.does_not_start(),
        NotStarted::Settings(vec![Unread {
            file: "/x/settings.json".into(),
            path: "permissions.defaultMode".into(),
            message: "Invalid value".into(),
        }])
    );
    assert_eq!(host.read("got"), "");

    // Once they are right.
    host.start("settings; stay");
    assert_eq!(host.happens().event, Event::Started);
}

#[test]
fn does_not_start_when_the_question_about_the_settings_is_not_understood() {
    for (answer, why) in [
        (
            r#"{"subtype":"error","request_id":"hako-runner-settings","error":"Unsupported"}"#,
            "Unsupported",
        ),
        (
            r#"{"subtype":"success","request_id":"hako-runner-settings","response":{"errors":"new"}}"#,
            "does not know",
        ),
    ] {
        let host = Host::new();
        host.start(&format!(
            r#"read -r _; say '{{"type":"control_response","response":{answer}}}'; stay"#
        ));
        let NotStarted::Other(said) = host.does_not_start() else {
            panic!();
        };
        assert!(said.contains(why), "{said}");
    }
}

#[test]
fn says_why_claude_code_did_not_start() {
    let host = Host::new();

    host.ask(Ask::Start(Start {
        program: "/nowhere/claude".into(),
        ..host.fake("")
    }));
    let NotStarted::Other(why) = host.does_not_start() else {
        panic!();
    };
    assert!(why.contains("/nowhere/claude"), "{why}");

    host.start("echo 'No conversation found' >&2; exit 1");
    let NotStarted::Other(why) = host.does_not_start() else {
        panic!();
    };
    assert!(why.contains("No conversation found"), "{why}");
}

#[test]
fn keeps_the_settings_themselves_to_itself() {
    let host = Host::new();
    host.start("settings; say done; stay");

    host.line_with("done");
    let all = format!("{:?}", host.catch_up(0).kept);
    assert!(!all.contains("secret"), "{all}");
}

#[test]
fn hands_on_every_line_as_it_is() {
    let host = Host::new();
    host.start(
        r#"settings
        say '{"type":"assistant","text":"half \ud83d of one","n":1.10}'
        say 'not JSON'
        stay"#,
    );

    host.line_with(r#"{"type":"assistant","text":"half \ud83d of one","n":1.10}"#);
    host.line_with("not JSON");
}

#[test]
fn does_not_start_a_conversation_twice_at_once() {
    let host = Host::new();
    host.start("echo x >>starts; settings; stay");
    host.happens();
    host.start("echo x >>starts; settings; stay");

    host.ask(Ask::Stop);
    assert!(host.end().asked);
    assert_eq!(host.read("starts"), "x\n");
}

#[test]
fn catches_up_with_no_gap_and_nothing_twice_while_more_comes() {
    let host = Host::new();
    host.start("settings; i=0; while [ $i -lt 3000 ]; do say $i; i=$((i + 1)); done; stay");

    let mut last = 0;
    let mut asked = 0;
    while last < 3001 {
        // The window is closed here: what comes meanwhile is not looked at.
        if last >= asked * 500 {
            asked += 1;
            let caught = host.catch_up(last);
            assert!(caught.running);
            assert_eq!(
                numbers(&caught.kept),
                (last + 1..=caught.newest).collect::<Vec<_>>()
            );
            last = caught.newest;
            continue;
        }
        let next = host.happens();
        assert_eq!(next.number, last + 1);
        last = next.number;
    }
    assert!(asked > 1, "it never had to catch up");
}

#[test]
fn says_what_is_missing_when_it_was_forgotten_or_never_there() {
    let host = Host::new();
    host.start("settings; say 2; say 3; say 4; stay");
    host.line_with("4");

    host.ask(Ask::Forget { through: 2 });
    let caught = host.catch_up(1);
    assert_eq!((caught.forgotten, caught.newest), (2, 4));
    assert_eq!(numbers(&caught.kept), [3, 4]);

    // Of a runner that is gone.
    let caught = host.catch_up(9);
    assert_eq!((caught.newest, caught.kept.len()), (4, 0));

    // More than there is, and once more.
    host.ask(Ask::Forget { through: 9 });
    host.ask(Ask::Forget { through: 1 });
    let caught = host.catch_up(0);
    assert_eq!((caught.forgotten, caught.newest), (4, 4));
    assert!(caught.kept.is_empty());
}

#[test]
fn keeps_what_happened_after_the_end_and_goes_on_with_the_numbers() {
    let host = Host::new();
    host.start("settings; say last");
    host.end();

    let caught = host.catch_up(1);
    assert!(!caught.running);
    assert_eq!(numbers(&caught.kept), [2, 3]);
    assert!(matches!(caught.kept[1].event, Event::Ended(_)));

    host.start("settings; stay");
    assert_eq!(host.happens().number, 4);
}

#[test]
fn says_so_when_the_conversation_does_not_run() {
    let host = Host::new();
    for ask in [
        Ask::Send { line: "{}".into() },
        Ask::CatchUp { after: 0 },
        Ask::Stop,
    ] {
        host.ask(ask);
        assert_eq!(host.next(), What::NotRunning);
    }

    host.start("settings");
    host.end();
    for ask in [Ask::Send { line: "{}".into() }, Ask::Stop] {
        host.ask(ask);
        assert_eq!(host.next(), What::NotRunning);
    }
}

#[test]
fn asks_again_until_it_is_answered() {
    let host = Host::new();
    host.start(&format!(
        r#"settings; say '{QUESTION}'; read -r answer; say "answered with $answer"; stay"#
    ));
    let question = host.line_with("can_use_tool");
    host.ask(Ask::Forget {
        through: question.number,
    });

    let caught = host.catch_up(question.number);
    assert!(caught.kept.is_empty());
    assert_eq!(caught.unanswered, [question]);

    host.ask(Ask::Send {
        line: r#"{"type":"control_response","response":{"subtype":"success","request_id":"q1","response":{"behavior":"allow"}}}"#
            .into(),
    });
    host.line_with("answered with");
    assert!(host.catch_up(0).unanswered.is_empty());
}

#[test]
fn begins_with_the_tools_of_hako_only_when_it_is_to_have_them() {
    for (tools, servers) in [(true, json!(["hako"])), (false, json!([]))] {
        let host = Host::new();
        host.ask(Ask::Start(Start {
            tools,
            ..host.fake(
                r#"settings
                echo "$initialize" >initialize
                say '{"type":"control_response","response":{"request_id":"hako-runner-initialize","response":{"models":[]}}}'
                stay"#,
            )
        }));

        // The answer is for whoever shows the models.
        host.line_with(INITIALIZED);
        let begins: Value = serde_json::from_str(&host.read("initialize")).unwrap();
        assert_eq!(begins["request_id"], INITIALIZED);
        assert_eq!(begins["request"]["subtype"], "initialize");
        assert_eq!(begins["request"]["sdkMcpServers"], servers);
    }
}

#[test]
fn answers_for_its_tools_itself_and_tells_nobody() {
    let host = Host::new();
    host.start(&format!(
        r#"settings
        for message in \
          '{{"jsonrpc":"2.0","id":0,"method":"initialize","params":{{"protocolVersion":"2025-11-25"}}}}' \
          '{{"jsonrpc":"2.0","method":"notifications/initialized"}}' \
          '{{"jsonrpc":"2.0","id":1,"method":"tools/list"}}' \
          '{{"jsonrpc":"2.0","id":"p","method":"ping"}}' \
          '{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"none","arguments":{{}}}}}}' \
          '{{"jsonrpc":"2.0","id":3,"method":"resources/list"}}'
        do
          asks_hako m1 "$message"
          echo "$answer" >>answers
          # What it is sent comes back.
          say "$answer"
        done
        say '{QUESTION}'
        stay"#
    ));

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
    assert_eq!(
        (&tools["id"], &tools["result"]),
        (&json!(1), &json!({"tools": []}))
    );
    assert_eq!((&ping["id"], &ping["result"]), (&json!("p"), &json!({})));
    assert_eq!(
        (&called["id"], &called["error"]["code"]),
        (&json!(2), &json!(-32602))
    );
    assert_eq!(
        (&unknown["id"], &unknown["error"]["code"]),
        (&json!(3), &json!(-32601))
    );
}

/// The words of an MCP server come as they are.
#[test]
fn asks_again_what_has_half_an_emoji_in_it() {
    let host = Host::new();
    host.start(
        r#"settings
        say '{"type":"control_request","request_id":"q1","request":{"subtype":"elicitation","message":"x \ud83d"}}'
        stay"#,
    );
    let question = host.line_with("elicitation");
    assert_eq!(host.catch_up(0).unanswered, [question]);
}

#[test]
fn hands_on_the_answers_to_the_questions_of_whoever_asks() {
    let host = Host::new();
    host.start(&format!(
        r#"settings; asks_hako m1 '{{"jsonrpc":"2.0","id":1,"method":"ping"}}'; say "$answer"
        say '{QUESTION}'; read -r answer; say "$answer"; stay"#
    ));
    host.line_with("can_use_tool");
    host.ask(Ask::Send {
        line: r#"{"type":"control_response","response":{"subtype":"success","request_id":"q1","response":{"behavior":"allow"}}}"#
            .into(),
    });
    host.line_with(r#""request_id":"q1""#);
}

#[test]
fn does_not_ask_again_what_was_taken_back_or_is_of_a_process_that_ended() {
    let host = Host::new();
    host.start(&format!(
        r#"settings; say '{QUESTION}'; say '{{"type":"control_cancel_request","request_id":"q1"}}'; stay"#
    ));
    host.line_with("control_cancel_request");
    assert!(host.catch_up(0).unanswered.is_empty());
    host.ask(Ask::Stop);
    host.end();

    host.start(&format!("settings; say '{QUESTION}'"));
    host.end();
    assert!(host.catch_up(0).unanswered.is_empty());
    host.start("settings; stay");
    assert_eq!(host.happens().event, Event::Started);
    assert!(host.catch_up(0).unanswered.is_empty());
}

#[test]
fn knows_an_answer_that_was_cut_off_from_one_that_was_done() {
    let (cut_off, background) = (true, true);
    for (what, script, expected) in [
        (
            "done",
            "reached a; state running; state idle",
            (false, false),
        ),
        (
            "in the middle",
            "reached a; state running",
            (cut_off, false),
        ),
        (
            "waiting for an answer",
            "reached a; state running; state requires_action",
            (cut_off, false),
        ),
        (
            "said while it was at work, before it got to it",
            "state running; state idle",
            (cut_off, false),
        ),
        (
            "taken back before it got to it",
            r#"state running; say '{"type":"command_lifecycle","command_uuid":"a","state":"queued"}'; say '{"type":"command_lifecycle","command_uuid":"a","state":"cancelled"}'; state idle"#,
            (false, false),
        ),
        (
            "said by no person, which may not come back",
            r#"state running; say '{"type":"command_lifecycle","command_uuid":"a","state":"started"}'; state idle"#,
            (false, false),
        ),
        (
            "with a command left running",
            "reached a; state running; background '{\"task_id\":\"t\"}'; state idle",
            (false, background),
        ),
        (
            "with a command that was left running and is done",
            "reached a; state running; background '{\"task_id\":\"t\"}'; background; state idle",
            (false, false),
        ),
    ] {
        let host = Host::new();
        host.start(&format!("settings; read -r _; {script}"));
        host.say("a", "hello");

        let ended = host.end();
        assert_eq!((ended.cut_off, ended.background), expected, "{what}");
        assert!(!ended.asked);
    }
}

#[test]
fn stops_and_says_what_that_cut_off() {
    let host = Host::new();
    // As the real one does, it says that all is done on its way out.
    host.start(
        r#"trap 'background; state idle; exit 143' TERM
        settings; read -r _; reached a; state running; background '{"task_id":"t"}'
        while :; do sleep 0.05; done"#,
    );
    host.say("a", "hello");
    host.line_with("task_id");
    host.ask(Ask::Stop);

    let Ended {
        asked,
        cut_off,
        background,
        status,
        ..
    } = host.end();
    assert!(asked && cut_off && background);
    assert!(status.contains("143"), "{status}");
}

#[test]
fn stops_while_it_starts() {
    let host = Host::new();
    host.start("exec sleep 60");
    host.ask(Ask::Stop);

    let started = Instant::now();
    assert!(host.end().asked);
    assert!(started.elapsed() < Duration::from_secs(4));
}

#[test]
fn kills_what_does_not_stop() {
    let host = Host::new();
    host.start("trap '' TERM; settings; while :; do sleep 0.05; done");
    host.happens();
    let asked = Instant::now();
    host.ask(Ask::Stop);

    let ended = host.end();
    assert!(ended.status.contains('9'), "{ended:?}");
    assert!(asked.elapsed() >= Duration::from_secs(5));
}

/// The hooks of the user run while Claude Code stops, and can take
/// their time.
#[test]
fn kills_what_does_not_stop_after_its_settings_were_not_read() {
    let host = Host::new();
    host.start(
        r#"trap '' TERM; settings '{"file":"/x","path":"y","message":"z"}'; while :; do sleep 0.05; done"#,
    );
    assert!(matches!(host.does_not_start(), NotStarted::Settings(_)));
}

#[test]
fn takes_nothing_more_once_it_is_to_stop() {
    let host = Host::new();
    host.start("trap 'sleep 0.5; exit' TERM; settings; while :; do sleep 0.05; done");
    host.happens();
    host.ask(Ask::Stop);
    host.say("a", "hello");

    assert_eq!(host.next(), What::NotRunning);
    assert!(!host.end().cut_off);
}

#[test]
fn does_not_kill_the_next_one_for_the_last() {
    let host = Host::new();
    host.start("settings; stay");
    host.happens();
    host.ask(Ask::Stop);
    host.end();
    host.start("settings; sleep 6; say 'still here'; stay");

    host.line_with("still here");
}

#[test]
fn reads_what_it_writes_to_standard_error_and_tells_the_end_of_it() {
    let host = Host::new();
    // More than a pipe holds.
    host.start(
        "settings; i=0; while [ $i -lt 20000 ]; do echo \"error $i\" >&2; i=$((i + 1)); done; say done",
    );

    host.line_with("done");
    let error = host.end().error;
    assert_eq!(error.lines().count(), 20);
    assert!(error.ends_with("error 19999"), "{error}");
}

#[test]
fn runs_conversations_beside_each_other() {
    let host = Host::new();
    host.start("settings; stay");
    host.happens();
    host.ask_in("other", Ask::Stop);
    host.ask(Ask::CatchUp { after: 0 });

    // What is said of the other one is said under its name.
    let of_the_other = host.message();
    assert_eq!(of_the_other.conversation, "other");
    assert_eq!(of_the_other.what, What::NotRunning);
    assert!(matches!(host.next(), What::CaughtUp { running: true, .. }));
}

/// How many days from now the file of a conversation is, by its time.
fn ahead(host: &Host, session: &str) -> i64 {
    let file = host.folder().join(format!("logs/-a/{session}.jsonl"));
    let time = file.metadata().unwrap().modified().unwrap();
    match time.duration_since(SystemTime::now()) {
        Ok(ahead) => (ahead.as_secs() / 86400).cast_signed(),
        Err(error) => -(error.duration().as_secs() / 86400).cast_signed(),
    }
}

/// It keeps conversations as Claude Code does, and writes once more as it ends.
#[test]
fn has_claude_code_keep_the_conversations_it_is_told_to() {
    let host = Host::new();
    let old = SystemTime::now() - Duration::from_secs(29 * 86400);
    for session in ["earlier", "theirs"] {
        host.write(&format!("logs/-a/{session}.jsonl"), "");
        let file = File::open(host.folder().join(format!("logs/-a/{session}.jsonl")));
        file.unwrap().set_modified(old).unwrap();
    }
    let start = host.fake(
        r#"idle() { say "{\"type\":\"system\",\"subtype\":\"session_state_changed\",\"state\":\"idle\",\"session_id\":\"$1\"}"; }
        trap 'sleep 0.1; echo >>logs/-a/second.jsonl; exit' TERM
        settings
        echo >logs/-a/first.jsonl
        idle first
        read -r _
        echo >logs/-a/second.jsonl
        idle second
        read -r _
        echo >>logs/-a/second.jsonl
        say written
        while :; do sleep 0.1; done"#,
    );
    host.ask(Ask::Start(Start {
        keep: Some(Keep {
            logs: host.folder().join("logs"),
            earlier: vec!["earlier".into(), "gone".into()],
        }),
        ..start
    }));
    host.line_with("first");
    assert!(ahead(&host, "first") > 360);
    assert!(ahead(&host, "earlier") > 360);

    host.say("1", "/clear");
    host.line_with("second");
    assert!(ahead(&host, "second") > 360);
    host.say("2", "x");
    host.line_with("written");
    assert_eq!(ahead(&host, "second"), 0);

    host.ask(Ask::Stop);
    host.end();
    assert!(ahead(&host, "second") > 360);
    assert!(ahead(&host, "first") > 360);
    assert!(ahead(&host, "theirs") < -28);
}

#[test]
fn keeps_the_conversations_when_hako_quits() {
    let mut host = Host::new();
    host.write("logs/-a/x", "");
    let start = host.fake(&format!(
        "trap 'echo >>logs/-a/{ID}.jsonl; exit' TERM
        settings
        echo >logs/-a/{ID}.jsonl
        say written
        while :; do sleep 0.1; done"
    ));
    let keep = Keep {
        logs: host.folder().join("logs"),
        earlier: vec![],
    };
    host.ask(Ask::Start(Start {
        keep: Some(keep),
        ..start
    }));
    host.line_with("written");
    host.close();
    host.over();
    assert!(ahead(&host, ID) > 360);
}
