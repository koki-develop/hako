//! With a fake Claude Code, which can be made to do what the real one does only
//! now and then.

use std::fs::File;
use std::time::{Duration, Instant, SystemTime};

use hako_runner::messages::{
    Ask, Choice, Ended, Event, INITIALIZED, Keep, NotStarted, Numbered, Session, Start, Unread,
    What, Workers,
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

/// The whole has all that is in them, and they are a great many.
#[test]
fn keeps_no_piece_of_what_is_written_to_the_end() {
    let host = Host::new();
    host.start(
        r#"settings
        piece() { say "{\"type\":\"stream_event\",\"event\":{\"n\":$1},\"parent_tool_use_id\":$2}"; }
        whole() { say "{\"type\":\"assistant\",\"n\":$1,\"parent_tool_use_id\":$2}"; }
        piece 2 null; piece 3 '"toolu_1"'; say 4; piece 5 null
        whole 6 null; piece 7 null; whole 8 '"toolu_1"'; stay"#,
    );
    let last = host.line_with(r#""n":8"#);
    assert_eq!(last.number, 8);

    let caught = host.catch_up(0);
    assert_eq!(numbers(&caught.kept), [1, 4, 6, 7, 8]);
    // Nothing is missing.
    assert_eq!((caught.forgotten, caught.newest), (0, 8));

    host.ask(Ask::Forget { through: 6 });
    let caught = host.catch_up(0);
    assert_eq!(numbers(&caught.kept), [7, 8]);
    assert_eq!((caught.forgotten, caught.newest), (6, 8));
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
    let workers = Box::new(Workers {
        arguments: Vec::new(),
        logs: "/".into(),
        worktrees: "/".into(),
        known: Vec::new(),
    });
    for (workers, servers) in [(Some(workers), json!(["hako"])), (None, json!([]))] {
        let host = Host::new();
        host.ask(Ask::Start(Start {
            workers,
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

fn choice(model: Option<&str>, effort: Option<&str>) -> Choice {
    Choice {
        model: model.map(String::from),
        effort: effort.map(String::from),
    }
}

/// What the settings say has a secret beside it.
const RUNS: &str = r#"
    settled='"env":{"KEY":"secret"},"model":"settled","modelSettings":{"settled":{"effortLevel":"low"}}'
    settings"#;

/// The next time that it says what it runs with, after nothing but lines.
fn runs(host: &Host) -> (String, Option<String>) {
    loop {
        match host.happens().event {
            Event::Runs { model, effort } => return (model, effort),
            Event::Started | Event::Output { .. } => {}
            other => panic!("{other:?}"),
        }
    }
}

fn as_told((model, effort): &(String, Option<String>)) -> (&str, Option<&str>) {
    (model, effort.as_deref())
}

#[test]
fn starts_with_what_was_chosen() {
    let host = Host::new();
    let start = host.fake(
        r#"model=opus effort='"high"'; settings; echo "$@" >arguments
        stay"#,
    );
    host.ask(Ask::Start(Start {
        runs: choice(Some("opus"), Some("high")),
        ..start
    }));

    assert_eq!(as_told(&runs(&host)), ("opus", Some("high")));
    assert!(
        host.read("arguments")
            .ends_with(" --model opus --effort high\n")
    );
}

#[test]
fn goes_back_to_the_settings_before_it_reads_anything_when_it_is_resumed() {
    let host = Host::new();
    let start = host.fake(&format!(r#"{RUNS}; read -r _; say "$model reads"; stay"#));
    host.ask(Ask::Start(Start {
        session: Session::Resume(ID.into()),
        ..start
    }));
    host.say("a", "one");

    // The settings have the effort themselves.
    assert_eq!(as_told(&runs(&host)), ("settled", None));
    host.line_with("settled reads");
    let all = format!("{:?}", host.catch_up(0).kept);
    assert!(!all.contains("secret") && !all.contains("hako-runner-runs"));
}

#[test]
fn sets_no_model_that_it_has_when_it_is_resumed() {
    let host = Host::new();
    let start = host.fake(&format!(
        r#"models='{{"value":"settled","resolvedModel":"before","displayName":"x"}}'; {RUNS}; read -r _; say "$model reads"; stay"#
    ));
    host.ask(Ask::Start(Start {
        session: Session::Resume(ID.into()),
        ..start
    }));
    host.say("a", "one");
    assert_eq!(as_told(&runs(&host)), ("before", None));
    host.line_with("before reads");
}

#[test]
fn changes_what_it_runs_with_and_goes_back_to_the_settings() {
    let host = Host::new();
    host.start(&format!("model=settled; {RUNS}; stay"));
    assert_eq!(as_told(&runs(&host)), ("settled", None));

    host.ask(Ask::Choose(choice(Some("opus"), Some("max"))));
    assert_eq!(as_told(&runs(&host)), ("opus", Some("max")));
    // Told once, however often it was chosen meanwhile.
    host.ask(Ask::Choose(choice(Some("haiku"), Some("max"))));
    host.ask(Ask::Choose(choice(Some("sonnet"), Some("high"))));
    assert_eq!(as_told(&runs(&host)), ("sonnet", Some("high")));
    // Told also when it changes nothing, as the choice can have promised something else.
    for _ in 0..2 {
        host.ask(Ask::Choose(Choice::default()));
        assert_eq!(as_told(&runs(&host)), ("settled", Some("low")));
    }

    host.ask(Ask::Stop);
    host.end();
    host.ask(Ask::Choose(Choice::default()));
    assert_eq!(host.next(), What::NotRunning);
}

/// It asks Anthropic about a model that it does not know, however long that takes.
#[test]
fn stops_while_a_model_is_being_set() {
    let host = Host::new();
    // Like `read`, but it never says that the model is set.
    let hears = r#"while command read -r taken; do
        case "$taken" in
          *'"set_model"'*) say setting ;;
          *'"hako-runner-runs'*) runs ;;
          *) say "gets $taken" ;;
        esac
      done"#;
    host.start(&format!("model=settled; {RUNS}; {hears}"));
    runs(&host);
    host.ask(Ask::Choose(choice(Some("other"), None)));
    host.line_with("setting");
    host.say("a", "one");
    let line = r#"{"type":"control_request","request_id":"stop"}"#.into();
    host.ask(Ask::Send { line });
    host.say("b", "two");
    host.line_with("one");
    host.line_with("stop");
    let all = format!("{:?}", host.catch_up(0).kept);
    assert!(!all.contains("two"), "{all}");
}

#[test]
fn says_so_when_the_user_changed_what_it_runs_with_in_the_conversation() {
    let host = Host::new();
    host.start(&format!(
        "model=settled; {RUNS}; hears; model=opus; answers ok; stay"
    ));
    assert_eq!(as_told(&runs(&host)), ("settled", None));
    host.say("a", "/model opus");
    assert_eq!(as_told(&runs(&host)), ("opus", None));
}

#[test]
fn goes_on_when_it_does_not_say_what_it_runs_with() {
    let host = Host::new();
    let start = host.fake(&format!(
        r#"{RUNS}; runs() {{ say '{{"type":"control_response","response":{{"subtype":"error","request_id":"hako-runner-runs-1","error":"x"}}}}'; }}
        hears; answers ok; stay"#
    ));
    host.ask(Ask::Start(Start {
        session: Session::Resume(ID.into()),
        ..start
    }));
    host.say("a", "one");
    host.line_with(r#""result":"ok""#);
    // It is at work until it says this, which is after its answer.
    host.line_with(r#""state":"idle""#);
    host.ask(Ask::Stop);
    assert!(!host.end().cut_off);
}
