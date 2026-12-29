//! Questions, and what the user answers.

use super::*;

#[test]
fn asks_the_user_for_a_worker_and_keeps_nothing_else_of_it() {
    let hako = ready(&[]);
    hako.open();
    hako.start();
    let hear = hako.hears.recv().unwrap();
    while hako.told() != Told::Now(State::Idle) {}
    hako.happens(
        &hear,
        Event::Workers(vec![worker(1, "一つ目"), worker(2, "二つ目")]),
    );
    while !matches!(hako.told(), Told::Known(known) if known.len() == 2) {}
    let id = |number: u64| format!("{}/w{number}", hako.bot.id);
    let says = |number: u64, line: &str| {
        let line = line.into();
        hako.happens_in(&id(number), &hear, Event::Output { line });
    };
    let asks = |number: u64, question: &str, tool: &str, input: &str| {
        says(
            number,
            &format!(
                r#"{{"type":"control_request","request_id":"{question}","request":{{"subtype":"can_use_tool","tool_name":"{tool}","input":{input}}}}}"#
            ),
        );
    };
    let asking = || {
        let Told::Asking(asking) = hako.told() else {
            panic!();
        };
        let of = |asking: WorkerAsks| format!("{} {}", asking.title, asking.question.id);
        asking.into_iter().map(of).collect::<Vec<_>>()
    };
    let next = |number: u64| {
        let asked = hako.asked.try_recv().ok()?;
        assert_eq!(asked.conversation, id(number));
        Some(asked.ask)
    };

    says(1, r#"{"type":"assistant","message":{"content":[]}}"#);
    asks(1, "q1", "Bash", r#"{"command":"ls"}"#);
    assert_eq!(asking(), ["一つ目 q1"]);
    // The Bot itself goes on.
    let row = hako.row();
    assert!(row.workers[0].asks && !row.asks && !row.unread);
    assert!(hako.say("やあ"));
    assert_eq!(hako.sent().1, "やあ");
    asks(2, "q2", "Edit", r#"{"file_path":"/a"}"#);
    while !matches!(hako.told(), Told::Changed(_)) {}
    while hako.told() != Told::Now(State::Working) {}
    assert_eq!(asking(), ["二つ目 q2", "一つ目 q1"]);

    hako.talks.answer(&id(1), "q1", &Answer::Yes);
    assert_eq!(asking(), ["二つ目 q2"]);
    assert!(matches!(next(1), Some(Ask::Send { line }) if line.contains("allow")));
    hako.talks.answer(&id(1), "q1", &Answer::No);
    says(2, r#"{"type":"control_cancel_request","request_id":"q2"}"#);
    assert!(asking().is_empty());
    asks(1, "q3", "Bash", r#"{"command":"ls"}"#);
    assert_eq!(asking(), ["一つ目 q3"]);
    hako.happens_in(&id(1), &hear, cut_off());
    assert!(asking().is_empty());
    assert_eq!(next(1), Some(Ask::Forget { through: 1 }));

    // Also to go ahead with a plan.
    asks(1, "q4", "ExitPlanMode", r##"{"plan":"# a"}"##);
    assert_eq!(asking(), ["一つ目 q4"]);
    hako.talks.answer(&id(1), "q4", &Answer::Yes);
    assert!(matches!(next(1), Some(Ask::Send { line }) if line.contains("allow")));
    assert!(asking().is_empty());
    says(
        1,
        r#"{"type":"system","subtype":"session_state_changed","state":"idle","session_id":"s"}"#,
    );
    assert_eq!(next(1), Some(Ask::Forget { through: 1 }));
    assert_eq!(next(1), None);
}

#[test]
fn answers_each_question_so_that_claude_code_does_not_wait_for_ever() {
    let hako = ready(&[]);
    hako.open();
    hako.start();
    let hear = hako.hears.recv().unwrap();
    for (subtype, expected) in [("elicitation", "cancel"), ("new", "error")] {
        // Cut inside an emoji.
        hako.line(
            &hear,
            &format!(r#"{{"type":"control_request","request_id":"q1","request":{{"subtype":"{subtype}","input":"\\ud83d"}}}}"#),
        );
        let Ask::Send { line } = hako.asked() else {
            panic!();
        };
        assert!(line.contains("q1") && line.contains(expected), "{line}");
    }
}

#[test]
fn waits_for_what_the_user_answers() {
    let hako = ready(&["a"]);
    hako.log("a", &(answer("a", "a") + "\n"));
    hako.open();
    hako.start();
    let hear = hako.hears.recv().unwrap();
    while hako.told() != Told::Now(State::Idle) {}
    assert!(hako.say("やあ"));
    hako.sent();
    hako.state(&hear, "running", "a");
    while hako.told() != Told::Now(State::Working) {}
    let asks = |id: &str| {
        hako.line(
            &hear,
            &format!(r#"{{"type":"control_request","request_id":"{id}","request":{{"subtype":"can_use_tool","tool_name":"Bash","input":{{"command":"{id}"}}}}}}"#),
        );
    };
    let asked = |expected: &str| matches!(hako.told(), Told::Now(State::Asks(question)) if question.id == expected);
    let answered = || {
        let Ask::Send { line } = hako.asked() else {
            panic!();
        };
        line
    };
    let row = || hako.talks.rows().unwrap().remove(0);

    // The oldest one first.
    asks("1");
    assert!(asked("1"));
    asks("2");
    assert_eq!((row().at_work, row().says.as_str()), (false, RUN));
    assert!(row().asks && !row().unread && !hako.talks.is_any_busy());
    hako.talks.answer(&hako.bot.id, "1", &Answer::Yes);
    assert!(asked("2"));
    assert!(answered().contains("allow"));
    // It is answered already.
    hako.talks.answer(&hako.bot.id, "1", &Answer::No);
    hako.line(
        &hear,
        r#"{"type":"control_cancel_request","request_id":"2"}"#,
    );
    assert_eq!(hako.told(), Told::Now(State::Working));
    assert_eq!((row().at_work, row().says.as_str()), (true, "a"));

    // Seen, it is not forgotten.
    asks("2");
    hako.talks.in_front(true);
    assert!(row().asks);
    hako.talks.close();
    assert!(row().asks);
    hako.open();
    hako.talks.answer(&hako.bot.id, "2", &Answer::No);
    assert!(answered().contains("interrupt"));
    while hako.told() != Told::Now(State::Working) {}

    // What is said before the user sees them answers none, and what is said after
    // that all of them.
    asks("3");
    asks("4");
    assert!(asked("3"));
    assert!(hako.say("まだ") && hako.reply("/clear"));
    assert_eq!([hako.sent().1, hako.sent().1], ["まだ", "/clear"]);
    assert_eq!(row().says, RUN);
    assert!(hako.reply("やめて"));
    assert_eq!(hako.sent().1, "やめて");
    for id in ["3", "4"] {
        let line = answered();
        assert!(line.contains(id) && line.contains("deny") && !line.contains("interrupt"));
    }

    asks("5");
    hako.happens(&hear, cut_off());
    while hako.told() != Told::Now(broke_off()) {}
    assert_eq!(row().says, "異常終了しました。");
}

/// Claude Code notes it down as if it was cut off while it ran.
#[test]
fn what_was_never_answered_was_not_done() {
    let ran = |id: &str| {
        format!(
            r#"{{"type":"assistant","uuid":"of {id}","message":{{"content":[{{"type":"tool_use","id":"{id}","name":"Bash","input":{{"command":"ls"}}}}]}}}}"#
        )
    };
    let hako = ready(&["a"]);
    let log = [ran("1"), ran("2"), ran("3")].join("\n");
    hako.log("a", &(answer("a", "a") + "\n"));
    hako.open();
    hako.start();
    let hear = hako.hears.recv().unwrap();
    for id in ["1", "2", "3"] {
        hako.line(&hear, &ran(id));
    }
    for id in ["1", "2"] {
        hako.line(
            &hear,
            &format!(r#"{{"type":"control_request","request_id":"{id}","request":{{"subtype":"can_use_tool","tool_name":"Bash","tool_use_id":"{id}","input":{{"command":"ls"}}}}}}"#),
        );
    }
    let kept = || hako.bots.all().unwrap().unwrap().remove(0).unanswered;
    assert_eq!(kept(), ["1", "2"]);
    hako.talks.answer(&hako.bot.id, "1", &Answer::Yes);
    assert_eq!(kept(), ["2"]);

    let outcomes = |items: &[Item]| -> Vec<Outcome> {
        let ends = items.iter().filter_map(|item| match &item.what {
            Shown::Step { end, .. } => Some(end.as_ref()?.outcome),
            _ => None,
        });
        ends.collect()
    };
    let expected = [Outcome::Stopped, Outcome::Refused, Outcome::Stopped];
    hako.happens(&hear, ENDED);
    let all = |hako: &Outside| {
        let all = hako.talks.lock();
        let conversation = all.talks[&hako.bot.id].conversation.as_ref();
        conversation.unwrap().items(None, 9).to_vec()
    };
    assert_eq!(outcomes(&all(&hako)), expected);

    // Hako can quit at any time.
    hako.log("a", &(log + "\n"));
    hako.talks.lock().list.clear();
    hako.open();
    assert_eq!(outcomes(&all(&hako)), expected);
    assert_eq!(kept(), ["2"]);
}

#[test]
fn stops_with_a_no_to_what_was_asked() {
    let hako = ready(&[]);
    hako.open();
    hako.start();
    let hear = hako.hears.recv().unwrap();
    hako.state(&hear, "running", "a");
    hako.line(
        &hear,
        r#"{"type":"control_request","request_id":"1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"ls"}}}"#,
    );
    assert!(hako.say("一") && hako.say("二"));
    let ids = [hako.sent().0, hako.sent().0];
    hako.talks.stop(&hako.bot.id).unwrap();
    let expected = [
        &ids[1],
        &ids[0],
        r#""behavior":"deny""#,
        r#""subtype":"interrupt""#,
    ];
    for expected in expected {
        let Ask::Send { line } = hako.asked() else {
            panic!();
        };
        assert!(line.contains(expected), "{line}");
    }
    assert_eq!(hako.talks.rows().unwrap()[0].says, "");
}

#[test]
fn hands_what_an_mcp_server_asks_to_the_user_and_the_answer_back() {
    let hako = ready(&[]);
    hako.open();
    hako.start();
    let hear = hako.hears.recv().unwrap();
    hako.state(&hear, "running", "a");
    let asks = |id: &str| {
        hako.line(
            &hear,
            &format!(r#"{{"type":"control_request","request_id":"{id}","request":{{"subtype":"elicitation","mcp_server_name":"deploy","message":"どの環境？","mode":"form","requested_schema":{{"properties":{{"env":{{"type":"string"}}}}}},"property_order":["env"]}}}}"#),
        );
    };
    let tool = r#"{"type":"assistant","uuid":"of 1","timestamp":"2026-12-24T03:07:04.599Z","message":{"content":[{"type":"tool_use","id":"t1","name":"mcp__deploy__start","input":{}}]}}"#.to_string();
    let answered = |expected: &str| {
        let Ask::Send { line } = hako.asked() else {
            panic!();
        };
        assert!(line.contains(expected), "{line}");
    };
    let stopped = || hako.talks.lock().talks[&hako.bot.id].stopped;
    let row = || hako.talks.rows().unwrap().remove(0);

    hako.line(&hear, &tool);
    asks("1");
    assert_eq!((row().at_work, row().says.as_str()), (false, "どの環境？"));
    let shown = |hako: &Outside| -> Vec<String> {
        let all = hako.talks.lock();
        let conversation = all.talks[&hako.bot.id].conversation.as_ref();
        let items = conversation.unwrap().items(None, 20).iter();
        let words = items.map(|item| match &item.what {
            Shown::Server(of) => {
                assert_eq!((&*of.server, &*of.message), ("deploy", "どの環境？"));
                format!("{:?}", of.became)
            }
            Shown::Step { .. } => "step".into(),
            Shown::Answer { text, .. } => text.clone(),
            Shown::Said { .. } => ">".into(),
            other => panic!("{other:?}"),
        });
        words.collect()
    };
    let filled = || match hako.talks.lock().talks[&hako.bot.id].state() {
        State::Asks(question) => question.filled,
        other => panic!("{other:?}"),
    };
    assert_eq!(filled(), None);
    let first = json!({ "env": "sta" });
    hako.talks.fill(&hako.bot.id, "1", &first);
    assert_eq!(filled(), Some(first));
    // Claude goes on with a no of the user, and so does the Bot.
    hako.talks.answer(&hako.bot.id, "1", &Answer::No);
    answered("decline");
    assert!(row().at_work && !stopped());

    // The server can ask the same again, and that is another question.
    asks("2");
    assert_eq!(filled(), None);
    assert!(hako.reply("やめて"));
    assert_eq!(hako.sent().1, "やめて");
    answered("cancel");

    asks("3");
    asks("3b");
    hako.talks.stop(&hako.bot.id).unwrap();
    answered("cancel");
    answered("cancel");
    answered("interrupt");
    assert!(stopped());

    // Hako cannot ask this, and nobody waits for the next one any more.
    hako.line(
        &hear,
        r#"{"type":"control_request","request_id":"4","request":{"subtype":"elicitation","mcp_server_name":"deploy","message":"どの環境？","mode":"new"}}"#,
    );
    answered("cancel");
    asks("5");
    hako.line(
        &hear,
        r#"{"type":"control_cancel_request","request_id":"5"}"#,
    );
    asks("6");
    let filled = r#"{"type":"filled","value":{"env":"staging"}}"#;
    let filled = serde_json::from_str(filled).unwrap();
    hako.talks.answer(&hako.bot.id, "6", &filled);
    answered("accept");
    let last = answer("last", "できました").replace("2026", "2999");
    hako.line(&hear, &last);
    let became = [
        "Declined",
        "Skipped",
        "Skipped",
        "Skipped",
        "Unknown",
        "TakenBack",
        r#"Answered([Given { label: "env", value: "staging" }])"#,
    ];
    // Claude did not get to what the user said.
    let end = [">", "できました"];
    assert_eq!(shown(&hako)[1..], [&became[..], &end].concat());

    // Claude Code keeps none of them.
    let kept = [&tool, &last].map(|line| line.clone() + "\n");
    hako.log("a", &kept.concat());
    hako.talks.lock().list.clear();
    hako.open();
    assert_eq!(
        shown(&hako),
        [&["step"], &became[..], &["できました"]].concat()
    );
}

#[test]
fn goes_on_once_the_user_or_the_server_says_that_a_page_is_done_with() {
    let hako = ready(&[]);
    hako.open();
    hako.start();
    let hear = hako.hears.recv().unwrap();
    hako.state(&hear, "running", "a");
    let asks = |id: &str| {
        hako.line(
            &hear,
            &format!(r#"{{"type":"control_request","request_id":"{id}","request":{{"subtype":"elicitation","mcp_server_name":"a","message":"接続","mode":"url","url":"https://a.b/c?key=1","elicitation_id":"e{id}"}}}}"#),
        );
        while !matches!(hako.told(), Told::Now(State::Asks(question)) if question.id == id) {}
    };
    let done = |id: &str| {
        hako.line(
            &hear,
            &format!(r#"{{"type":"system","subtype":"elicitation_complete","mcp_server_name":"a","elicitation_id":"e{id}"}}"#),
        );
    };
    let accepted = |id: &str| {
        let Ask::Send { line } = hako.asked() else {
            panic!();
        };
        assert!(line.contains(id) && line.contains(r#""accept""#), "{line}");
    };
    let bot = &hako.bot.id;

    asks("1");
    assert_eq!(hako.talks.page(bot, "1").unwrap(), "https://a.b/c?key=1");
    // The user did not see that page yet.
    done("1");
    hako.asks_nothing();
    hako.talks.opened(bot, "1");
    assert!(matches!(hako.told(), Told::Now(State::Asks(asks)) if asks.page().unwrap().1));
    done("2");
    hako.line(
        &hear,
        r#"{"type":"system","subtype":"elicitation_complete","mcp_server_name":"b","elicitation_id":"e1"}"#,
    );
    hako.asks_nothing();
    done("1");
    accepted(r#""1""#);
    assert_eq!(hako.talks.page(bot, "1"), None);

    asks("3");
    hako.talks.opened(bot, "3");
    hako.talks.answer(bot, "3", &Answer::Yes);
    accepted(r#""3""#);
    // Without the key.
    let kept = hako.bots.asked(bot).unwrap();
    let expected = Became::Opened("a.b".into());
    assert!(kept.iter().all(|asked| asked.what.became == expected));
    assert_eq!(kept.len(), 2);

    // Hako quits before there is an answer. What was to be allowed was not done, and
    // the next Hako is to say so.
    asks("4");
    let run = asks_to_run("5", "ls").replace("tool_name", r#"tool_use_id":"t5","tool_name"#);
    hako.line(&hear, &run);
    let before = || hako.bots.all().unwrap().unwrap().remove(0).unanswered;
    while before().is_empty() {
        thread::yield_now();
    }
    hako.talks.end();
    assert_eq!(before().len(), 1);
    let last = || {
        let kept = hako.bots.asked(bot).unwrap().pop().unwrap();
        (kept.id, kept.what.became)
    };
    assert_eq!(last(), ("asked/4".into(), Became::TakenBack));
}

#[test]
fn keeps_what_a_server_asked_as_claude_code_ended() {
    let hako = ready(&[]);
    hako.open();
    hako.start();
    let hear = hako.hears.recv().unwrap();
    hako.line(
        &hear,
        r#"{"type":"control_request","request_id":"1","request":{"subtype":"elicitation","mcp_server_name":"a","message":"いい？","mode":"form","requested_schema":{"properties":{}}}}"#,
    );
    assert_eq!(hako.bots.asked(&hako.bot.id).unwrap(), []);
    hako.happens(&hear, ENDED);
    let kept = || hako.bots.asked(&hako.bot.id).unwrap();
    while kept().is_empty() {
        thread::yield_now();
    }
    let became: Vec<_> = kept().into_iter().map(|asked| asked.what.became).collect();
    assert_eq!(became, [Became::TakenBack]);
}
