use super::*;

const IDLE: &str = "idle";
const RUNNING: &str = "running";

/// The first worker of the Bot, which began with the conversation `s1`.
fn first() -> Worker {
    Worker {
        number: 1,
        title: "ログイン".into(),
        prompt: "ログインを直してください".into(),
        folder: "/a".into(),
        works_in: "/a".into(),
        sessions: vec!["s1".into()],
        worked: 0,
        begun: true,
        working: false,
        cut_off: false,
        unread: false,
        stopped: false,
        chosen: Choice::default(),
        ran_with: Choice::default(),
    }
}

/// With a Bot that has these workers in its file, and is open.
fn with(workers: &[Worker]) -> Outside {
    let hako = ready(&[]);
    let change = |bot: &mut Bot| bot.workers = workers.to_vec();
    hako.bots.change(&hako.bot.id, change).unwrap();
    hako
}

/// The Bot runs, with one worker.
fn running() -> (Outside, Hear) {
    let hako = with(&[first()]);
    hako.open();
    hako.start();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    while hako.told() != Told::Now(State::Idle) {}
    hako.settle(&hear);
    (hako, hear)
}

impl Outside {
    fn worker(&self) -> String {
        super::worker(self)
    }

    /// What was told and asked before does not matter.
    fn settle(&self, _: &Hear) {
        // The Bot is given what waits in the same turn that says it runs.
        drop(self.talks.lock());
        while self.told.try_recv().is_ok() {}
        while self.asked.try_recv().is_ok() {}
    }

    fn says(&self, hear: &Hear, number: u64, line: &str) {
        self.of_worker(hear, number, Event::Output { line: line.into() });
    }

    fn of_worker(&self, hear: &Hear, number: u64, event: Event) {
        hear(Said::Message(Message {
            conversation: self.worker(),
            what: What::Happened(Numbered { number, event }),
        }));
    }

    fn is(&self, hear: &Hear, number: u64, state: &str) {
        self.says(hear, number, &is(state));
    }

    /// What was asked of the worker since.
    fn asked_of_worker(&self) -> Vec<Ask> {
        let asked = self.asked.try_iter();
        let of_worker = asked.filter(|request| request.conversation == self.worker());
        of_worker.map(|request| request.ask).collect()
    }

    fn open_worker(&self) {
        self.talks.open(&self.worker()).unwrap();
    }

    fn catches_up(&self, hear: &Hear, kept: Vec<Numbered>) {
        hear(Said::Message(Message {
            conversation: self.worker(),
            what: What::CaughtUp {
                running: true,
                newest: 9,
                forgotten: 0,
                kept,
                unanswered: vec![],
            },
        }));
    }

    /// All that is shown now, and how it is.
    fn opened(&self) -> (Vec<String>, State) {
        loop {
            if let Told::Opened { items, state, .. } = self.told() {
                return (words(&items), state);
            }
        }
    }

    /// What is added to the conversation next.
    fn added(&self) -> Vec<String> {
        loop {
            if let Told::Changed(changes) = self.told() {
                let added = changes.into_iter().filter_map(|change| match change {
                    Change::Add { item, .. } => Some(item),
                    _ => None,
                });
                return words(&added.collect::<Vec<_>>());
            }
        }
    }

    fn the_row(&self) -> Row {
        self.talks.rows().unwrap().remove(0)
    }

    fn of_file(&self) -> Bot {
        self.bots.all().unwrap().unwrap().remove(0)
    }
}

fn is(state: &str) -> String {
    format!(
        r#"{{"type":"system","subtype":"session_state_changed","state":"{state}","session_id":"s1"}}"#
    )
}

fn output(number: u64, line: String) -> Numbered {
    let event = Event::Output { line };
    Numbered { number, event }
}

/// What the Bot says to its worker is after two marks, and what the user says after one.
fn words(items: &[Item]) -> Vec<String> {
    let word = |item: &Item| match &item.what {
        Shown::Said { parts } => format!("> {}", texts_of(parts)),
        Shown::Told { text } => format!(">> {text}"),
        Shown::Answer { text, .. } => text.clone(),
        other => format!("{other:?}"),
    };
    items.iter().map(word).collect()
}

fn texts_of(parts: &[Part]) -> &str {
    let (Part::Text(text) | Part::Command(text)) = &parts[0];
    text
}

fn told_in_file(id: &str, text: &str) -> String {
    let before = r"[MESSAGE FROM NON-USER SOURCE - NOT USER INPUT]\n";
    format!(
        r#"{{"type":"user","uuid":"{id}","isMeta":true,"origin":{{"kind":"unclassified"}},"message":{{"role":"user","content":"{before}{text}"}}}}"#
    )
}

#[test]
fn shows_what_claude_code_keeps_of_a_worker_and_what_hako_bots_does_only_once() {
    let (hako, hear) = running();
    let file = [
        told_in_file("t1", "直して"),
        answer("a1", "見ています"),
        answer("a2", "直しました"),
    ];
    hako.log("s1", &(file[..2].join("\n") + "\n"));
    hako.is(&hear, 1, RUNNING);
    hako.settle(&hear);

    hako.open_worker();
    assert_eq!(hako.asked_of_worker(), [Ask::CatchUp { after: 0 }]);
    // It ends its answer before Hako Bots has told what it kept, and that is not to be
    // lost.
    hako.says(&hear, 4, &file[2]);
    hako.is(&hear, 5, IDLE);
    assert_eq!(hako.asked_of_worker(), []);
    assert!(
        hako.told
            .try_iter()
            .all(|told| matches!(told, Told::Row(_)))
    );
    let kept = [
        is(RUNNING),
        began("t1"),
        file[1].clone(),
        file[2].clone(),
        is(IDLE),
    ];
    let kept = (1..).zip(kept).map(|(number, line)| output(number, line));
    hako.catches_up(&hear, kept.collect());
    let shown = [">> 直して", "見ています", "直しました"];
    assert_eq!(
        hako.opened(),
        (shown.map(String::from).to_vec(), State::Idle)
    );

    // What comes from now on.
    hako.is(&hear, 6, RUNNING);
    hako.says(&hear, 7, &answer("a3", "続けます"));
    assert_eq!(hako.added(), ["続けます"]);
    assert_eq!(hako.asked_of_worker(), []);
    hako.is(&hear, 8, IDLE);
    assert_eq!(hako.asked_of_worker(), [Ask::Forget { through: 8 }]);
    // An answer that comes late.
    hako.catches_up(&hear, vec![output(9, answer("a9", "二重"))]);
    let more = hako.talks.earlier(&hako.worker(), "a3");
    assert_eq!(words(&more), shown);
    assert!(
        !hako
            .told
            .try_iter()
            .any(|told| matches!(told, Told::Opened { .. }))
    );
}

#[test]
fn has_no_conversation_of_a_worker_that_is_not_open() {
    let (hako, hear) = running();
    hako.log("s1", &(answer("a1", "前") + "\n"));
    hako.open_worker();
    hako.catches_up(&hear, vec![]);
    assert_eq!(hako.opened().0, ["前"]);
    hako.open();
    assert!(hako.talks.earlier(&hako.worker(), "a1").is_empty());
    let all = hako.talks.lock();
    assert!(all.talks[&hako.worker()].conversation.is_none());
    drop(all);
    hako.settle(&hear);

    // It goes on without a word, and is read again when it is opened.
    hako.is(&hear, 1, RUNNING);
    hako.says(&hear, 2, &answer("a2", "あと"));
    hako.is(&hear, 3, IDLE);
    assert_eq!(hako.asked_of_worker(), [Ask::Forget { through: 3 }]);
    assert!(
        hako.told
            .try_iter()
            .all(|told| matches!(told, Told::Row(_)))
    );
    hako.log(
        "s1",
        &(answer("a1", "前") + "\n" + &answer("a2", "あと") + "\n"),
    );
    hako.open_worker();
    hako.catches_up(&hear, vec![]);
    assert_eq!(hako.opened().0, ["前", "あと"]);
}

#[test]
fn shows_what_a_bot_says_to_its_worker_when_that_gets_to_it() {
    let (hako, hear) = running();
    let tells = |number: u64, id: &str| {
        let (id, text) = (id.into(), id.into());
        hako.of_worker(&hear, number, Event::Said { id, text });
    };
    hako.open_worker();
    hako.catches_up(&hear, vec![]);
    // Nothing is left of it, or was there yet.
    assert_eq!(hako.opened().0, [">> ログインを直してください"]);

    // At once when it is at rest, and Claude Code says nothing of it.
    tells(1, "一つ目");
    assert_eq!(hako.added(), [">> 一つ目"]);
    hako.is(&hear, 2, RUNNING);
    hako.says(&hear, 3, &began("一つ目"));
    hako.says(&hear, 4, &answer("a1", "はい"));
    assert_eq!(hako.added(), ["はい"]);
    // Else once it is read.
    tells(5, "二つ目");
    tells(6, "三つ目");
    hako.says(&hear, 7, &began("二つ目"));
    assert_eq!(hako.added(), [">> 二つ目"]);

    // Opened again, before anything of it is kept.
    hako.open();
    hako.settle(&hear);
    hako.open_worker();
    let kept = [began("一つ目"), answer("a1", "はい"), began("二つ目")];
    let kept = (3..).zip(kept).map(|(number, line)| output(number, line));
    hako.catches_up(&hear, kept.collect());
    assert_eq!(hako.opened().0, [">> 一つ目", "はい", ">> 二つ目"]);
    // The last one was not read when it was done.
    hako.is(&hear, 8, IDLE);
    hako.is(&hear, 9, RUNNING);
    hako.says(&hear, 10, &began("三つ目"));
    assert_eq!(hako.added(), [">> 三つ目"]);
}

#[test]
fn opens_a_worker_of_a_bot_that_does_not_run_and_gives_it_what_was_said() {
    let hako = with(&[Worker {
        // It ran when Hako quit.
        working: true,
        ran_with: Choice {
            model: Some("claude-opus-5-5".into()),
            effort: None,
        },
        ..first()
    }]);
    hako.log("s1", &(answer("a1", "前") + "\n"));
    let row = hako.the_row();
    assert_eq!((row.workers.len(), row.workers[0].runs), (1, false));
    hako.open_worker();
    let Told::Opened { items, runs, .. } = hako.told() else {
        panic!();
    };
    assert_eq!(words(&items), ["前"]);
    assert_eq!(runs.now.unwrap().model, "claude-opus-5-5");
    assert_eq!(hako.the_row().workers, row.workers);
    assert_eq!(hako.told(), Told::Now(State::Preparing));
    // The Bot is what runs.
    hako.start();
    assert_eq!(hako.told(), Told::Now(State::Idle));

    let is_said = hako.talks.say(&hako.worker(), "続けて", false).unwrap();
    assert!(is_said && hako.the_row().workers[0].at_work);
    assert_eq!(hako.added(), ["> 続けて"]);
    assert_eq!(hako.told(), Told::Now(State::Working));
    let asked = hako.asked_of_worker();
    assert!(matches!(&asked[..], [Ask::Send { line }] if line.contains("続けて")));
    // Neither is it started twice, nor its Bot.
    assert!(hako.asked.try_recv().is_err());
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();

    // Another one waits its turn, and all of it comes back.
    hako.talks.say(&hako.worker(), "あと", false).unwrap();
    assert!(matches!(hako.told(), Told::Queue(queue) if queue.len() == 1));
    let why = NotStarted::Other("no folder".into());
    hako.of_worker(&hear, 1, Event::NotStarted(why.clone()));
    assert!(matches!(hako.told(), Told::Changed(_)));
    assert_eq!(hako.told(), Told::Queue(vec![]));
    let failed = State::Failed(Failure::NotStarted("no folder".into()));
    assert_eq!(hako.told(), Told::Now(failed));
    assert!(matches!(hako.told(), Told::Returned(back) if back.text == "続けて\nあと"));
    assert!(!hako.the_row().workers[0].runs && !hako.talks.is_any_at_work());
    hako.settle(&hear);

    // The user tries again.
    hako.talks.say(&hako.worker(), "続けて", false).unwrap();
    assert_eq!(hako.asked_of_worker().len(), 1);
    assert_eq!(hako.added(), ["> 続けて"]);
    assert_eq!(hako.told(), Told::Now(State::Working));
}

#[test]
fn a_worker_goes_on_while_its_bot_does_not_run() {
    let (hako, hear) = running();
    hako.happens(&hear, ENDED);
    hako.settle(&hear);
    hako.talks.say(&hako.worker(), "続けて", false).unwrap();
    assert_eq!(hako.asked_of_worker().len(), 1);
    hako.is(&hear, 1, RUNNING);
    hako.talks.stop(&hako.worker()).unwrap();
    let asked = hako.asked_of_worker();
    assert!(matches!(&asked[..], [Ask::Send { line }] if line.contains("interrupt")));

    // Until Hako Bots is gone. Then its Bot is what is started.
    hear(Said::Over(hako_runner::Over::UnknownMessage));
    assert!(!hako.talks.is_any_at_work());
    // It was stopped before it got to it.
    let returned = hako.talks.returned().remove(&hako.worker()).unwrap();
    assert_eq!(returned[0].text, "続けて");
    hako.talks.say(&hako.worker(), "もう一度", false).unwrap();
    hako.start();
    let asked = hako.asked.recv_timeout(LIMIT).unwrap();
    assert_eq!(asked.conversation, hako.worker());
    assert!(matches!(asked.ask, Ask::Send { line } if line.contains("もう一度")));
}

#[test]
fn says_in_the_list_which_workers_there_are_and_which_run() {
    let (hako, hear) = running();
    let named = |number: u64, title: &str| Worker {
        number,
        title: title.into(),
        ..first()
    };
    let tell = |workers: &[Worker]| hako.happens(&hear, Event::Workers(workers.to_vec()));
    let rows = || {
        let rows = hako.the_row().workers.into_iter();
        rows.map(|row| (row.title, row.runs, row.at_work))
            .collect::<Vec<_>>()
    };
    let row = |title: &str, runs, at_work| (title.to_string(), runs, at_work);
    let mut workers = vec![named(1, "一"), named(2, "二"), named(10, "十")];
    // It was not started, and cannot be talked to.
    workers.push(Worker {
        begun: false,
        ..named(3, "三")
    });
    // A command that it left running.
    workers[1].working = true;
    tell(&workers);
    let rest = [row("二", true, false), row("十", false, false)];
    assert_eq!(rows(), [&[row("一", false, false)], &rest[..]].concat());
    assert!(hako.talks.is_any_at_work());

    workers[0].working = true;
    tell(&workers);
    hako.is(&hear, 1, RUNNING);
    assert_eq!(rows()[0], row("一", true, true));
    hako.says(&hear, 2, &asks_to_run("q", "ls"));
    assert_eq!(rows()[0], row("一", false, false));
    hako.talks.answer(&hako.worker(), "q", &Answer::Yes);
    assert_eq!(rows()[0], row("一", true, true));

    // One that is about to begin.
    workers[3].working = true;
    tell(&workers);
    assert_eq!(rows()[2], row("三", true, false));
    workers[3].working = false;

    // The Bot is done with it.
    workers[0].stopped = true;
    tell(&workers);
    assert_eq!(rows(), rest);

    assert!(!hako.the_row().expanded);
    hako.talks.expand(&hako.bot.id, true);
    assert!(hako.the_row().expanded && hako.of_file().expanded);
}

#[test]
fn a_worker_that_was_stopped_can_only_be_read() {
    let (hako, hear) = running();
    hako.open_worker();
    hako.catches_up(&hear, vec![]);
    hako.is(&hear, 1, RUNNING);
    hako.talks.say(&hako.worker(), "読まれない", false).unwrap();
    hako.says(&hear, 2, &asks_to_run("q", "ls"));
    hako.settle(&hear);

    let stopped = Worker {
        stopped: true,
        ..first()
    };
    hako.happens(&hear, Event::Workers(vec![stopped]));
    // Its Bot hears of it, so it does not come back.
    assert_eq!(hako.added(), ["> 読まれない"]);
    assert_eq!(hako.told(), Told::Queue(vec![]));
    assert_eq!(hako.told(), Told::Now(State::Stopped));
    let asked = true;
    let ended = Event::Ended(Ended {
        asked,
        cut_off: true,
        background: false,
        status: String::new(),
        error: String::new(),
    });
    hako.of_worker(&hear, 3, ended);
    assert!(!hako.talks.is_any_at_work());
    assert!(!hako.talks.say(&hako.worker(), "まだ", false).unwrap());
    assert!(
        !hako
            .told
            .try_iter()
            .any(|told| matches!(told, Told::Now(_) | Told::Returned(_)))
    );

    hako.open();
    hako.open_worker();
    hako.catches_up(&hear, vec![]);
    let (shown, state) = loop {
        let opened = hako.opened();
        if opened.1 == State::Stopped {
            break opened;
        }
    };
    assert_eq!((shown.len(), state), (1, State::Stopped));
    assert_eq!(shown, ["> 読まれない"]);
}

#[test]
fn what_a_worker_asks_is_new_until_the_user_saw_it_in_either_conversation() {
    type Step = fn(&Outside, &Hear);
    let asks: Step = |hako, hear| hako.says(hear, 1, &asks_to_run("q", "ls"));
    let bot_asks: Step = |hako, hear| hako.line(hear, &asks_to_run("b", "ls"));
    let to_worker: Step = |hako, _| hako.open_worker();
    let to_bot: Step = |hako, _| hako.open();
    let in_front: Step = |hako, _| hako.talks.in_front(true);
    let behind: Step = |hako, _| hako.talks.in_front(false);
    let closed: Step = |hako, _| hako.talks.close();
    let answered: Step = |hako, _| hako.talks.answer(&hako.worker(), "q", &Answer::Yes);
    let cases: &[(&str, bool, &[Step])] = &[
        ("seen in the Bot", false, &[in_front, asks]),
        ("seen in the worker", false, &[in_front, to_worker, asks]),
        ("behind another window", true, &[to_worker, asks]),
        (
            "seen later in the worker",
            false,
            &[asks, to_worker, in_front],
        ),
        (
            "from the Bot to the worker",
            false,
            &[in_front, asks, to_worker],
        ),
        (
            "from the worker to the Bot",
            false,
            &[in_front, to_worker, asks, to_bot],
        ),
        (
            "closed without an answer",
            true,
            &[in_front, to_worker, asks, closed],
        ),
        (
            "answered without having seen it there",
            false,
            &[asks, answered],
        ),
        (
            "answered after the window was closed",
            false,
            &[in_front, asks, closed, answered],
        ),
        (
            "the Bot asks meanwhile",
            true,
            &[in_front, to_worker, bot_asks],
        ),
        (
            "the Bot asked before",
            true,
            &[in_front, bot_asks, to_worker],
        ),
        ("seen, and then behind", false, &[in_front, asks, behind]),
    ];
    for (what, expected, steps) in cases {
        let (hako, hear) = running();
        for step in *steps {
            step(&hako, &hear);
        }
        assert_eq!(hako.the_row().unread, *expected, "{what}");
        assert_eq!(hako.of_file().unread, *expected, "{what}");
    }
}

#[test]
fn notes_down_what_nobody_answered_for_the_bot_and_its_workers() {
    let (hako, hear) = running();
    let asks = |id: &str| {
        format!(
            r#"{{"type":"control_request","request_id":"{id}","request":{{"subtype":"can_use_tool","tool_name":"Bash","tool_use_id":"{id}","input":{{"command":"ls"}}}}}}"#
        )
    };
    hako.says(&hear, 1, &asks("w"));
    hako.line(&hear, &asks("b"));
    let unanswered = || {
        let mut ids = hako.of_file().unanswered;
        ids.sort();
        ids
    };
    assert_eq!(unanswered(), ["b", "w"]);
    hako.talks.answer(&hako.worker(), "w", &Answer::Yes);
    assert_eq!(unanswered(), ["b"]);
    hako.says(&hear, 2, &asks("w2"));
    hako.happens(&hear, ENDED);
    hear(Said::Over(hako_runner::Over::UnknownMessage));
    assert_eq!(unanswered(), ["b", "w2"]);
}

#[test]
fn a_worker_runs_with_what_the_user_chose_for_it() {
    let (hako, hear) = running();
    hako.line(
        &hear,
        &json!({"type": "control_response", "response": {"subtype": "success", "request_id": INITIALIZED, "response": {"commands": [], "models": [{"value": "opus", "resolvedModel": "claude-opus-5-5", "displayName": "Opus", "description": "", "supportsEffort": true, "supportedEffortLevels": ["low"]}]}}}).to_string(),
    );
    hako.open_worker();
    hako.catches_up(&hear, vec![]);
    let runs = loop {
        if let Told::Opened { runs, .. } = hako.told() {
            break runs;
        }
    };
    // The worker itself did not say.
    assert_eq!(runs.models.len(), 1);

    let opus = Choice {
        model: Some("opus".into()),
        effort: None,
    };
    hako.talks.choose(&hako.worker(), opus.clone());
    let file = hako.of_file();
    assert_eq!(
        (&file.workers[0].chosen, &file.runs),
        (&opus, &Choice::default())
    );
    assert!(matches!(&hako.asked_of_worker()[..], [.., Ask::Choose(chosen)] if *chosen == opus));
    assert!(matches!(hako.told(), Told::Runs(runs) if runs.now.is_some()));
}

#[test]
fn shows_what_claude_code_keeps_when_hako_bots_is_gone_before_it_tells_the_rest() {
    let (hako, hear) = running();
    hako.log("s1", &(answer("a1", "前") + "\n"));
    hako.open_worker();
    assert_eq!(hako.asked_of_worker(), [Ask::CatchUp { after: 0 }]);
    hear(Said::Over(hako_runner::Over::UnknownMessage));
    assert_eq!(hako.opened().0, ["前"]);
}
