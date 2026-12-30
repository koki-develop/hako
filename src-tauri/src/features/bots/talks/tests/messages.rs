//! What Hako does for what the Bots have for each other. Who gets what is up to Hako Bots.

use hako_runner::messages::{Awaited, Names, OfBots, ToBot};
use hako_runner::reports::{self, Kind, OfBot};

use super::*;

/// The Bot runs, and there is another one.
fn two() -> (Outside, Hear, Bot) {
    let hako = ready(&["s"]);
    hako.log("s", "");
    let other = hako.bots.make("レビュー", 1, "").unwrap();
    hako.talks.read_all().unwrap();
    hako.open();
    hako.start();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    drop(hako.talks.lock());
    while hako.told.try_recv().is_ok() {}
    (hako, hear, other)
}

fn with_bots(awaits: &[&str], next: bool) -> Event {
    let awaited = |request: &&str| Awaited {
        request: (*request).into(),
        since: 5,
    };
    let awaits = awaits.iter().map(awaited).collect();
    Event::WithBots { awaits, next }
}

impl Outside {
    /// Whether the Bot can have something for the one with this ID.
    fn may_message(&self, hear: &Hear, bot: &str, reply: bool) -> Result<Names, String> {
        let to = ToBot {
            bot: bot.into(),
            reply,
        };
        hear(Said::Message(Message {
            conversation: self.bot.id.clone(),
            what: What::Asks {
                question: "q".into(),
                what: OfBots::Message(to),
            },
        }));
        let Ask::MayMessage { question, names } = self.asked() else {
            panic!();
        };
        assert_eq!(question, "q");
        names
    }

    /// What Hako Bots is asked for next, and for whom.
    fn asked_for(&self) -> (String, Ask) {
        loop {
            let request = self.asked.recv_timeout(LIMIT).unwrap();
            if !matches!(request.ask, Ask::Forget { .. }) {
                return (request.conversation, request.ask);
            }
        }
    }
}

#[test]
fn says_who_the_bots_are_and_why_one_cannot_be_reached() {
    let (hako, hear, other) = two();
    let names = Names {
        from: "Hako".into(),
        to: "レビュー".into(),
    };
    assert_eq!(hako.may_message(&hear, &other.id, false), Ok(names.clone()));
    for gone in ["none", "../bots", "レビュー"] {
        let why = hako.may_message(&hear, gone, false).unwrap_err();
        assert!(why.contains("no Bot with this ID"), "{why}");
    }

    // The user is to have it go on first. A reply waits for that.
    let of = |failure| hako.talks.lock().talks.get_mut(&other.id).unwrap().failure = failure;
    of(Some(Trouble::stopped()));
    let why = hako.may_message(&hear, &other.id, false).unwrap_err();
    assert!(why.contains("Nothing was sent"), "{why}");
    assert_eq!(hako.may_message(&hear, &other.id, true), Ok(names.clone()));
    of(None);

    // Nothing is known of one that nobody opened yet.
    hako.talks.lock().talks.remove(&other.id);
    hako.talks.lock().list.remove(&other.id);
    assert_eq!(hako.may_message(&hear, &other.id, false), Ok(names));
    assert!(hako.talks.lock().talks.contains_key(&other.id));
}

#[test]
fn starts_a_bot_for_what_others_have_for_it() {
    let (hako, hear, other) = two();
    hako.happens_in(&other.id, &hear, with_bots(&[], false));
    hako.asks_nothing();
    hako.happens_in(&other.id, &hear, with_bots(&[], true));
    let (id, ask) = hako.asked_for();
    assert!(id == other.id && matches!(ask, Ask::Start(_)), "{ask:?}");
    // It has that now.
    hako.happens_in(&other.id, &hear, with_bots(&[], false));
    hako.happens_in(&other.id, &hear, ENDED);
    hako.asks_nothing();

    // It ended before it got to the next one.
    hako.happens(&hear, with_bots(&[], true));
    hako.asks_nothing();
    hako.happens(&hear, ENDED);
    assert!(matches!(hako.asked_for(), (id, Ask::Start(_)) if id == hako.bot.id));
}

#[test]
fn says_that_a_bot_is_not_reached_once_something_keeps_it_from_starting() {
    let (hako, hear, other) = two();
    hako.happens_in(&other.id, &hear, with_bots(&[], true));
    assert!(matches!(hako.asked_for(), (_, Ask::Start(_))));
    let not = NotStarted::Other("a".into());
    hako.happens_in(&other.id, &hear, Event::NotStarted(not));
    assert_eq!(hako.asked_for(), (other.id.clone(), Ask::NotReached));
    hako.happens_in(&other.id, &hear, with_bots(&[], false));
    hako.asks_nothing();
}

#[test]
fn says_what_a_bot_waits_for_until_hako_bots_is_gone() {
    let (hako, hear, _) = two();
    hako.happens(&hear, with_bots(&["r1"], false));
    let is = Told::Awaits(vec![Awaited {
        request: "r1".into(),
        since: 5,
    }]);
    // It does nothing itself.
    let mut told = Vec::new();
    while told.len() < 2 {
        match hako.told.recv_timeout(LIMIT).unwrap() {
            Told::Row(row) => assert!(row.awaits && !row.at_work && !row.unread),
            other => assert_eq!(other, is),
        }
        told.push(());
    }
    hako.open();
    assert!(matches!(hako.told(), Told::Opened { awaits, .. } if awaits.len() == 1));

    hear(Said::Over(Over::UnknownMessage));
    while hako.told() != Told::Awaits(vec![]) {}
    assert!(!hako.talks.rows().unwrap()[0].awaits);
}

/// The one that asked tells the user what comes of it.
#[test]
fn says_nothing_new_of_a_bot_that_did_something_for_another_one() {
    let (hako, hear, other) = two();
    hako.happens_in(&other.id, &hear, with_bots(&[], true));
    assert!(matches!(hako.asked_for(), (_, Ask::Start(_))));
    hako.happens_in(&other.id, &hear, with_bots(&[], false));
    let of = OfBot {
        bot: hako.bot.id.clone(),
        name: "Hako".into(),
        kind: Kind::Request,
        request: "r1".into(),
    };
    let text = reports::of_bot(&of, &[], "見て");
    let line = |line: String| hako.happens_in(&other.id, &hear, Event::Output { line });
    let state = |state: &str| {
        line(format!(
            r#"{{"type":"system","subtype":"session_state_changed","state":"{state}","session_id":"t"}}"#
        ));
    };
    state("running");
    let id = "1".into();
    hako.happens_in(&other.id, &hear, Event::Said { id, text });
    line(began("1"));
    line(answer("a", "見ました"));
    state("idle");
    let row = loop {
        let row = hako.row();
        if row.id == other.id && row.says == "見ました" && !row.at_work {
            break row;
        }
    };
    assert!(!row.unread);
    assert!(hako.notified.try_recv().is_err());

    // What the user asked for is.
    let user = json!({"type": "user", "uuid": "u", "timestamp": "t",
        "origin": {"kind": "human"}, "message": {"content": "どう？"}});
    line(user.to_string());
    state("running");
    line(answer("b", "いいです"));
    state("idle");
    while !hako.row().unread {}
}

#[test]
fn hako_is_busy_while_a_message_waits_for_whether_it_can_be_sent() {
    let (hako, hear, other) = two();
    hako.happens(&hear, ENDED);
    assert!(!hako.talks.is_any_busy());
    hako.talks.lock().checking = 1;
    assert!(hako.talks.is_any_busy());
    // The next Hako waits for it.
    let talks = hako.talks.clone();
    let hands_on = thread::spawn(move || talks.hand_on(|_, _| Err("no".into())));
    thread::sleep(Duration::from_millis(50));
    assert!(!hands_on.is_finished());
    hako.talks.lock().checking = 0;
    hako.talks.0.stopped.notify_all();
    // It gets to give all of it, and that is what fails here.
    let handed = hands_on.join().unwrap();
    assert!(!handed.unwrap_err().contains("being"));
    let _ = hako.may_message(&hear, &other.id, false);
    assert_eq!(hako.talks.lock().checking, 0);
}

/// It can take long to read a conversation, in which the other one can be deleted.
#[test]
fn does_not_say_that_a_bot_can_be_messaged_that_is_being_deleted() {
    let (hako, hear, other) = two();
    let talks = hako.talks.clone();
    let id = other.id.clone();
    thread::scope(|scope| {
        let deletes = scope.spawn(move || talks.delete(&id));
        while !matches!(hako.asked_for(), (_, Ask::Stop)) {}
        assert!(hako.may_message(&hear, &other.id, true).is_err());
        hear(Said::Message(Message {
            conversation: other.id.clone(),
            what: What::NotRunning,
        }));
        deletes.join().unwrap().unwrap();
    });
}

/// It does not go on when the reply is there.
#[test]
fn a_bot_that_broke_off_waits_for_no_reply() {
    let (hako, hear, _) = two();
    hako.happens(&hear, with_bots(&["r1"], false));
    while !hako.row().awaits {}
    let failed = Some(Trouble::stopped());
    let id = hako.bot.id.clone();
    hako.talks.lock().talks.get_mut(&id).unwrap().failure = failed;
    // Hako Bots says so again whenever something changes.
    hako.happens(&hear, with_bots(&["r1", "r2"], false));
    while hako.row().awaits {}
}

/// What it knows of who waits for whom would end with it.
#[test]
fn keeps_the_hako_bots_of_the_hako_before_while_a_bot_waits_for_another_one() {
    let (hako, hear, other) = two();
    hako.happens_in(&other.id, &hear, with_bots(&["r1"], false));
    hako.talks.lock().is_old = true;
    let has = || hako.talks.lock().hako_bots.is_some();
    hako.talks.renew();
    assert!(has());
    hako.happens_in(&other.id, &hear, with_bots(&[], false));
    hako.talks.renew();
    assert!(!has());
}
