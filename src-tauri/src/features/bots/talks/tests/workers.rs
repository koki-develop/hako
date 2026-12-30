use hako_runner::reports::{self, DONE};

use serde_json::json;

use super::hooks::{blocks, over};
use super::*;

const IDLE: &str = "idle";
const RUNNING: &str = "running";

/// Hako Bots ended.
const OVER: Said = Said::Over(hako_runner::Over::UnknownMessage);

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
        super::worker_of(self)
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

    /// What there is in the conversation.
    fn shown(&self) -> Vec<String> {
        let all = self.talks.lock();
        let conversation = all.talks[&self.worker()].conversation.as_ref();
        words(conversation.unwrap().items(None, PAGE))
    }

    /// All that is shown when it is opened, and how it is.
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
        Shown::Said { parts } => format!("> {}", said::text(parts)),
        Shown::Told { text } => format!(">> {text}"),
        Shown::Answer { text, .. } => text.clone(),
        Shown::Server(of) => format!("{:?}", of.became),
        other => format!("{other:?}"),
    };
    items.iter().map(word).collect()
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

    let is_said = hako
        .talks
        .say(&hako.worker(), &["続けて".into()], false)
        .unwrap();
    assert!(is_said && hako.the_row().workers[0].at_work);
    assert_eq!(hako.added(), ["> 続けて"]);
    assert_eq!(hako.told(), Told::Now(State::Working));
    let asked = hako.asked_of_worker();
    assert!(matches!(&asked[..], [Ask::Send { line }] if line.contains("続けて")));
    // Neither is it started twice, nor its Bot.
    assert!(hako.asked.try_recv().is_err());
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();

    // Another one waits its turn, and all of it comes back.
    hako.talks
        .say(&hako.worker(), &["あと".into()], false)
        .unwrap();
    assert!(matches!(hako.told(), Told::Queue(queue) if queue.len() == 1));
    let why = NotStarted::NoFolder("no folder".into());
    hako.of_worker(&hear, 1, Event::NotStarted(why.clone()));
    assert!(matches!(hako.told(), Told::Changed(_)));
    assert_eq!(hako.told(), Told::Queue(vec![]));
    let failed = State::Failed(Trouble::no_folder());
    assert_eq!(hako.told(), Told::Now(failed));
    assert!(matches!(hako.told(), Told::Returned(back) if back.parts == ["続けて\nあと".into()]));
    assert!(!hako.the_row().workers[0].runs && !hako.talks.is_any_busy());
    hako.settle(&hear);

    // The user tries again.
    hako.talks
        .say(&hako.worker(), &["続けて".into()], false)
        .unwrap();
    assert_eq!(hako.asked_of_worker().len(), 1);
    assert_eq!(hako.added(), ["> 続けて"]);
    assert_eq!(hako.told(), Told::Now(State::Working));
}

#[test]
fn a_worker_goes_on_while_its_bot_does_not_run() {
    let (hako, hear) = running();
    hako.happens(&hear, ENDED);
    hako.settle(&hear);
    hako.talks
        .say(&hako.worker(), &["続けて".into()], false)
        .unwrap();
    let asked = hako.asked.recv_timeout(LIMIT).unwrap();
    assert_eq!(asked.conversation, hako.worker());
    // The Bot is to hear of it.
    hako.start();
    hako.settle(&hear);
    hako.is(&hear, 1, RUNNING);
    hako.talks.stop(&hako.worker()).unwrap();
    let asked = hako.asked_of_worker();
    assert!(matches!(&asked[..], [Ask::Send { line }] if line.contains("interrupt")));

    // Until Hako Bots is gone. Then its Bot is what is started.
    hear(OVER);
    assert!(!hako.talks.is_any_busy());
    // It was stopped before it got to it.
    let returned = hako.talks.returned().remove(&hako.worker()).unwrap();
    assert_eq!(returned[0].parts, ["続けて".into()]);
    hako.talks
        .say(&hako.worker(), &["もう一度".into()], false)
        .unwrap();
    hako.start();
    let asked = hako.asked.recv_timeout(LIMIT).unwrap();
    assert_eq!(asked.conversation, hako.worker());
    assert!(matches!(asked.ask, Ask::Send { line } if line.contains("もう一度")));
}

#[test]
fn a_bot_is_at_work_when_it_a_worker_or_a_command_that_it_left_running_is() {
    let (hako, hear) = running();
    let other = hako.talks.make("レビュー", 4, "").unwrap().unwrap();
    let named = |rows: Vec<Row>| -> Vec<_> {
        let rows = rows.into_iter();
        rows.map(|row| (row.name, row.mark)).collect()
    };
    let at_work = || named(hako.talks.at_work());
    let the_bot = [("Hako".to_string(), 0)];
    assert_eq!(at_work(), []);
    assert!(!hako.talks.is_any_at_work());

    let tell = |working| {
        let worker = Worker { working, ..first() };
        hako.happens(&hear, Event::Workers(vec![worker]));
    };
    tell(true);
    assert_eq!(at_work(), the_bot);
    tell(false);
    assert_eq!(at_work(), []);

    let runs = |tasks: &str| {
        let line = format!(
            r#"{{"type":"system","subtype":"background_tasks_changed","tasks":[{tasks}]}}"#
        );
        hako.line(&hear, &line);
    };
    runs(r#"{"task_type":"local_bash"}"#);
    assert_eq!(at_work(), the_bot);
    runs("");
    assert_eq!(at_work(), []);

    // It is about to answer.
    hako.talks.say(&hako.bot.id, &["a".into()], false).unwrap();
    assert_eq!(at_work(), the_bot);
    // In the order of the list.
    hako.talks.open(&other.id).unwrap();
    hako.talks.say(&other.id, &["b".into()], false).unwrap();
    assert_eq!(at_work(), named(hako.talks.rows().unwrap()));
    assert!(hako.talks.is_any_at_work());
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
    hako.talks
        .say(&hako.worker(), &["読まれない".into()], false)
        .unwrap();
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
    assert!(!hako.talks.is_any_busy());
    assert!(
        !hako
            .talks
            .say(&hako.worker(), &["まだ".into()], false)
            .unwrap()
    );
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
fn what_a_worker_asks_is_kept_until_the_user_saw_it_in_either_conversation() {
    type Step = fn(&Outside, &Hear);
    let asks: Step = |hako, hear| hako.says(hear, 1, &asks_to_run("q", "ls"));
    let bot_asks: Step = |hako, hear| hako.line(hear, &asks_to_run("b", "ls"));
    let works: Step = |hako, hear| {
        let worker = Worker {
            working: true,
            ..first()
        };
        hako.happens(hear, Event::Workers(vec![worker]));
    };
    let over: Step = |_, hear| hear(OVER);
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
        ("Hako Bots ended", true, &[works, asks, over]),
    ];
    for (what, expected, steps) in cases {
        let (hako, hear) = running();
        for step in *steps {
            step(&hako, &hear);
        }
        assert_eq!(hako.of_file().unread, *expected, "{what}");
        // The dot is for something else: what waits has a sign of its own.
        let broke_off = *what == "Hako Bots ended";
        assert_eq!(hako.the_row().unread, broke_off, "{what}");
    }
}

/// The list says that something waits for an answer only where the conversation of the Bot
/// has the question, so that whoever goes there finds it.
#[test]
fn the_conversation_has_what_the_list_says_waits_for_an_answer() {
    type Step = fn(&Outside, &Hear);
    let asks: Step = |hako, hear| hako.says(hear, 1, &asks_to_run("q", "ls"));
    let asks_again: Step = |hako, hear| hako.says(hear, 2, &asks_to_run("r", "ls"));
    let takes_back: Step = |hako, hear| {
        let line = r#"{"type":"control_cancel_request","request_id":"q"}"#;
        hako.says(hear, 3, line);
    };
    let bot_asks: Step = |hako, hear| hako.line(hear, &asks_to_run("b", "ls"));
    let seen: Step = |hako, _| {
        hako.talks.in_front(true);
        hako.open_worker();
        hako.open();
        hako.talks.close();
    };
    let yes: Step = |hako, _| hako.talks.answer(&hako.worker(), "q", &Answer::Yes);
    let no: Step = |hako, _| hako.talks.answer(&hako.worker(), "q", &Answer::No);
    let words: Step = |hako, _| {
        let is_said = hako.talks.say(&hako.worker(), &["別の方法で".into()], true);
        assert!(is_said.unwrap());
    };
    let bot_yes: Step = |hako, _| hako.talks.answer(&hako.bot.id, "b", &Answer::Yes);
    let over: Step = |_, hear| hear(OVER);
    // Whether the Bot waits, and its worker.
    let cases: &[(&str, (bool, bool), &[Step])] = &[
        ("nothing", (false, false), &[]),
        ("the worker", (false, true), &[asks]),
        ("the worker, seen", (false, true), &[asks, seen]),
        ("allowed", (false, false), &[asks, yes]),
        ("refused", (false, false), &[asks, no]),
        ("answered in words", (false, false), &[asks, words]),
        ("taken back", (false, false), &[asks, takes_back]),
        (
            "one of two answered",
            (false, true),
            &[asks, asks_again, yes],
        ),
        ("the Bot", (true, false), &[bot_asks]),
        ("the Bot, seen", (true, false), &[bot_asks, seen]),
        ("both", (true, true), &[bot_asks, asks]),
        (
            "both, the Bot answered",
            (false, true),
            &[bot_asks, asks, bot_yes],
        ),
        ("Hako Bots ended", (false, false), &[bot_asks, asks, over]),
    ];
    for (what, expected, steps) in cases {
        let (hako, hear) = running();
        for step in *steps {
            step(&hako, &hear);
        }
        let row = hako.the_row();
        let waits = row.workers.iter().any(|worker| worker.asks);
        assert_eq!((row.asks, waits), *expected, "{what}");
        while hako.told.try_recv().is_ok() {}
        hako.open();
        let (own, of_worker) = loop {
            if let Told::Opened { state, asking, .. } = hako.told() {
                break (matches!(state, State::Asks(_)), !asking.is_empty());
            }
        };
        assert_eq!((own, of_worker), *expected, "{what}");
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
    // The Bot is done with the worker before the user answers.
    let stopped = Worker {
        stopped: true,
        ..first()
    };
    hako.happens(&hear, Event::Workers(vec![stopped]));
    assert_eq!(unanswered(), ["b", "w2"]);
    hako.happens(&hear, ENDED);
    hear(OVER);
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
    hear(OVER);
    assert_eq!(hako.opened().0, ["前"]);
}

type Does<'a> = &'a dyn Fn(&Outside, &Hear);

#[test]
fn what_a_bot_said_and_its_worker_never_reads_goes_from_the_conversation() {
    let dropped = |id: &str| began(id).replace("started", "cancelled");
    // The last one ends Hako Bots.
    let after: [(Does, bool); 3] = [
        // The user stopped it.
        (
            &|hako, hear| {
                hako.says(hear, 4, &dropped("二つ目"));
                // One that it did not end the answer to, which it says so too.
                hako.says(hear, 5, &dropped("一つ目"));
                hako.is(hear, 6, IDLE);
            },
            false,
        ),
        (&|hako, hear| hako.of_worker(hear, 4, ENDED), false),
        (&|_, hear| hear(OVER), true),
    ];
    for is_read in [true, false] {
        for (after, is_over) in after {
            let (hako, hear) = running();
            hako.open_worker();
            hako.catches_up(&hear, vec![]);
            let tells = |number: u64, id: &str| {
                let (id, text) = (id.into(), id.into());
                hako.of_worker(&hear, number, Event::Said { id, text });
            };
            tells(1, "一つ目");
            if is_read {
                hako.is(&hear, 2, RUNNING);
                hako.says(&hear, 2, &began("一つ目"));
                tells(3, "二つ目");
            }
            let before = [">> ログインを直してください", ">> 一つ目"];
            assert_eq!(hako.shown(), before);
            after(&hako, &hear);
            let left = &before[..if is_read { 2 } else { 1 }];
            assert_eq!(hako.shown(), left);
            // Nor does it come back.
            hako.open();
            // Then it is the next one that says what there is.
            let hear = match is_over {
                true => hako.hears.recv_timeout(LIMIT).unwrap(),
                false => hear,
            };
            hako.settle(&hear);
            hako.open_worker();
            hako.catches_up(&hear, vec![]);
            assert_eq!(hako.opened().0, before[..1]);
        }
    }
}

#[test]
fn a_worker_that_never_began_can_only_be_read() {
    for is_gone in [false, true] {
        let (hako, hear) = running();
        let new = |working: bool| Worker {
            begun: false,
            working,
            ..first()
        };
        hako.happens(&hear, Event::Workers(vec![new(true)]));
        hako.open_worker();
        hako.catches_up(&hear, vec![]);
        hako.talks
            .say(&hako.worker(), &["急いで".into()], false)
            .unwrap();
        hako.talks
            .say(&hako.worker(), &["あと".into()], false)
            .unwrap();
        hako.of_worker(&hear, 1, ENDED);
        if is_gone {
            hear(OVER);
        } else {
            hako.happens(&hear, Event::Workers(vec![new(false)]));
        }
        assert!(hako.the_row().workers.is_empty());
        while hako.told() != Told::Now(State::Stopped) {}
        assert!(
            !hako
                .talks
                .say(&hako.worker(), &["まだ".into()], false)
                .unwrap()
        );
        assert!(!hako.talks.is_any_busy());
        // Its Bot hears of it, unless that was in Hako Bots alone.
        let returned = hako.talks.returned().remove(&hako.worker());
        let returned = returned.map(|mut back| said::text(&back.remove(0).parts));
        if is_gone {
            assert_eq!(hako.shown(), [">> ログインを直してください"]);
            assert_eq!(returned.as_deref(), Some("急いで\nあと"));
        } else {
            let shown = [">> ログインを直してください", "> 急いで", "> あと"];
            assert_eq!(hako.shown(), shown);
            assert_eq!(returned, None);
        }
    }
}

#[test]
fn a_worker_that_goes_on_for_its_bot_gets_what_the_one_before_did_not_read() {
    let (hako, hear) = running();
    hako.talks
        .say(&hako.worker(), &["続けて".into()], false)
        .unwrap();
    assert_eq!(hako.asked_of_worker().len(), 1);
    hako.of_worker(&hear, 1, Event::Started);
    assert_eq!(hako.asked_of_worker(), []);
    // It was said as that one ended, which was not at work any more.
    hako.of_worker(&hear, 2, ENDED);
    let asked = hako.asked_of_worker();
    assert!(matches!(&asked[..], [Ask::Send { line }, ..] if line.contains("続けて")));
    hako.of_worker(&hear, 2, cut_off());
    hako.settle(&hear);

    hako.of_worker(&hear, 3, Event::Started);
    let asked = hako.asked_of_worker();
    assert!(matches!(&asked[..], [Ask::Send { line }] if line.contains("続けて")));
}

#[test]
fn what_the_user_wrote_stays_when_the_bot_stops_a_worker_before_it_gives_that_back() {
    let (hako, hear) = running();
    hako.open_worker();
    hako.catches_up(&hear, vec![]);
    hako.is(&hear, 1, RUNNING);
    hako.talks
        .say(&hako.worker(), &["あと".into()], false)
        .unwrap();
    hako.talks.stop(&hako.worker()).unwrap();
    hako.settle(&hear);
    let stopped = Worker {
        stopped: true,
        ..first()
    };
    hako.happens(&hear, Event::Workers(vec![stopped]));
    assert_eq!(hako.added(), ["> あと"]);
    // Its Bot hears of it.
    hako.of_worker(&hear, 2, ENDED);
    assert!(hako.talks.returned().is_empty());
}

#[test]
fn opening_a_worker_has_its_bot_go_on_too() {
    let (hako, hear) = running();
    hako.happens(&hear, ENDED);
    hako.settle(&hear);
    hako.open_worker();
    let asked = hako.asked.recv_timeout(LIMIT).unwrap();
    assert_eq!(asked.ask, Ask::CatchUp { after: 0 });
    hako.start();
}

#[test]
fn what_a_worker_asks_is_done_with_in_both_conversations() {
    let replies = |hako: &Outside, _: &Hear| {
        assert!(
            hako.talks
                .say(&hako.worker(), &["別の方法で".into()], true)
                .unwrap()
        );
    };
    let stops = |hako: &Outside, _: &Hear| hako.talks.stop(&hako.worker()).unwrap();
    let answers = |hako: &Outside, _: &Hear| hako.talks.answer(&hako.worker(), "q", &Answer::Yes);
    let ways: [(Does, usize); 3] = [(&replies, 2), (&stops, 2), (&answers, 1)];
    for (way, lines) in ways {
        let (hako, hear) = running();
        hako.is(&hear, 1, RUNNING);
        hako.says(&hear, 2, &asks_to_run("q", "ls"));
        assert!(matches!(hako.told(), Told::Asking(asking) if asking.len() == 1));
        hako.settle(&hear);
        way(&hako, &hear);
        assert_eq!(hako.told(), Told::Asking(vec![]));
        assert_eq!(hako.asked_of_worker().len(), lines);
        hako.open_worker();
        hako.catches_up(&hear, vec![]);
        assert!(!matches!(hako.opened().1, State::Asks(_)));
    }
}

#[test]
fn has_what_a_server_asked_a_worker_when_the_user_goes_to_it_after_that() {
    let step = r#"{"type":"assistant","uuid":"of 1","timestamp":"2026-12-24T03:07:04.599Z","message":{"content":[{"type":"tool_use","id":"t1","name":"mcp__a__b","input":{}}]}}"#;
    let (hako, hear) = running();
    hako.is(&hear, 1, RUNNING);
    hako.says(&hear, 2, step);
    hako.says(
        &hear,
        3,
        r#"{"type":"control_request","request_id":"q","request":{"subtype":"elicitation","mcp_server_name":"a","message":"いい？","mode":"form","requested_schema":{"properties":{}},"property_order":[]}}"#,
    );
    let Told::Asking(asking) = hako.told() else {
        panic!();
    };
    let expected = "のワーカーが MCP サーバー「a」からの確認への回答を求めています";
    assert_eq!(asking[0].wish, expected);
    let filled = serde_json::json!({ "a": "b" });
    hako.talks.fill(&hako.worker(), "q", &filled);
    let listed = hako.talks.lock().list[&hako.bot.id].asking[0]
        .question
        .clone();
    assert_eq!(listed.filled, Some(filled));
    hako.talks.answer(&hako.worker(), "q", &Answer::Yes);
    assert_eq!(hako.told(), Told::Asking(vec![]));
    hako.open_worker();
    let kept = output(2, step.into());
    let after = output(3, answer("a1", "終わり").replace("2026", "2999"));
    hako.catches_up(&hear, vec![kept, after]);
    let shown = hako.opened().0;
    assert_eq!(
        shown[shown.len() - 2..],
        ["Accepted", "終わり"],
        "{shown:?}"
    );
    // It is of the worker, and not of its Bot.
    let kept = hako.bots.asked(&hako.bot.id).unwrap();
    assert_eq!((kept.len(), &kept[0].of), (1, &hako.worker()));
}

#[test]
fn says_that_the_user_opened_the_page_of_a_worker() {
    let (hako, hear) = running();
    hako.is(&hear, 1, RUNNING);
    hako.says(
        &hear,
        2,
        r#"{"type":"control_request","request_id":"q","request":{"subtype":"elicitation","mcp_server_name":"a","message":"接続","mode":"url","url":"https://a.b"}}"#,
    );
    for opened in [false, true] {
        let Told::Asking(asking) = hako.told() else {
            panic!();
        };
        assert_eq!(asking.len(), 1);
        assert_eq!(asking[0].question.page().unwrap().1, opened);
        hako.talks.opened(&hako.worker(), "q");
    }
}

#[test]
fn shows_a_worker_that_was_cleared_with_what_was_before() {
    let mut worker = first();
    worker.sessions.push("s2".into());
    let hako = with(&[worker]);
    hako.log("s1", &(answer("a1", "前") + "\n"));
    hako.log("s2", &(answer("a2", "あと") + "\n"));
    hako.open_worker();
    assert_eq!(hako.opened().0, ["前", "あと"]);
    hako.start();
}

#[test]
fn a_worker_that_broke_off_goes_on_once_the_user_wants_that() {
    let (hako, hear) = running();
    hako.open_worker();
    hako.catches_up(&hear, vec![]);
    hako.is(&hear, 1, RUNNING);
    hako.of_worker(&hear, 2, cut_off());
    while hako.told() != Told::Now(broke_off()) {}
    assert!(!hako.the_row().unread);
    hako.settle(&hear);
    hako.open_worker();
    assert_eq!(hako.opened().1, broke_off());
    assert_eq!(hako.asked_of_worker(), []);

    hako.talks.go_on(&hako.worker()).unwrap();
    assert_eq!(hako.added(), ["> 続けて"]);
    assert_eq!(hako.told(), Told::Now(State::Working));
    let asked = hako.asked_of_worker();
    assert!(matches!(&asked[..], [Ask::Send { line }] if line.contains("続けて")));
}

#[test]
fn a_worker_that_cannot_start_is_tried_again_only_when_that_can_help() {
    let failed = |hako: &Outside| loop {
        if let Told::Now(State::Failed(trouble)) = hako.told() {
            break trouble;
        }
    };
    let why = || Event::NotStarted(NotStarted::Other("why".into()));
    let (hako, hear) = running();
    hako.log("s1", &(answer("a1", "前") + "\n"));
    hako.open_worker();
    hako.catches_up(&hear, vec![]);
    hako.talks
        .say(&hako.worker(), &["続けて".into()], false)
        .unwrap();
    hako.settle(&hear);
    hako.of_worker(&hear, 1, why());
    assert_eq!(failed(&hako), Trouble::not_started("why".into()));
    assert!(hako.talks.returned().is_empty());
    hako.settle(&hear);
    hako.talks.go_on(&hako.worker()).unwrap();
    let asked = hako.asked_of_worker();
    assert!(matches!(&asked[..], [Ask::Send { line }] if line.contains("続けて")));
    assert_eq!(hako.shown(), ["前", "> 続けて"]);

    // It was to go on for its Bot, which hears of it.
    let (hako, hear) = running();
    hako.log("s1", &(answer("a1", "前") + "\n"));
    hako.open_worker();
    hako.catches_up(&hear, vec![]);
    hako.of_worker(&hear, 1, why());
    assert_eq!(failed(&hako).goes_on, None);
}

#[test]
fn says_so_when_there_is_nothing_that_a_worker_can_go_on_with() {
    let (hako, hear) = running();
    hako.open_worker();
    hako.catches_up(&hear, vec![]);
    let cases = [
        (NotStarted::NoFolder("gone".into()), Trouble::no_folder()),
        (
            NotStarted::Other("No conversation found".into()),
            Trouble::no_log(),
        ),
    ];
    for (number, (why, trouble)) in (1..).zip(cases) {
        hako.talks
            .say(&hako.worker(), &["続けて".into()], false)
            .unwrap();
        hako.of_worker(&hear, number, Event::NotStarted(why));
        while hako.told() != Told::Now(State::Failed(trouble.clone())) {}
        let returned = hako.talks.returned().remove(&hako.worker()).unwrap();
        assert_eq!(returned.last().unwrap().parts, ["続けて".into()]);
        assert_eq!(trouble.goes_on, None);
        assert!(!hako.talks.is_any_busy());
    }
}

#[test]
fn says_so_when_the_conversation_of_a_worker_cannot_be_read_and_tries_again() {
    let (hako, hear) = running();
    hako.log("s1", &(answer("a1", "前") + "\n"));
    let away = hako.folder.join("away");
    fs::rename(&hako.logs, &away).unwrap();
    fs::write(&hako.logs, "").unwrap();
    hako.open_worker();
    let Told::Opened { title, state, .. } = hako.told() else {
        panic!("not opened");
    };
    assert_eq!(title.as_deref(), Some("ログイン"));
    assert!(matches!(state, State::Failed(why) if why.goes_on.is_some()));
    // It could not be shown.
    assert!(
        !hako
            .talks
            .say(&hako.worker(), &["続けて".into()], false)
            .unwrap()
    );

    fs::remove_file(&hako.logs).unwrap();
    fs::rename(&away, &hako.logs).unwrap();
    hako.talks.go_on(&hako.worker()).unwrap();
    hako.catches_up(&hear, vec![]);
    assert_eq!(hako.opened().0, ["前"]);
}

#[test]
fn a_worker_goes_on_once_the_user_signed_in_for_it() {
    // The user can go elsewhere meanwhile.
    for leaves in [false, true] {
        let (hako, hear) = running();
        let said = r#"{"type":"user","uuid":"u1","origin":{"kind":"human"},"message":{"role":"user","content":"続けて"}}"#;
        hako.log("s1", &format!("{said}\n{SIGNED_OUT}\n"));
        hako.open_worker();
        hako.catches_up(&hear, vec![]);
        while !matches!(hako.told(), Told::Opened { .. }) {}
        hako.of_worker(&hear, 10, Event::Started);
        hako.talks.go_on(&hako.worker()).unwrap();
        let signs_in = hako.sign_ins.recv_timeout(LIMIT).unwrap();
        if leaves {
            hako.open();
        }
        hako.settle(&hear);
        signs_in.send(true).unwrap();
        hako.make_way(&hear, &hako.worker());
        let asked = hako.asked_of_worker();
        let says = |ask: &Ask| matches!(ask, Ask::Send { line } if line.contains("続けて"));
        assert_eq!(asked.iter().filter(|ask| says(ask)).count(), 1);
        if !leaves {
            assert_eq!(hako.shown(), ["> 続けて"]);
        }
    }
}

/// What was said to it, or waited in its queue, also when the user does not press the button.
#[test]
fn a_worker_that_waits_for_the_user_to_sign_in_gets_all_that_waits_once() {
    for types in [false, true] {
        let (hako, hear) = running();
        hako.open_worker();
        hako.catches_up(&hear, vec![]);
        hako.of_worker(&hear, 10, Event::Started);
        hako.is(&hear, 11, RUNNING);
        let say = |text: &str| hako.talks.say(&hako.worker(), &[text.into()], false);
        assert!(say("待つ").unwrap());
        hako.of_worker(&hear, 12, cut_off());
        // Its Bot told it something.
        hako.of_worker(&hear, 13, Event::Started);
        hako.is(&hear, 14, RUNNING);
        hako.says(&hear, 15, SIGNED_OUT);
        hako.is(&hear, 16, IDLE);
        hako.settle(&hear);
        if types {
            assert!(say("打つ").unwrap());
        } else {
            hako.talks.go_on(&hako.worker()).unwrap();
            let signs_in = hako.sign_ins.recv_timeout(LIMIT).unwrap();
            signs_in.send(true).unwrap();
        }
        hako.make_way(&hear, &hako.worker());
        let next = if types { "打つ" } else { "続けて" };
        let asked = hako.asked_of_worker();
        let is_of =
            |ask: &Ask, text: &str| matches!(ask, Ask::Send { line } if line.contains(text));
        for text in ["待つ", next] {
            let times = asked.iter().filter(|ask| is_of(ask, text)).count();
            assert_eq!(times, 1, "{text}: {asked:?}");
        }
    }
}

#[test]
fn one_that_broke_off_goes_on_only_when_the_user_wants_that_one_to() {
    let is_broken = |hako: &Outside, id: &str| {
        let all = hako.talks.lock();
        let failure = all.talks[id].failure.as_ref();
        failure.is_some_and(Trouble::is_in_the_middle)
    };
    let (hako, hear) = running();
    let (bot, worker) = (hako.bot.id.clone(), hako.worker());
    hako.state(&hear, "running", "s");
    hako.is(&hear, 1, RUNNING);
    hear(OVER);
    assert!(is_broken(&hako, &bot) && is_broken(&hako, &worker));
    hako.settle(&hear);

    hako.talks.go_on(&bot).unwrap();
    hako.start();
    assert_eq!(hako.sent().1, "続けて");
    assert!(!is_broken(&hako, &bot) && is_broken(&hako, &worker));
    hako.settle(&hear);
    let hear = hako.hears.try_iter().last().unwrap();
    hako.happens(&hear, cut_off());
    hako.talks.go_on(&worker).unwrap();
    let is_other = |asked: &Request| !matches!(asked.ask, Ask::Forget { .. });
    let asked = hako.asked.iter().find(is_other).unwrap();
    assert_eq!(asked.conversation, worker);
    assert!(matches!(asked.ask, Ask::Send { line } if line.contains("続けて")));
    hako.start();
    // It runs, so that it hears of the worker.
    hako.settle(&hear);
    assert!(is_broken(&hako, &bot) && !is_broken(&hako, &worker));
    assert_eq!(hako.the_row().says, "異常終了しました。");
    hako.line(&hear, &answer("a1", "はい"));
    assert!(!is_broken(&hako, &bot));
}

#[test]
fn what_keeps_a_bot_from_starting_shows_with_its_workers_too() {
    let hako = with(&[first()]);
    hako.open_worker();
    hako.start();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    hako.settle(&hear);
    let why = NotStarted::Other("why".into());
    hako.happens(&hear, Event::NotStarted(why));
    let failed = State::Failed(Trouble::not_started("why".into()));
    assert_eq!(hako.told(), Told::Now(failed));

    hako.talks.go_on(&hako.worker()).unwrap();
    assert_eq!(hako.told(), Told::Now(State::Preparing));
    hako.start();
    assert_eq!(hako.told(), Told::Now(State::Idle));
}

#[test]
fn a_worker_that_starts_is_at_work_and_shows_its_task() {
    let hako = with(&[]);
    hako.open();
    hako.start();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    let new = Worker {
        begun: false,
        working: true,
        ..first()
    };
    hako.happens(&hear, Event::Workers(vec![new]));
    let (id, text) = ("t1".into(), "直して".into());
    hako.of_worker(&hear, 1, Event::Said { id, text });
    hako.open_worker();
    hako.catches_up(&hear, vec![]);
    while hako.opened() != (vec![">> 直して".into()], State::Working) {}
    hako.talks
        .say(&hako.worker(), &["急いで".into()], false)
        .unwrap();
    hako.open();
    hako.open_worker();
    hako.catches_up(&hear, vec![]);
    assert_eq!(hako.shown(), [">> 直して"]);
    hako.is(&hear, 2, RUNNING);
    hako.says(&hear, 3, &began("t1"));
    assert_eq!(hako.shown(), [">> 直して"]);
}

#[test]
fn the_user_gets_back_what_nobody_got_from_hako() {
    // Hako Bots ended, and the next one has nothing of it.
    let (hako, hear) = running();
    hako.is(&hear, 1, RUNNING);
    hako.talks
        .say(&hako.worker(), &["あと".into()], false)
        .unwrap();
    hear(OVER);
    hako.settle(&hear);
    hako.open();
    hako.start();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    let stopped = Worker {
        stopped: true,
        ..first()
    };
    hako.happens(&hear, Event::Workers(vec![stopped]));
    let back = |hako: &Outside| {
        let returned = hako.talks.returned().remove(&hako.worker());
        let texts = returned.unwrap_or_default().into_iter();
        texts
            .map(|back| said::text(&back.parts))
            .collect::<Vec<_>>()
    };
    assert_eq!(back(&hako), ["あと"]);

    // The user dropped one of them.
    let (hako, hear) = running();
    hako.talks
        .say(&hako.worker(), &["一".into()], false)
        .unwrap();
    hako.talks
        .say(&hako.worker(), &["二".into()], false)
        .unwrap();
    let id = {
        let all = hako.talks.lock();
        all.talks[&hako.worker()].waiting.queue()[0].id.clone()
    };
    hako.talks.take_out(&hako.worker(), &id, false).unwrap();
    let gone = Event::NotStarted(NotStarted::NoFolder("gone".into()));
    hako.of_worker(&hear, 1, gone);
    assert_eq!(back(&hako), ["一"]);
}

#[test]
fn needs_one_sign_in_for_the_bot_and_its_workers() {
    let (hako, hear) = running();
    hako.log("s1", &format!("{SIGNED_OUT}\n"));
    hako.line(&hear, SIGNED_OUT);
    hako.talks.go_on(&hako.bot.id).unwrap();
    let signs_in = hako.sign_ins.recv_timeout(LIMIT).unwrap();
    signs_in.send(true).unwrap();
    hako.make_way(&hear, &hako.bot.id);
    hako.start();
    assert_eq!(hako.sent().1, "続けて");
    hako.open_worker();
    hako.catches_up(&hear, vec![]);
    hako.settle(&hear);
    hako.talks.go_on(&hako.worker()).unwrap();
    let asked = hako.asked_of_worker();
    assert!(matches!(&asked[..], [Ask::Send { line }] if line.contains("続けて")));
    assert!(hako.sign_ins.try_recv().is_err());
}

#[test]
fn tells_what_the_workers_are_that_the_bot_ever_had_and_opens_them() {
    let (hako, hear) = running();
    let is = |stopped: bool, worked: u64| Worker {
        stopped,
        worked,
        ..first()
    };
    let known = |worked: u64| Known {
        number: 1,
        worker: hako.worker(),
        title: "ログイン".into(),
        worked,
    };
    hako.happens(&hear, Event::Workers(vec![is(false, 1)]));
    assert_eq!(hako.told(), Told::Known(vec![known(1)]));
    // The last of it ended.
    hako.happens(&hear, Event::Workers(vec![is(true, 1)]));
    hako.happens(&hear, Event::Workers(vec![is(true, 2)]));
    assert_eq!(hako.told(), Told::Known(vec![known(2)]));

    hako.log("s1", &format!("{}\n", answer("a1", "直しました")));
    hako.open_worker();
    hako.catches_up(&hear, vec![]);
    while hako.opened() != (vec!["直しました".into()], State::Stopped) {}
    // Also when Hako starts.
    let stopped = with(&[is(true, 3)]);
    stopped.open();
    let Told::Opened { known, .. } = stopped.told() else {
        panic!("not opened");
    };
    assert_eq!(known.len(), 1);
    assert_eq!((known[0].number, known[0].worked), (1, 3));
}

/// The list does not have one that was stopped.
#[test]
fn says_the_title_of_a_worker_as_its_conversation_is_opened() {
    let title = |hako: &Outside| loop {
        if let Told::Opened { title, state, .. } = hako.told() {
            break (title, matches!(state, State::Failed(_)));
        }
    };
    let hako = with(&[Worker {
        stopped: true,
        ..first()
    }]);
    let change = |bot: &mut Bot| bot.sessions = vec!["s1".into()];
    hako.bots.change(&hako.bot.id, change).unwrap();
    let away = hako.folder.join("away");
    fs::rename(&hako.logs, &away).unwrap();
    fs::write(&hako.logs, "").unwrap();
    // Not even the Bot can be read.
    hako.open_worker();
    assert_eq!(title(&hako), (Some("ログイン".into()), true));

    fs::remove_file(&hako.logs).unwrap();
    fs::rename(&away, &hako.logs).unwrap();
    // Before Hako Bots runs, which would be asked for what it kept.
    hako.open_worker();
    assert_eq!(title(&hako), (Some("ログイン".into()), false));
    hako.open();
    assert_eq!(title(&hako), (None, false));
}

/// What Hako Bots tells the Bot of its worker.
fn done(text: &str) -> String {
    reports::write(&first(), DONE, &[], &[], text)
}

/// Claude Code does not say what it was, when the Bot was at rest.
#[test]
fn shows_what_a_bot_is_told_of_its_workers_when_it_gets_to_it() {
    let (hako, hear) = running();
    let tells = |id: &str| {
        let (id, text) = (id.into(), done("直しました"));
        hako.happens(&hear, Event::Said { id, text });
    };
    let begins = |id: &str| began(id).replace('}', r#","written_at":"9"}"#);
    let shown = || {
        let all = hako.talks.lock();
        let conversation = all.talks[&hako.bot.id].conversation.as_ref();
        let items = conversation.unwrap().items(None, PAGE).iter();
        items
            .map(|item| (item.id.clone(), item.at.clone()))
            .collect::<Vec<_>>()
    };
    let row = |id: &str| (id.to_string(), Some("9".to_string()));
    tells("t1");
    assert_eq!(shown(), []);
    // Not all of it has the Bot answer.
    assert!(!hako.the_row().at_work);
    // It was stopped before it got to it, and is told again.
    hako.line(&hear, &began("t1").replace("started", "cancelled"));
    tells("t2");
    hako.line(&hear, &begins("t1"));
    assert_eq!(shown(), []);
    hako.line(&hear, &begins("t2"));
    hako.line(&hear, &begins("t2"));
    assert_eq!(shown(), [row("t2/0")]);
    // Claude Code says it itself in the middle of an answer.
    let text = done("テストも");
    let echo = serde_json::json!({"type": "user", "uuid": "t4", "isReplay": true,
        "timestamp": "9", "origin": {"kind": "unclassified"}, "message": {"content": text}});
    hako.happens(
        &hear,
        Event::Said {
            id: "t4".into(),
            text,
        },
    );
    hako.line(&hear, &echo.to_string());
    hako.line(&hear, &begins("t4"));
    assert_eq!(shown(), [row("t2/0"), row("t4/0")]);
    // It is the answer of the Bot that is new.
    assert!(!hako.the_row().unread);
    assert_eq!(hako.notices(), Vec::<String>::new());

    // The next Claude Code gets none of it.
    tells("t3");
    hako.happens(&hear, ENDED);
    hako.line(&hear, &begins("t3"));
    assert_eq!(shown(), [row("t2/0"), row("t4/0")]);
}

#[test]
fn gives_back_what_a_hook_kept_from_a_worker_and_shows_what_the_bot_said() {
    let (hako, hear) = running();
    hako.open_worker();
    hako.catches_up(&hear, vec![]);
    hako.settle(&hear);
    hako.notices();
    hako.talks.in_front(false);
    let id = hako.worker();
    let own = |text: &str| {
        assert!(hako.talks.say(&id, &[text.into()], false).unwrap());
        let sent = hako
            .asked_of_worker()
            .into_iter()
            .find_map(|ask| match ask {
                Ask::Send { line } => Some(line),
                _ => None,
            });
        let sent: serde_json::Value = serde_json::from_str(&sent.unwrap()).unwrap();
        sent["uuid"].as_str().unwrap().to_string()
    };
    let shown = || {
        let short = |text: String| {
            if text.contains("ブロックしました") {
                "x".into()
            } else {
                text
            }
        };
        hako.shown().into_iter().map(short).collect::<Vec<_>>()
    };
    let is_new = || hako.the_row().says == "ワーカーに送信できませんでした。";

    let said = own("SECRET");
    hako.is(&hear, 1, RUNNING);
    hako.says(&hear, 2, &began(&said));
    hako.says(&hear, 3, &blocks("だめ"));
    hako.says(&hear, 4, &over(&[&said]));
    hako.is(&hear, 5, IDLE);
    let returned = hako.talks.returned().remove(&id).unwrap();
    assert_eq!(said::text(&returned[0].parts), "SECRET");
    assert_eq!(shown(), [">> ログインを直してください"]);
    assert!(is_new() && hako.the_row().unread && !hako.of_file().unread);
    assert_eq!(hako.notices(), ["ワーカーに送信できませんでした。"]);
    // It says so in its own conversation.
    hako.talks.in_front(true);
    assert!(!is_new() && !hako.the_row().unread);

    // What the Bot says does not go back to the user.
    let tells = |number, id: &str| {
        let (id, text) = (id.into(), "頼む".into());
        hako.of_worker(&hear, number, Event::Said { id, text });
    };
    tells(6, "t1");
    hako.is(&hear, 7, RUNNING);
    hako.says(&hear, 8, &began("t1"));
    hako.says(&hear, 9, &blocks("だめ"));
    hako.says(&hear, 10, &over(&["t1"]));
    hako.is(&hear, 11, IDLE);
    assert_eq!(shown()[1..], [">> 頼む", "x"]);
    // Claude Code does not keep it, and Hako does while Hako Bots runs. What went back is in
    // the lines that Hako Bots has.
    hako.open();
    hako.log("s1", &answer("x", "はい"));
    hako.open_worker();
    let again = json!({"type": "user", "uuid": said, "isReplay": true,
        "origin": {"kind": "human"}, "message": {"content": "SECRET"}});
    hako.catches_up(&hear, vec![output(1, again.to_string())]);
    assert_eq!(shown(), ["はい", ">> 頼む", "x"]);
}
