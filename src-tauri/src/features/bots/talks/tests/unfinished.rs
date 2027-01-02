use std::collections::BTreeMap;

use super::*;
use crate::features::bots::picture::testing::png;

const STOPPED: &str = "作業中に停止しました。";

fn stopped() -> State {
    State::Failed(Trouble::stopped())
}

/// Hako ended in whatever way, and was opened again.
fn again(hako: Outside) -> Outside {
    let Outside {
        talks, folder, bot, ..
    } = hako;
    drop(talks);
    opened(folder, bot, |_| Ok(Got::at("/claude")))
}

/// A Bot that runs, with a worker that does nothing.
fn with_worker() -> (Outside, Hear) {
    let hako = ready(&["s"]);
    let is = Worker {
        working: false,
        sessions: vec!["s1".into()],
        ..worker(1, "ログイン")
    };
    let change = |bot: &mut Bot| bot.workers = vec![is];
    hako.bots.change(&hako.bot.id, change).unwrap();
    hako.open();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    hako.start();
    while hako.told() != Told::Now(State::Idle) {}
    (hako, hear)
}

impl Outside {
    fn state_of(&self, id: &str) -> State {
        self.talks.lock().talks[id].state()
    }

    fn unfinished(&self) -> Vec<String> {
        let bot = self.bots.all().unwrap().unwrap().remove(0);
        bot.unfinished.into_keys().collect()
    }

    fn runs(&self, hear: &Hear, id: &str, state: &str) {
        let line = format!(
            r#"{{"type":"system","subtype":"session_state_changed","state":"{state}","session_id":"s"}}"#
        );
        self.happens_in(id, hear, Event::Output { line });
    }

    /// What was said next to the one with this ID, by the ID of that.
    fn asked_until(&self, id: &str) -> String {
        loop {
            let asked = self.asked.recv_timeout(LIMIT).unwrap();
            if let Ask::Send { line } = &asked.ask
                && asked.conversation == id
            {
                break claude::said(line).unwrap();
            }
        }
    }

    fn draft(&self) -> Option<Vec<Part>> {
        self.talks.written().0.remove(&self.bot.id)
    }

    fn drafts(&self) -> PathBuf {
        self.folder.join(format!("drafts/{}.json", self.bot.id))
    }
}

#[test]
fn a_bot_that_hako_cut_off_goes_on_once_the_user_wants_that() {
    let hako = ready(&[]);
    let (_, ids) = busy(&hako, &["やあ"]);
    let said = format!(
        r#"{{"type":"user","uuid":"{}","timestamp":"2026-12-24T00:00:00Z","origin":{{"kind":"human"}},"message":{{"content":"やあ"}}}}"#,
        ids[0]
    );
    hako.log("s", &(said + "\n"));

    let hako = again(hako);
    hako.talks.tell_of_unfinished().unwrap();
    assert_eq!(hako.notices(), [STOPPED]);
    let row = hako.talks.rows().unwrap().remove(0);
    assert_eq!((row.says.as_str(), row.unread), (STOPPED, true));
    assert!(!row.at_work && !hako.talks.is_any_busy());
    hako.open();
    while !matches!(hako.told(), Told::Opened { state, queue, items, .. }
        if state == stopped() && queue.is_empty() && texts(&items) == ["やあ"])
    {}
    hako.asks_nothing();
    assert!(hako.hears.try_recv().is_err());

    // The user does nothing about it, and it is no news any more.
    let hako = again(hako);
    hako.talks.tell_of_unfinished().unwrap();
    assert!(hako.talks.lock().talks.is_empty());
    hako.talks.read_all().unwrap();
    assert_eq!(hako.notices(), [""; 0]);
    hako.open();
    assert_eq!(hako.state_of(&hako.bot.id), stopped());
    hako.asks_nothing();

    hako.talks.go_on(&hako.bot.id).unwrap();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    hako.start();
    let (id, text) = hako.sent();
    assert_eq!(text, "続けて");
    hako.state(&hear, "running", "s");
    hako.line(&hear, &began(&id));
    assert_eq!(hako.unfinished(), [hako.bot.id.as_str()]);
    hako.state(&hear, "idle", "s");
    assert!(hako.unfinished().is_empty() && !hako.drafts().exists());

    let hako = again(hako);
    hako.talks.read_all().unwrap();
    assert_eq!(hako.state_of(&hako.bot.id), State::Idle);
    hako.open();
    hako.start();
}

#[test]
fn knows_what_is_in_the_middle_of_something_as_it_begins() {
    let hako = ready(&[]);
    hako.open();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    hako.start();
    assert!(hako.unfinished().is_empty());
    hako.say("a");
    let id = hako.sent().0;
    assert_eq!(hako.unfinished().len(), 1);
    // In whichever order Claude Code says these two.
    hako.line(&hear, &began(&id));
    assert_eq!(hako.unfinished().len(), 1);
    hako.state(&hear, "running", "s");
    hako.line(&hear, &asks_to_run("q", "ls"));
    hako.state(&hear, "requires_action", "s");
    assert_eq!(hako.unfinished().len(), 1);

    // Only a command that it left running still runs.
    hako.line(
        &hear,
        r#"{"type":"system","subtype":"background_tasks_changed","tasks":[{"task_id":"1"}]}"#,
    );
    hako.state(&hear, "idle", "s");
    assert!(hako.talks.is_any_at_work() && hako.unfinished().is_empty());
    let hako = again(hako);
    hako.talks.tell_of_unfinished().unwrap();
    hako.talks.read_all().unwrap();
    assert_eq!(hako.notices(), [""; 0]);
    assert_eq!(hako.state_of(&hako.bot.id), State::Idle);
}

#[test]
fn a_worker_that_hako_cut_off_goes_on_apart_from_its_bot() {
    let (hako, hear) = with_worker();
    let id = worker_of(&hako);
    hako.runs(&hear, &id, "running");
    assert_eq!(hako.unfinished(), [id.as_str()]);

    let hako = again(hako);
    hako.talks.tell_of_unfinished().unwrap();
    assert_eq!(
        hako.notices(),
        ["「ログイン」のワーカーが作業中に停止しました"]
    );
    let row = hako.talks.rows().unwrap().remove(0);
    assert_eq!((row.says.as_str(), row.unread), (STOPPED, true));
    // The user is to find it where they look first.
    hako.open();
    while !matches!(hako.told(), Told::Opened { state, .. } if state == stopped()) {}
    assert!(hako.hears.try_recv().is_err());
    // The Bot does something else, and has nothing to answer to after that.
    hako.say("a");
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    hako.start();
    let said = hako.sent().0;
    hako.state(&hear, "running", "s");
    hako.line(&hear, &began(&said));
    hako.state(&hear, "idle", "s");
    hako.talks.in_front(true);
    let known = Worker {
        working: false,
        cut_off: true,
        sessions: vec!["s1".into()],
        ..worker(1, "ログイン")
    };
    hako.happens(&hear, Event::Workers(vec![known]));
    hako.asks_nothing();
    assert_eq!(hako.state_of(&id), stopped());
    assert!(!hako.talks.rows().unwrap()[0].unread);

    // Neither when Claude Code ends, nor Hako Bots, nor Hako.
    hako.happens(&hear, cut_off());
    hear(Said::Over(Over::UnknownMessage));
    assert_eq!(hako.state_of(&id), stopped());
    let hako = again(hako);
    hako.talks.open(&id).unwrap();
    assert_eq!(hako.notices(), [""; 0]);
    assert_eq!(hako.state_of(&id), stopped());
    hako.asks_nothing();

    hako.talks.go_on(&id).unwrap();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    hako.start();
    let asked = hako.asked.recv_timeout(LIMIT).unwrap();
    assert_eq!(asked.conversation, id);
    assert!(matches!(&asked.ask, Ask::Send { line } if line.contains("続けて")));
    hako.happens_in(&id, &hear, Event::Started);
    assert_eq!(hako.state_of(&hako.bot.id), State::Idle);
    // Its Bot is done with it.
    let ended = Worker {
        stopped: true,
        ..worker(1, "ログイン")
    };
    hako.happens(&hear, Event::Workers(vec![ended]));
    assert!(hako.unfinished().is_empty());
}

/// Two workers, both at work as Hako ends.
fn with_workers_cut_off(bot_too: bool) -> (Outside, [String; 2]) {
    let (hako, hear) = with_worker();
    let ids = [1, 2].map(|number| format!("{}/w{number}", hako.bot.id));
    let both = [worker(1, "ログイン"), worker(2, "検索")].map(|is| Worker {
        sessions: vec![format!("s{}", is.number)],
        ..is
    });
    hako.happens(&hear, Event::Workers(both.to_vec()));
    if bot_too {
        hako.runs(&hear, &hako.bot.id, "running");
    }
    for id in &ids {
        hako.runs(&hear, id, "running");
    }
    for session in ["s1", "s2"] {
        hako.log(session, "");
    }
    let hako = again(hako);
    hako.talks.read_all().unwrap();
    assert_eq!(hako.unfinished().len(), if bot_too { 3 } else { 2 });
    (hako, ids)
}

#[test]
fn all_that_hako_cut_off_goes_on_with_the_bot() {
    for bot_too in [false, true] {
        let (hako, ids) = with_workers_cut_off(bot_too);
        let bot = hako.bot.id.clone();
        hako.open();
        while !matches!(hako.told(), Told::Opened { state, .. } if state == stopped()) {}
        hako.talks.go_on(&bot).unwrap();
        assert!(ids.iter().all(|id| hako.state_of(id) != stopped()));
        assert_ne!(hako.state_of(&bot), stopped());
        let hear = hako.hears.recv_timeout(LIMIT).unwrap();
        hako.start();
        let mut told: Vec<_> = (0..if bot_too { 3 } else { 2 })
            .map(|_| hako.asked.recv_timeout(LIMIT).unwrap())
            .filter(|asked| matches!(&asked.ask, Ask::Send { line } if line.contains("続けて")))
            .map(|asked| asked.conversation)
            .collect();
        told.sort();
        let mut all = ids.to_vec();
        all.extend(bot_too.then(|| bot.clone()));
        all.sort();
        assert_eq!(told, all, "{bot_too}");
        hako.asks_nothing();
        hako.runs(&hear, &ids[0], "running");
        // What did not start yet is still to go on, if Hako ended now.
        assert_eq!(hako.unfinished(), all);
    }
}

#[test]
fn the_bot_says_so_until_the_last_worker_goes_on() {
    let (hako, ids) = with_workers_cut_off(false);
    let bot = hako.bot.id.clone();
    hako.open();
    // Also once it did something else.
    hako.say("a");
    hako.start();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    let said = hako.sent().0;
    assert_eq!(hako.state_of(&bot), State::Working);
    assert_ne!(hako.talks.rows().unwrap()[0].says, STOPPED);
    hako.state(&hear, "running", "s");
    hako.line(&hear, &began(&said));
    hako.state(&hear, "idle", "s");
    assert_eq!(hako.state_of(&bot), stopped());
    hako.asks_nothing();

    hako.talks.go_on(&ids[0]).unwrap();
    assert_eq!(hako.state_of(&ids[1]), stopped());
    while hako.told() != Told::Now(stopped()) {}
    hako.talks.go_on(&ids[1]).unwrap();
    while hako.told() != Told::Now(State::Idle) {}
    assert_ne!(hako.talks.rows().unwrap()[0].says, STOPPED);
}

#[test]
fn a_worker_that_did_not_get_to_go_on_still_shows_with_the_bot() {
    let (hako, ids) = with_workers_cut_off(false);
    let bot = hako.bot.id.clone();
    hako.open();
    hako.talks.go_on(&bot).unwrap();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    hako.start();
    hako.runs(&hear, &ids[0], "running");
    hako.runs(&hear, &ids[0], "idle");
    let gone = Event::NotStarted(NotStarted::NoFolder("why".into()));
    hako.happens_in(&ids[1], &hear, gone);
    assert_eq!(hako.state_of(&bot), State::Failed(Trouble::no_folder()));
    // There is nothing to do about it but to go on with the Bot.
    hako.say("a");
    let said = hako.asked_until(&bot);
    hako.state(&hear, "running", "s");
    hako.line(&hear, &began(&said));
    hako.state(&hear, "idle", "s");
    assert_eq!(hako.state_of(&bot), State::Idle);
}

#[test]
fn trying_again_with_the_bot_has_its_workers_go_on_too() {
    let (hako, ids) = with_workers_cut_off(false);
    let bot = hako.bot.id.clone();
    hako.open();
    hako.talks.go_on(&bot).unwrap();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    hako.start();
    for id in [&bot, &ids[0], &ids[1]] {
        let why = NotStarted::Other("why".into());
        hako.happens_in(id, &hear, Event::NotStarted(why));
    }
    let failed = State::Failed(Trouble::not_started("why".into()));
    assert_eq!(hako.state_of(&bot), failed);
    while hako.asked.try_recv().is_ok() {}

    hako.talks.go_on(&bot).unwrap();
    let mut told = Vec::new();
    while told.len() < 3 {
        match hako.asked.recv_timeout(LIMIT).unwrap() {
            Request {
                conversation,
                ask: Ask::Send { line },
            } => {
                assert!(line.contains("続けて"));
                told.push(conversation);
            }
            Request {
                ask: Ask::Start(_), ..
            } => told.push("start".into()),
            _ => {}
        }
    }
    told.sort();
    let mut all = ids.to_vec();
    all.push("start".into());
    all.sort();
    assert_eq!(told, all);
    assert!(ids.iter().all(|id| hako.state_of(id) != failed));
}

#[test]
fn a_failed_start_for_a_worker_leaves_the_bot_where_it_broke_off() {
    let (hako, hear) = with_worker();
    let (bot, id) = (hako.bot.id.clone(), worker_of(&hako));
    hako.runs(&hear, &bot, "running");
    let hako = again(hako);
    hako.talks.read_all().unwrap();
    hako.talks.say(&id, &["a".into()], false).unwrap();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    hako.start();
    let why = NotStarted::Other("why".into());
    hako.happens(&hear, Event::NotStarted(why));
    assert_ne!(hako.state_of(&bot), stopped());
    assert!(hako.unfinished().contains(&bot));

    hako.talks.say(&id, &["b".into()], false).unwrap();
    while !matches!(hako.asked.recv_timeout(LIMIT).unwrap().ask, Ask::Start(_)) {}
    assert_eq!(hako.state_of(&bot), stopped());
    assert!(hako.unfinished().contains(&bot));
}

/// The next Hako took over from this one, before Hako Bots was there.
fn next(
    hako: Outside,
    claude_code: impl Fn(&dyn Fn(u64, u64)) -> Result<Got, No> + Send + Sync + 'static,
) -> Outside {
    let mut what = None;
    let given = hako.talks.hand_on(|given, pipes| {
        assert!(pipes.is_none());
        what = Some(given);
        Ok(())
    });
    given.unwrap();
    let Outside { folder, bot, .. } = hako;
    let hako = opened(folder, bot, claude_code);
    hako.talks.take_over(Taken {
        what: what.unwrap(),
        pipes: None,
        is_old: false,
    });
    hako
}

/// The next Hako takes over while the one there is still gets Claude Code. That one has it go
/// on with what was said, and a worker that broke off waits for the user as before.
#[test]
fn the_next_hako_starts_what_was_about_to_start() {
    let (hako, hear) = with_worker();
    let (bot, id) = (hako.bot.id.clone(), worker_of(&hako));
    hako.runs(&hear, &id, "running");
    let mut worker = worker(1, "ログイン");
    worker.working = true;
    hako.happens(&hear, Event::Workers(vec![worker]));
    let Outside { talks, folder, .. } = hako;
    drop(talks);
    let is = Bots::new(folder.path()).all().unwrap().unwrap().remove(0);
    let hako = opened(folder, is, |_| {
        thread::sleep(LIMIT);
        Err(No::Off)
    });
    hako.talks.read_all().unwrap();
    assert_eq!(hako.state_of(&id), stopped());
    hako.talks.say(&bot, &["a".into()], false).unwrap();
    assert_eq!(hako.state_of(&bot), State::Preparing);

    // The first of them does not even get to read the conversations.
    let hako = next(hako, |_| {
        thread::sleep(LIMIT);
        Err(No::Off)
    });
    let hako = next(hako, |_| Ok(Got::at("/claude")));
    hako.asked_until(&bot);
    assert_eq!(hako.state_of(&id), stopped());
}

/// An update does not wait for the user to try again, and they can do that in the next Hako.
#[test]
fn the_next_hako_has_the_first_text_when_there_was_no_claude_code() {
    let hako = outside(&[], Err("offline".into()));
    let id = hako.bot.id.clone();
    hako.open();
    let failed = State::Failed(Trouble::no_claude_code());
    while hako.told() != Told::Now(failed.clone()) {}
    assert!(hako.say("やあ"));
    while hako.told() != Told::Now(failed.clone()) {}
    assert!(!hako.talks.is_any_busy());

    let hako = next(hako, |_| Ok(Got::at("/claude")));
    assert_eq!(hako.state_of(&id), failed);
    hako.open();
    let Told::Opened { items, queue, .. } = hako.told() else {
        panic!();
    };
    assert_eq!((texts(&items), queue), (vec!["やあ"], Vec::new()));
    hako.asks_nothing();
    hako.talks.go_on(&id).unwrap();
    hako.start();
    assert_eq!(hako.sent().1, "やあ");
}

/// The window opens with it again.
#[test]
fn the_next_hako_has_the_worker_whose_conversation_was_open() {
    let (hako, _) = with_worker();
    let (bot, id) = (hako.bot.id.clone(), worker_of(&hako));
    let hako = again(hako);
    hako.talks.open(&id).unwrap();
    assert_eq!(hako.talks.shown().as_ref(), Some(&id));

    let hako = next(hako, |_| Err(No::Off));
    assert_eq!(hako.talks.shown(), None, "no window is open yet");
    assert!(hako.talks.has(&id));
    assert!(hako.talks.has(&bot));
    assert!(!hako.talks.has(&format!("{bot}/w9")));
    hako.talks.open(&id).unwrap();
    assert_eq!(hako.talks.shown(), Some(id));
}

#[test]
fn what_the_user_stopped_is_not_to_go_on() {
    let hako = ready(&[]);
    let _hear = busy(&hako, &["a", "b"]);
    hako.talks.stop(&hako.bot.id).unwrap();
    assert!(hako.unfinished().is_empty());
    let hako = again(hako);
    hako.talks.read_all().unwrap();
    assert_eq!(hako.state_of(&hako.bot.id), State::Idle);
    assert!(hako.queue().is_empty() && hako.unfinished().is_empty());
    // Claude Code did not say yet that it gives this one back.
    assert_eq!(hako.draft(), Some(vec!["b".into()]));
    // Nor is there a sign that it got to the first one.
    assert_eq!(hako.talks.returned()[&hako.bot.id][0].parts, ["a".into()]);
}

#[test]
fn what_claude_code_broke_off_is_to_go_on_after_hako_ended_too() {
    let hako = ready(&[]);
    let (hear, _) = busy(&hako, &["a"]);
    hako.happens(&hear, cut_off());
    assert_eq!(hako.unfinished().len(), 1);
    let hako = again(hako);
    hako.talks.read_all().unwrap();
    assert_eq!(hako.state_of(&hako.bot.id), stopped());
    // The user saw it then.
    assert_eq!(hako.notices(), [""; 0]);
}

#[test]
fn nothing_goes_on_once_the_ai_features_were_off() {
    for is_read in [true, false] {
        let hako = ready(&[]);
        let _hear = busy(&hako, &["a", "b"]);
        let hako = again(hako);
        if is_read {
            hako.talks.read_all().unwrap();
        }
        hako.talks.end_all();
        assert!(hako.unfinished().is_empty(), "{is_read}");
        let hako = again(hako);
        hako.talks.tell_of_unfinished().unwrap();
        hako.talks.read_all().unwrap();
        assert_eq!(hako.state_of(&hako.bot.id), State::Idle);
        assert!(hako.queue().is_empty());
        // Nothing says that Claude Code has either.
        assert_eq!(hako.draft(), Some(vec!["a\nb".into()]));
    }
}

/// The Hako Bots of the Hako before does not end.
#[test]
fn says_that_claude_code_did_not_start_when_hako_bots_gave_up() {
    let hako = ready(&[]);
    hako.open();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    hako.start();
    hako.say("a");
    let said = hako.sent();
    let over = Over::Itself(Why::NotAlone);
    let trouble = Trouble::not_started(over.to_string());
    hear(Said::Over(over));
    assert_eq!(hako.state_of(&hako.bot.id), State::Failed(trouble));
    hako.talks.go_on(&hako.bot.id).unwrap();
    hako.start();
    assert_eq!(hako.sent(), said);
}

#[test]
fn what_nobody_read_waits_for_the_user_once_hako_is_opened_again() {
    let hako = ready(&[]);
    let (hear, ids) = busy(&hako, &["一", "二", "三", "四", "五"]);
    hako.line(&hear, &began(&ids[1]));
    hako.line(&hear, &began(&ids[2]));
    // The second was read at once with the first, and the third between two steps. The
    // fourth is in what Claude Code keeps, and the last one is not.
    hako.line(&hear, &began(&ids[3]));
    let lines = [
        format!(
            r#"{{"type":"user","uuid":"{}","mergedSendUuids":["{}"],"timestamp":"2026-12-24T00:00:00Z","origin":{{"kind":"human"}},"message":{{"content":"一\n二"}}}}"#,
            ids[1], ids[0]
        ),
        format!(
            r#"{{"type":"attachment","uuid":"x","timestamp":"2026-12-24T00:00:00Z","attachment":{{"type":"queued_command","commandMode":"prompt","source_uuid":"{}","prompt":"三"}}}}"#,
            ids[2]
        ),
    ];
    hako.log("s", &(lines.join("\n") + "\n"));

    let hako = again(hako);
    hako.open();
    assert_eq!(hako.queue(), ["四", "五"]);
    hako.asks_nothing();
    hako.talks.go_on(&hako.bot.id).unwrap();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    hako.start();
    let said = [hako.sent(), hako.sent()];
    assert_eq!(said[0], (ids[3].clone(), "四".into()));
    assert_eq!(said[1], (ids[4].clone(), "五".into()));
    hako.asks_nothing();

    // The answer to both ended.
    hako.state(&hear, "running", "s");
    hako.line(&hear, &began(&ids[3]));
    hako.line(&hear, &began(&ids[4]));
    assert!(hako.drafts().exists());
    hako.line(
        &hear,
        r#"{"type":"result","terminal_reason":"completed","num_turns":1}"#,
    );
    hako.state(&hear, "idle", "s");
    assert!(!hako.drafts().exists());
}

#[test]
fn what_a_worker_did_not_read_waits_too() {
    let (hako, hear) = with_worker();
    let id = worker_of(&hako);
    let say = |hako: &Outside, text: &str| hako.talks.say(&id, &[text.into()], false).unwrap();
    hako.talks.open(&id).unwrap();
    hako.runs(&hear, &id, "running");
    assert!(say(&hako, "読んだ") && say(&hako, "まだ"));
    let of_worker = |hako: &Outside| {
        let all = hako.talks.lock();
        all.talks[&id].waiting.queue().to_vec()
    };
    let read = of_worker(&hako).remove(0).id;
    let line = format!(
        r#"{{"type":"user","uuid":"{read}","timestamp":"2026-12-24T00:00:00Z","origin":{{"kind":"human"}},"message":{{"content":"読んだ"}}}}"#
    );
    hako.log("s1", &(line + "\n"));
    let hako = again(hako);
    hako.talks.read_all().unwrap();
    let left = of_worker(&hako);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].parts, ["まだ".into()]);

    // Its Bot is done with it, and nobody is there to read it.
    let change = |bot: &mut Bot| bot.workers[0].stopped = true;
    hako.bots.change(&hako.bot.id, change).unwrap();
    let hako = again(hako);
    hako.talks.read_all().unwrap();
    assert_eq!(hako.talks.returned()[&id][0].parts, ["まだ".into()]);
    assert!(hako.unfinished().is_empty());
}

#[test]
fn what_is_in_the_box_is_there_when_hako_is_opened_again() {
    let hako = ready(&[]);
    hako.open();
    let id = hako.bot.id.clone();
    let attach = || {
        let image = Some(png(30, 20));
        let found = Found { path: None, image };
        hako.talks.attach(found).unwrap().unwrap()
    };
    let (kept, sent, gone) = (attach(), attach(), attach());
    let id_of = |part: &Part| match part {
        Part::Image(image) => image.id.clone(),
        _ => panic!(),
    };
    let (kept_id, gone_id) = (id_of(&kept), id_of(&gone));
    let file = Part::File(said::File { path: "/a".into() });
    let draft = vec!["書きかけ".into(), kept, file];
    hako.talks.write_draft(&id, vec!["前".into()], None);
    hako.talks.write_draft(&id, draft.clone(), None);
    let parts = [sent];
    hako.talks.say(&id, &parts, false).unwrap();
    // As it quits, before the typing paused.
    hako.talks.write_drafts();

    let hako = again(hako);
    assert_eq!(hako.draft(), Some(draft));
    assert!(hako.talks.picture(&kept_id).is_some());
    assert!(hako.talks.picture(&gone_id).is_none());
    hako.open();
    hako.talks.go_on(&id).unwrap();
    hako.start();
    let Ask::Send { line } = hako.asked() else {
        panic!();
    };
    assert!(line.contains("image/png"));
}

#[test]
fn writes_what_is_typed_once_that_pauses() {
    let hako = ready(&[]);
    hako.open();
    hako.talks.write_draft(&hako.bot.id, vec!["a".into()], None);
    assert!(!hako.drafts().exists());
    crate::testing::wait("it is written", || hako.drafts().exists());
    hako.talks.write_draft(&hako.bot.id, Vec::new(), None);
    crate::testing::wait("it is gone", || !hako.drafts().exists());
}

#[test]
fn has_in_the_box_what_was_sent_or_given_back_only_once() {
    let hako = ready(&[]);
    let id = hako.bot.id.clone();
    let _hear = busy(&hako, &["a"]);
    // The page did not say yet that the box is empty.
    hako.talks.write_draft(&id, vec!["b".into()], None);
    hako.say("b");
    assert_eq!(hako.draft(), None);
    let queued = hako.talks.lock().talks[&id].waiting.queue()[0].id.clone();
    hako.talks.write_draft(&id, vec!["b".into()], None);
    hako.talks.write_drafts();
    let hako = again(hako);
    assert_eq!(hako.draft(), None);

    // One that was given back, and is not in the box yet.
    hako.open();
    hako.talks.write_draft(&id, vec!["c".into()], None);
    hako.talks.take_out(&id, &queued, true).unwrap();
    let hako = again(hako);
    assert_eq!(hako.draft(), Some(vec!["b\nc".into()]));
    hako.open();
    assert_eq!(hako.queue(), ["a"]);
    let first = hako.talks.lock().talks[&id].waiting.queue()[0].id.clone();
    hako.talks.take_out(&id, &first, true).unwrap();
    // It is, now.
    hako.talks.write_draft(&id, vec!["a\nb\nc".into()], Some(1));
    let hako = again(hako);
    assert_eq!(hako.draft(), Some(vec!["a\nb\nc".into()]));
    hako.open();
    assert!(hako.queue().is_empty());
}

#[test]
fn what_was_written_goes_with_the_bot() {
    let hako = ready(&[]);
    hako.open();
    let id = hako.bot.id.clone();
    hako.talks.write_draft(&id, vec!["a".into()], None);
    hako.talks.write_drafts();
    assert!(hako.drafts().exists());
    let hako = again(hako);
    hako.talks.delete(&id).unwrap();
    // The page can say so as the Bot goes.
    hako.talks.write_draft(&id, vec!["b".into()], None);
    hako.talks.write_drafts();
    assert!(!hako.drafts().exists() && hako.draft().is_none());
}

#[test]
fn a_bot_can_be_used_when_what_was_written_cannot_be_read() {
    let hako = ready(&[]);
    fs::create_dir(hako.folder.join("drafts")).unwrap();
    fs::write(hako.drafts(), "{\"typed").unwrap();
    let hako = again(hako);
    hako.open();
    hako.start();
    assert!(hako.say("a"));
    assert_eq!(hako.sent().1, "a");
    let hako = again(hako);
    hako.open();
    assert_eq!(hako.queue(), ["a"]);
    let left: BTreeMap<_, _> = hako.bots.all().unwrap().unwrap().remove(0).unfinished;
    assert_eq!(left.into_values().collect::<Vec<_>>(), [true]);
}
