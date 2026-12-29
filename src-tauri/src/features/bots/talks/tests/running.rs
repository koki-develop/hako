//! When a Claude Code starts, starts again and ends, and what is said meanwhile.

use super::*;

#[test]
fn loses_no_conversation_when_it_cannot_look_for_it() {
    let hako = ready(&["a"]);
    hako.log("a", &(answer("a", "a") + "\n"));
    hako.open();
    hako.start();
    let hear = hako.hears.recv().unwrap();
    hear(Said::Over(hako_runner::Over::UnknownMessage));

    let away = hako.folder.join("away");
    fs::rename(&hako.logs, &away).unwrap();
    fs::write(&hako.logs, "").unwrap();
    // It did nothing, so there is nothing to say.
    while hako.told() != Told::Now(State::Idle) {}
    hako.say("やあ");
    while !matches!(hako.told(), Told::Now(State::Failed(_))) {}
    fs::remove_file(&hako.logs).unwrap();
    fs::rename(&away, &hako.logs).unwrap();
    hako.say("やあ");
    assert_eq!(hako.start().session, Session::Resume("a".into()));
}

#[test]
fn goes_on_with_what_claude_code_keeps_also_from_before_a_clear() {
    let hako = ready(&["a", "gone", "b", "c", "never"]);
    for session in ["a", "b", "c"] {
        hako.log(session, &(answer(session, session) + "\n"));
    }
    hako.open();
    let Told::Opened { items, .. } = hako.told() else {
        panic!();
    };
    assert_eq!(texts(&items), ["b", "c"]);

    let start = hako.start();
    assert_eq!(start.session, Session::Resume("c".into()));
    assert_eq!(start.keep.unwrap().earlier, ["a", "gone", "b"]);

    // The user clears it, after another name was given to the Bot.
    hako.bots
        .change(&hako.bot.id, |bot| bot.name = "新".into())
        .unwrap();
    let hear = hako.hears.recv().unwrap();
    hako.state(&hear, "running", "c");
    hako.log("d", "");
    hako.state(&hear, "idle", "d");
    assert_eq!(hako.sessions(), ["a", "gone", "b", "c", "d"]);
    assert_eq!(hako.bots.all().unwrap().unwrap()[0].name, "新");
}

#[test]
fn tells_a_bot_who_it_is_and_has_its_workers_go_on() {
    let hako = ready(&[]);
    let named = |name: &str| {
        let change = |bot: &mut Bot| bot.name = name.into();
        hako.bots.change(&hako.bot.id, change).unwrap();
    };
    let has = |arguments: &[String], part: &str| {
        let at = arguments
            .iter()
            .position(|argument| argument == "--append-system-prompt");
        assert!(arguments[at.unwrap() + 1].contains(part), "{arguments:?}");
        for each in ["auto", "--include-partial-messages"] {
            assert!(arguments.contains(&each.into()), "{arguments:?}");
        }
    };
    hako.open();
    let start = hako.start();
    has(&start.arguments, "You are \"Hako\", a Bot in Hako");
    let workers = start.workers.unwrap();
    has(&workers.arguments, "You work for \"Hako\", another");
    assert_eq!(workers.logs, hako.logs);
    assert_eq!(workers.worktrees, hako.folder.join("worktrees"));
    assert_eq!(workers.known, []);

    let hear = hako.hears.recv().unwrap();
    let mut worker = Worker {
        number: 1,
        title: "題名".into(),
        prompt: "x".into(),
        folder: "/a".into(),
        works_in: "/b".into(),
        sessions: vec!["s".into()],
        worked: 0,
        begun: true,
        working: true,
        cut_off: false,
        unread: false,
        stopped: false,
        chosen: Choice::default(),
        ran_with: Choice::default(),
    };
    hako.happens(&hear, Event::Workers(vec![worker.clone()]));
    hako.happens(&hear, ENDED);
    named("新");
    hako.say("やあ");
    let start = hako.start();
    has(&start.arguments, "You are \"新\", a Bot in Hako");
    let workers = start.workers.unwrap();
    has(&workers.arguments, "You work for \"新\", another");
    assert_eq!(workers.known, std::slice::from_ref(&worker));

    hako.happens(&hear, cut_off());
    hear(Said::Over(hako_runner::Over::UnknownMessage));
    worker.working = false;
    hako.say("やあ");
    let hear = hako.hears.recv().unwrap();
    hako.happens(&hear, Event::Workers(vec![worker]));
    assert!(!hako.bots.all().unwrap().unwrap()[0].workers[0].working);
}

/// Claude Code has a file for it a moment before it has what was said.
#[test]
fn starts_a_new_conversation_when_it_ended_before_anything_was_said_in_one() {
    let hako = ready(&["a"]);
    hako.log("a", "{\"type\":\"api-request-route\"}\n{\"type\":\"us");
    hako.open();
    assert!(matches!(hako.start().session, Session::New(_)));
}

#[test]
fn runs_with_what_the_user_chose_and_says_what_there_is_to_choose() {
    let hako = ready(&[]);
    let (hear, _) = busy(&hako, &["やあ"]);
    let model = |value: &str, id: &str, efforts: &[&str]| json!({"value": value, "resolvedModel": id, "displayName": "x", "supportedEffortLevels": efforts});
    hako.answers(
        &hear,
        INITIALIZED,
        &json!({
            "account": {"email": "a@a.example"},
            "models": [model("opus", "claude-opus", &["low", "max"]), model("haiku", "claude-haiku", &[]), json!({"value": "own", "displayName": "x"})],
        }),
    );
    assert!(matches!(hako.told(), Told::Runs(runs) if runs.models[2].id == "own"));
    let now = |model: &str, effort: Option<&str>| {
        let (model, effort) = (model.into(), effort.map(String::from));
        Some(Now { model, effort })
    };
    let (model, effort) = ("claude-sonnet".into(), None);
    hako.happens(&hear, Event::Runs { model, effort });
    assert!(matches!(hako.told(), Told::Runs(runs) if runs.now == now("claude-sonnet", None)));

    let choice = |model: Option<&str>, effort: Option<&str>| Choice {
        model: model.map(String::from),
        effort: effort.map(String::from),
    };
    // What follows from the choice shows at once, and the rest once it is told. The last
    // model makes no effort.
    for (asked, chosen, runs_with) in [
        (
            choice(Some("opus"), Some("max")),
            choice(Some("opus"), Some("max")),
            now("claude-opus", Some("max")),
        ),
        (
            choice(None, None),
            choice(None, None),
            now("claude-opus", Some("max")),
        ),
        (
            choice(None, Some("low")),
            choice(None, Some("low")),
            now("claude-opus", Some("low")),
        ),
        (
            choice(Some("haiku"), Some("max")),
            choice(Some("haiku"), None),
            now("claude-haiku", None),
        ),
    ] {
        hako.talks.choose(&hako.bot.id, asked);
        let Told::Runs(runs) = hako.told() else {
            panic!();
        };
        assert_eq!((&runs.chosen, runs.now), (&chosen, runs_with));
        assert_eq!(hako.asked(), Ask::Choose(chosen.clone()));
        assert_eq!(hako.bots.all().unwrap().unwrap()[0].runs, chosen);
    }

    // Nothing says what the default is while it does not run.
    hako.happens(&hear, ENDED);
    hako.told();
    for (asked, runs_with) in [
        (
            choice(Some("opus"), Some("low")),
            now("claude-opus", Some("low")),
        ),
        (choice(Some("opus"), None), now("claude-opus", None)),
        (choice(None, None), None),
        (choice(Some("haiku"), None), now("claude-haiku", None)),
    ] {
        hako.talks.choose(&hako.bot.id, asked);
        assert!(matches!(hako.told(), Told::Runs(runs) if runs.now == runs_with));
    }
    assert!(hako.say("次"));
    assert_eq!(hako.start().runs, choice(Some("haiku"), None));
}

#[test]
fn says_how_far_the_download_is_until_claude_code_is_there() {
    let (go_on, wait) = channel();
    let wait = Mutex::new(wait);
    let hako = outside_that(&[], move |got| {
        // Many come for the same megabyte.
        for so_far in [0, 1, 126_000_000, 126_000_001] {
            got(so_far, 332_000_000);
        }
        let _ = wait.lock().unwrap().recv();
        Ok(Got::at("/claude"))
    });
    hako.open();
    hako.told();
    let state = |so_far| Told::Now(State::HeldUp(Holdup::download(so_far, 332_000_000)));
    assert_eq!(hako.told(), Told::Now(State::Preparing));
    assert_eq!(hako.told(), state(0));
    assert_eq!(hako.told(), state(126_000_000));
    let rows = hako.talks.rows().unwrap();
    assert_eq!(rows[0].says, "ダウンロードしています");
    assert!(!rows[0].unread);
    go_on.send(()).unwrap();
    assert_eq!(hako.told(), Told::Now(State::Idle));
}

#[test]
fn says_what_claude_code_waits_for_until_it_got_through() {
    let hako = ready(&[]);
    hako.open();
    let hear = hako.hears.recv().unwrap();
    hako.start();
    hako.say("a");
    hako.state(&hear, "running", "s");
    while hako.told() != Told::Now(State::Working) {}
    let retry = r#"{"type":"system","subtype":"api_retry","attempt":3,"error_status":null}"#;
    hako.line(&hear, retry);
    assert!(matches!(hako.told(), Told::Now(State::HeldUp(_))));
    assert!(hako.talks.rows().unwrap()[0].at_work);
    hako.line(&hear, &answer("a", "b"));
    while hako.told() != Told::Now(State::Working) {}
}

#[test]
fn says_the_same_again_once_the_user_signed_in() {
    let hako = ready(&[]);
    hako.open();
    let hear = hako.hears.recv().unwrap();
    hako.start();
    hako.say("a");
    let (said, _) = hako.sent();
    hako.line(&hear, &began(&said));
    hako.line(&hear, SIGNED_OUT);
    while hako.row().says != "サインインが必要です。" {}
    let go_on = || {
        hako.talks.go_on(&hako.bot.id).unwrap();
        hako.sign_ins.recv_timeout(LIMIT).unwrap()
    };

    // The user closed the page, or said no there.
    let first = go_on();
    let second = go_on();
    assert!(hako.talks.is_any_busy());
    let _ = first.send(true);
    second.send(false).unwrap();
    hako.asks_nothing();

    // The one that runs may not know of it for a while.
    go_on().send(true).unwrap();
    while !hako.row().at_work {}
    hako.say("b");
    hako.make_way(&hear, &hako.bot.id);
    hako.start();
    let (again, text) = hako.sent();
    assert_eq!((text.as_str(), again != said), ("a", true));
    assert_eq!(hako.sent().1, "b");
    let shown = hako.talks.lock().talks[&hako.bot.id]
        .conversation
        .as_ref()
        .unwrap()
        .items(None, PAGE)
        .to_vec();
    let ids: Vec<_> = shown.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(ids, [again.as_str()]);
}

#[test]
fn leaves_a_command_that_still_runs_alone_once_the_user_signed_in() {
    let hako = ready(&[]);
    hako.open();
    let hear = hako.hears.recv().unwrap();
    hako.start();
    hako.say("a");
    let (said, _) = hako.sent();
    hako.line(&hear, &began(&said));
    hako.line(&hear, r#"{"type":"system","subtype":"background_tasks_changed","tasks":[{"task_type":"local_bash"}]}"#);
    hako.line(&hear, SIGNED_OUT);
    while hako.row().says != "サインインが必要です。" {}
    hako.talks.go_on(&hako.bot.id).unwrap();
    let signs_in = hako.sign_ins.recv_timeout(LIMIT).unwrap();
    signs_in.send(true).unwrap();
    assert_eq!(hako.sent().1, "a");
}

/// The Claude Code that runs was told the name when it started.
#[test]
fn is_started_again_with_its_new_name_for_what_the_user_says_next() {
    let hako = ready(&[]);
    hako.open();
    let hear = hako.hears.recv().unwrap();
    let start = hako.start();
    assert!(start.arguments.concat().contains("\"Hako\""));
    let answers = |said: &str| {
        hako.state(&hear, "running", "s");
        hako.line(&hear, &began(said));
        hako.state(&hear, "idle", "s");
    };
    let rename = |name: &str| hako.rename(&hako.bot.id, name);

    // Nothing that it does not know.
    for name in ["Hako", " Hako\n", " "] {
        rename(name);
    }
    hako.say("a");
    let (said, text) = hako.sent();
    assert_eq!(text, "a");
    answers(&said);

    // Not before there is something to say, and once for all of it.
    rename("一");
    rename("二");
    hako.asks_nothing();
    hako.say("b");
    hako.say("c");
    hako.make_way(&hear, &hako.bot.id);
    assert!(hako.start().arguments.concat().contains("\"二\""));
    assert_eq!([hako.sent().1, hako.sent().1], ["b", "c"]);
    hako.asks_nothing();
    let ids: Vec<_> = {
        let all = hako.talks.lock();
        let items = all.talks[&hako.bot.id].conversation.as_ref().unwrap();
        let items = items.items(None, PAGE).iter();
        items.map(|item| item.id.clone()).collect()
    };
    answers(ids.last().unwrap());
    hako.say("d");
    assert_eq!(hako.sent().1, "d");
    hako.asks_nothing();
}

/// The mark is only for the user to see.
#[test]
fn is_started_again_for_all_that_it_reads_then_but_not_for_a_mark() {
    let hako = ready(&[]);
    let (hear, _) = busy(&hako, &["a"]);
    hako.state(&hear, "idle", "s");
    let set_up = |changes| hako.talks.set_up(&hako.bot.id, changes).unwrap();
    set_up(Changes {
        mark: Some(3),
        ..Changes::default()
    });
    hako.say("b");
    let (said, text) = hako.sent();
    assert_eq!(text, "b");
    hako.state(&hear, "running", "s");
    hako.line(&hear, &began(&said));
    hako.state(&hear, "idle", "s");

    set_up(Changes {
        task: Some("短く。".into()),
        ..Changes::default()
    });
    hako.say("c");
    hako.make_way(&hear, &hako.bot.id);
    hako.start();
    let (said, text) = hako.sent();
    assert_eq!(text, "c");
    hako.state(&hear, "running", "s");
    hako.line(&hear, &began(&said));
    hako.state(&hear, "idle", "s");

    // The Bot wrote that itself, or the user did in another app.
    let folder = hako.bots.folder(&hako.bot.id);
    fs::write(folder.join("CLAUDE.md"), "短く。\n英語で。").unwrap();
    hako.say("d");
    hako.make_way(&hear, &hako.bot.id);
    hako.start();
    let (said, text) = hako.sent();
    assert_eq!(text, "d");
    hako.state(&hear, "running", "s");
    hako.line(&hear, &began(&said));
    hako.state(&hear, "idle", "s");

    // It searches its notes each time.
    fs::write(folder.join("knowledge/a.md"), "a").unwrap();
    // Nobody can tell what is in this.
    fs::write(folder.join("CLAUDE.md"), b"\xff").unwrap();
    hako.say("e");
    assert_eq!(hako.sent().1, "e");
    hako.asks_nothing();
}

/// Or it would stop in the middle of its work for what is not for it.
#[test]
fn a_worker_is_not_started_again_for_what_its_bot_goes_by() {
    let hako = ready(&[]);
    let (hear, _) = busy(&hako, &["a"]);
    hako.state(&hear, "idle", "s");
    let is = Worker {
        working: false,
        ..worker(1, "題名")
    };
    hako.happens(&hear, Event::Workers(vec![is]));
    let worker = worker_of(&hako);
    hako.talks.open(&worker).unwrap();
    fs::write(hako.bots.folder(&hako.bot.id).join("CLAUDE.md"), "短く。").unwrap();
    assert!(hako.talks.say(&worker, &["b".into()], false).unwrap());
    let mut asked = hako.asked.iter();
    let asked = asked.find(|asked| matches!(asked.ask, Ask::Send { .. } | Ask::StopOne));
    let asked = asked.unwrap();
    assert_eq!(asked.conversation, worker);
    assert!(matches!(asked.ask, Ask::Send { .. }), "{asked:?}");
    hako.asks_nothing();
}

#[test]
fn is_not_started_again_in_the_middle_of_something() {
    let hako = ready(&[]);
    let (hear, ids) = busy(&hako, &["a", "b"]);
    let rename = |name: &str| hako.rename(&hako.bot.id, name);
    rename("一");
    // While it is at work, also in the moment before it gets to the next one.
    let says = |text: &str| {
        hako.say(text);
        assert_eq!(hako.sent().1, text);
    };
    says("c");
    hako.state(&hear, "idle", "s");
    says("d");
    hako.state(&hear, "running", "s");
    hako.line(&hear, &began(&ids[1]));

    // What it asks is answered by the one that asks.
    hako.line(&hear, r#"{"type":"control_request","request_id":"1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"ls"}}}"#);
    hako.reply("e");
    assert_eq!(hako.sent().1, "e");
    assert!(matches!(hako.asked(), Ask::Send { .. }));

    // A command that it left running would end with it.
    let tasks = |tasks: &str| {
        hako.line(
            &hear,
            &format!(
                r#"{{"type":"system","subtype":"background_tasks_changed","tasks":[{tasks}]}}"#
            ),
        );
    };
    tasks(r#"{"task_type":"local_bash"}"#);
    while hako.talks.lock().talks[&hako.bot.id].waiting.is_any() {
        let next = hako.talks.lock().talks[&hako.bot.id].waiting.queue()[0]
            .id
            .clone();
        hako.line(&hear, &began(&next));
    }
    hako.state(&hear, "idle", "s");
    hako.say("f");
    let (last, text) = hako.sent();
    assert_eq!(text, "f");
    hako.state(&hear, "running", "s");
    hako.line(&hear, &began(&last));
    tasks("");
    hako.state(&hear, "idle", "s");

    // It still does not know.
    hako.say("g");
    hako.make_way(&hear, &hako.bot.id);
    assert!(hako.start().arguments.concat().contains("\"一\""));
    assert_eq!(hako.sent().1, "g");
}

#[test]
fn is_not_started_again_when_it_was_since() {
    let hako = ready(&[]);
    let (hear, _) = busy(&hako, &["a"]);
    hako.state(&hear, "idle", "s");
    hako.rename(&hako.bot.id, "一");
    hako.happens(&hear, ENDED);
    // While none runs, there is none to end.
    hako.rename(&hako.bot.id, "二");
    hako.say("b");
    assert!(hako.start().arguments.concat().contains("\"二\""));
    let (said, text) = hako.sent();
    assert_eq!(text, "b");
    hako.state(&hear, "running", "s");
    hako.line(&hear, &began(&said));
    hako.state(&hear, "idle", "s");
    hako.say("c");
    assert_eq!(hako.sent().1, "c");
    hako.asks_nothing();
}

#[test]
fn is_not_started_again_when_it_had_yet_to_start() {
    let (go_on, wait) = channel();
    let wait = Mutex::new(wait);
    let hako = outside_that(&[], move |_| {
        let _ = wait.lock().unwrap().recv();
        Ok(Got::at("/claude"))
    });
    hako.open();
    while hako.told() != Told::Now(State::Preparing) {}
    hako.rename(&hako.bot.id, "一");
    hako.say("a");
    go_on.send(()).unwrap();
    assert!(hako.start().arguments.concat().contains("\"一\""));
    assert_eq!(hako.sent().1, "a");
    hako.asks_nothing();
}

/// The user signed in too, which has it started again as well.
#[test]
fn is_started_again_once_for_two_reasons() {
    let hako = ready(&[]);
    let (hear, _) = busy(&hako, &["a"]);
    hako.line(&hear, SIGNED_OUT);
    hako.state(&hear, "idle", "s");
    hako.rename(&hako.bot.id, "一");
    hako.say("b");
    hako.make_way(&hear, &hako.bot.id);
    assert!(hako.start().arguments.concat().contains("\"一\""));
    assert_eq!(hako.sent().1, "b");
    hako.asks_nothing();
}

#[test]
fn says_so_when_there_is_no_claude_code_and_tries_again() {
    let hako = outside(&[], Err("offline".into()));
    hako.open();
    let failed = Told::Now(State::Failed(Trouble::no_claude_code()));
    while hako.told() != failed {}
    assert!(!hako.talks.is_any_busy());
    assert!(hako.say("やあ"));
    assert!(matches!(hako.told(), Told::Changed(_)));
    assert_eq!(hako.told(), Told::Now(State::Preparing));
    assert_eq!(hako.told(), failed);
    assert!(!hako.talks.is_any_busy());
}

#[test]
fn ends_all_of_them_without_a_word_of_something_that_went_wrong() {
    let hako = ready(&[]);
    let (hear, ids) = busy(&hako, &["a"]);
    hako.say("b");
    hako.line(&hear, &began(&ids[0]));
    hako.line(&hear, &answer("1", "途中まで"));
    hako.happens(&hear, Event::Workers(vec![worker(1, "一つ目")]));
    while !hako.row().workers.iter().any(|worker| worker.runs) {}
    hako.talks.close();
    assert!(hako.talks.is_any_at_work());
    hako.notices();

    let ending = end_all(&hako);
    while hako.asked.try_recv().is_ok() {}
    // As Hako Bots tells of what it stops.
    hako.happens(
        &hear,
        Event::Ended(Ended {
            asked: true,
            cut_off: true,
            background: false,
            status: "signal: 15 (SIGTERM)".into(),
            error: String::new(),
        }),
    );
    let stopped = Worker {
        working: false,
        cut_off: true,
        unread: true,
        ..worker(1, "一つ目")
    };
    hako.happens(&hear, Event::Workers(vec![stopped]));
    assert!(!ending.is_finished());
    hear(closed());
    ending.join().unwrap();

    // The Bot is not started again to hear of its worker.
    hako.asks_nothing();
    assert!(!hako.talks.is_any_at_work() && !hako.talks.is_any_busy());
    assert_eq!(hako.notices(), [""; 0]);
    let row = hako.talks.rows().unwrap().remove(0);
    assert_eq!((row.says.as_str(), row.at_work), ("途中まで", false));
    assert!(!row.unread && !row.workers[0].runs);
    let returned = &hako.talks.returned()[&hako.bot.id];
    assert_eq!(returned.len(), 1);
    assert_eq!(returned[0].parts, ["b".into()]);

    // The user turns them on again, and goes on with the same conversation.
    assert_eq!(hako.sessions(), ["s"]);
    hako.log("s", r#"{"type":"user","uuid":"u"}"#);
    hako.open();
    assert_eq!(hako.start().session, Session::Resume("s".into()));
    hako.say("c");
    assert_eq!(hako.sent().1, "c");
}

#[test]
fn asks_nothing_any_more_once_all_of_them_ended() {
    let hako = ready(&[]);
    let (hear, _) = busy(&hako, &["a"]);
    hako.talks.close();
    hako.line(&hear, &asks_to_run("q", "ls"));
    while hako.row().at_work {}
    assert!(hako.talks.is_any_at_work());
    assert_eq!(hako.notices().len(), 1);
    let ending = end_all(&hako);
    hear(closed());
    ending.join().unwrap();
    assert_eq!(hako.notices(), [""; 0]);
    assert!(!hako.talks.is_any_at_work());
}

#[test]
fn starts_none_that_was_on_its_way_as_all_of_them_ended() {
    let (go_on, wait) = channel();
    let (came, comes) = channel();
    let wait = Mutex::new((came, wait));
    let hako = outside_that(&[], move |_| {
        let wait = wait.lock().unwrap();
        wait.0.send(()).unwrap();
        wait.1.recv().unwrap();
        Ok(Got::at("/claude"))
    });
    hako.open();
    // Hako gets Claude Code, but not for something the user said.
    assert!(hako.talks.is_any_busy() && !hako.talks.is_any_at_work());
    hako.say("a");
    assert!(hako.talks.is_any_at_work());
    hako.talks.end_all();
    assert!(!hako.talks.is_any_busy());
    assert_eq!(hako.talks.returned()[&hako.bot.id][0].parts, ["a".into()]);

    // They are on again before the first one is there. That one goes on first, so it has to
    // wait already: its thread can start later than the next one's.
    comes.recv().unwrap();
    hako.open();
    go_on.send(()).unwrap();
    hako.asks_nothing();
    go_on.send(()).unwrap();
    hako.start();
    hako.asks_nothing();
}

#[test]
fn says_nothing_went_wrong_where_there_is_no_claude_code_as_they_are_off() {
    let hako = outside_that(&[], |_| Err(No::Off));
    hako.open();
    hako.say("a");
    while hako.talks.is_any_busy() {
        thread::yield_now();
    }
    assert_eq!(hako.talks.returned()[&hako.bot.id][0].parts, ["a".into()]);
    let all = hako.talks.lock();
    assert_eq!(all.talks[&hako.bot.id].state(), State::Idle);
}

#[test]
fn gives_signing_in_up_as_all_of_them_ended() {
    let hako = ready(&[]);
    hako.open();
    let hear = hako.hears.recv().unwrap();
    hako.start();
    hako.line(&hear, SIGNED_OUT);
    while hako.row().says != "サインインが必要です。" {}
    hako.talks.go_on(&hako.bot.id).unwrap();
    let signs_in = hako.sign_ins.recv_timeout(LIMIT).unwrap();
    assert!(hako.talks.is_any_busy() && !hako.talks.is_any_at_work());
    let ending = end_all(&hako);
    hear(closed());
    ending.join().unwrap();
    assert!(!hako.talks.is_any_busy());
    // The user can still be on the page as that is closed.
    let _ = signs_in.send(true);
    hako.asks_nothing();
}

#[test]
fn opens_no_page_to_sign_in_once_that_was_given_up() {
    let (go_on, wait) = channel();
    let wait = Mutex::new(wait);
    let hako = outside_that(&[], move |_| {
        wait.lock().unwrap().recv().unwrap();
        Ok(Got::at("/claude"))
    });
    go_on.send(()).unwrap();
    hako.open();
    let hear = hako.hears.recv().unwrap();
    hako.start();
    hako.line(&hear, SIGNED_OUT);
    while hako.row().says != "サインインが必要です。" {}
    hako.talks.go_on(&hako.bot.id).unwrap();
    let ending = end_all(&hako);
    hear(closed());
    ending.join().unwrap();
    go_on.send(()).unwrap();
    let opened = hako.sign_ins.recv_timeout(Duration::from_millis(200));
    assert!(opened.is_err());
}

#[test]
fn says_so_when_hako_bots_ended_with_a_worker_at_work() {
    let hako = ready(&[]);
    hako.open();
    let hear = hako.hears.recv().unwrap();
    hako.start();
    hako.happens(&hear, Event::Workers(vec![worker(1, "一つ目")]));
    hako.happens(&hear, ENDED);
    assert!(hako.talks.is_any_at_work());
    hear(Said::Over(hako_runner::Over::UnknownMessage));
    assert!(!hako.talks.is_any_at_work());
    while !matches!(hako.told(), Told::Now(State::Failed(why)) if why.is_in_the_middle()) {}
    hako.talks.go_on(&hako.bot.id).unwrap();
    hako.start();
    assert_eq!(hako.sent().1, "続けて");
}
