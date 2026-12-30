//! What Hako does at set times. When each one is due is tested in `schedules.rs` of the
//! Bots, and who gets it when in Hako Bots.

use hako_runner::messages::{ChangedSchedule, Due, NewSchedule, OfBots, OneSchedule, When};
use serde_json::Value;

use super::*;
use crate::features::bots::conversation::Put;
use crate::features::bots::schedules::{Clock, Schedule};

const MINUTE: i64 = 60_000;
const SESSION: &str = "6a1f0c52-3c0f-4c51-9d0a-0f1d2c3b4a50";

type Done = Result<String, String>;

fn every(minutes: u32) -> When {
    When::Interval { minutes }
}

/// This many minutes from now.
fn once(minutes: i64) -> When {
    let clock = Clock::now();
    let at = clock.written(clock.now + minutes * MINUTE);
    let (date, time) = at.split_once('T').unwrap();
    When::Once {
        date: date.into(),
        time: time.into(),
    }
}

fn new(name: &str, prompt: &str, when: When) -> OfBots {
    OfBots::CreateSchedule(NewSchedule {
        name: name.into(),
        prompt: prompt.into(),
        when,
    })
}

fn changed(schedule: &str) -> ChangedSchedule {
    ChangedSchedule {
        schedule: schedule.into(),
        name: None,
        prompt: None,
        when: None,
    }
}

/// The Bot has these, and nothing runs. It said nothing yet.
fn has(schedules: &[(&str, When)]) -> Outside {
    let hako = ready(&[SESSION]);
    hako.log(SESSION, "");
    let now = Clock::now().now;
    let schedules = schedules.iter().map(|(id, when)| Schedule {
        id: (*id).into(),
        name: format!("{id} の"),
        prompt: format!("{id} をして"),
        when: when.clone(),
        paused: false,
        since: now,
        due: None,
    });
    let schedules = schedules.collect();
    let id = &hako.bot.id;
    let kept = hako.talks.change_schedules(id, |all| *all = schedules);
    kept.unwrap();
    hako
}

fn is_start(ask: &Ask) -> bool {
    matches!(ask, Ask::Start(_))
}

impl Outside {
    /// The clock is as many minutes later.
    pub(super) fn after(&self, minutes: i64) -> bool {
        let mut clock = Clock::now();
        clock.now += minutes * MINUTE;
        self.talks.look_at(&clock)
    }

    pub(super) fn due(&self) -> Vec<Due> {
        match self.asked() {
            Ask::Due(due) => due,
            other => panic!("{other:?}"),
        }
    }

    /// Hako Bots has it run for what is due, and it has that now.
    pub(super) fn begins(&self) -> (Hear, Vec<Due>) {
        self.start();
        let due = self.due();
        (self.hears.recv_timeout(LIMIT).unwrap(), due)
    }

    fn kept(&self) -> Vec<Schedule> {
        self.bots.all().unwrap().unwrap().remove(0).schedules
    }

    /// The ones that are kept as due, by the IDs that they are said with.
    fn is_kept(&self) -> Vec<String> {
        let kept = self.kept().into_iter().filter_map(|schedule| schedule.due);
        kept.map(|due| due.id).collect()
    }

    /// What the Bot is told, what is for Hako, and what is due from then on if that was said.
    fn wants_of(&self, hear: &Hear, what: OfBots) -> (Done, Option<Value>, Option<Vec<Due>>) {
        hear(Said::Message(Message {
            conversation: self.bot.id.clone(),
            what: What::Asks {
                question: "q".into(),
                what,
            },
        }));
        let mut due = None;
        loop {
            match self.asked() {
                Ask::Due(now) => due = Some(now),
                Ask::Answer { done, meta, .. } => {
                    let meta = meta.map(|meta| meta.to_string().parse().unwrap());
                    return (done, meta, due);
                }
                other => panic!("{other:?}"),
            }
        }
    }

    /// Hako ends, and is opened again with what it kept.
    pub(super) fn opened_again(self) -> Outside {
        drop(self.talks);
        opened(self.folder, self.bot, |_| Ok(Got::at("/claude")))
    }
}

fn dropped(id: &str) -> String {
    format!(r#"{{"type":"command_lifecycle","command_uuid":"{id}","state":"cancelled"}}"#)
}

#[test]
fn starts_a_bot_when_one_of_its_times_comes_and_is_done_once_it_began() {
    let hako = has(&[("a", every(10))]);
    assert!(hako.after(9));
    hako.asks_nothing();
    assert!(hako.is_kept().is_empty());

    hako.after(10);
    let (hear, due) = hako.begins();
    let ids: Vec<_> = due.iter().map(|due| due.id.clone()).collect();
    assert_eq!(hako.is_kept(), ids);
    assert!(due[0].text.contains("a の") && due[0].text.contains("a をして"));

    // Hako Bots is told again, as it can be another one, and knows it by the ID.
    hako.after(11);
    assert_eq!(hako.due(), due);
    hako.line(&hear, &began(&ids[0]));
    assert_eq!(hako.due(), []);
    assert!(hako.is_kept().is_empty());
    hako.after(12);
    hako.asks_nothing();
    hako.after(20);
    assert_ne!(hako.due()[0].id, ids[0]);
}

#[test]
fn a_single_one_is_gone_once_the_bot_began() {
    let hako = has(&[("a", once(5)), ("b", every(600))]);
    hako.after(6);
    let (hear, due) = hako.begins();
    assert_eq!(hako.kept().len(), 2);
    hako.line(&hear, &began(&due[0].id));
    hako.due();
    let kept = hako.kept();
    assert_eq!((kept.len(), kept[0].id.as_str()), (1, "b"));
}

/// The user stopped the Bot before that.
#[test]
fn is_done_as_well_when_it_is_not_to_be_begun() {
    let hako = has(&[("a", every(10))]);
    hako.after(10);
    let (hear, due) = hako.begins();
    hako.line(&hear, &dropped(&due[0].id));
    assert_eq!(hako.due(), []);
    assert!(hako.is_kept().is_empty());
}

#[test]
fn says_all_that_is_due_and_the_oldest_first() {
    let hako = has(&[("a", every(20)), ("b", every(15)), ("c", every(60))]);
    hako.after(25);
    let (_, due) = hako.begins();
    let texts: Vec<_> = due.iter().map(|due| due.text.contains("b の")).collect();
    assert_eq!(texts, [true, false]);
}

#[test]
fn has_only_the_last_time_of_one_that_the_bot_did_not_get_to() {
    let hako = has(&[("a", every(10))]);
    hako.after(10);
    let (_, first) = hako.begins();
    hako.after(20);
    let second = hako.due();
    assert!(second.len() == 1 && second[0].id != first[0].id);
}

#[test]
fn does_not_lose_one_that_was_due_when_hako_ended() {
    let hako = has(&[("a", every(10))]);
    hako.after(10);
    let (_, due) = hako.begins();
    let hako = hako.opened_again();
    hako.after(11);
    assert_eq!(hako.begins().1, due);
}

/// Hako ended before it kept that, and the conversation has it.
#[test]
fn does_not_say_again_what_the_conversation_has() {
    let hako = has(&[("a", every(10))]);
    hako.after(10);
    let (_, due) = hako.begins();
    let line = json!({
        "type": "user",
        "uuid": due[0].id,
        "sessionId": SESSION,
        "timestamp": "2026-12-30T00:00:00Z",
        "origin": {"kind": "task-notification", "subkind": "scheduled-trigger"},
        "message": {"role": "user", "content": due[0].text},
    });
    hako.log(SESSION, &format!("{line}\n"));
    let hako = hako.opened_again();
    hako.after(11);
    assert!(hako.is_kept().is_empty());
    hako.asks_nothing();
}

#[test]
fn waits_until_the_user_has_the_bot_go_on() {
    let hako = has(&[("a", every(10))]);
    hako.after(10);
    let (hear, due) = hako.begins();
    let not = NotStarted::Other("a".into());
    hako.happens(&hear, Event::NotStarted(not));
    hako.after(11);
    assert_eq!(hako.due(), due);
    hako.asks_nothing();

    hako.talks.go_on(&hako.bot.id).unwrap();
    hako.start();
    assert_eq!(hako.due(), due);
}

/// As with what the user says to it.
#[test]
fn goes_by_what_the_bot_is_to_do_now() {
    let hako = has(&[("a", every(10))]);
    hako.open();
    hako.start();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    hako.rename(&hako.bot.id, "箱");
    hako.after(10);
    assert_eq!(hako.asked(), Ask::StopOne);
    assert_eq!(hako.due().len(), 1);
    // Hako Bots says that before the end.
    let next = Event::WithBots {
        awaits: Vec::new(),
        next: true,
    };
    hako.happens(&hear, next);
    hako.happens(&hear, ENDED);
    hako.start();
    assert_eq!(hako.due().len(), 1);
}

#[test]
fn a_paused_one_does_nothing_until_its_next_time_after_that() {
    let hako = has(&[("a", every(10)), ("b", once(5))]);
    let id = &hako.bot.id;
    hako.after(10);
    assert_eq!(hako.begins().1.len(), 2);
    let pause = |which, paused| {
        hako.talks.pause_schedule(id, which, paused).unwrap();
        hako.due().len()
    };
    assert_eq!(pause("a", true), 1);
    assert_eq!(pause("b", true), 0);
    assert!(!hako.after(100));
    hako.asks_nothing();

    // What came by then is not made up for, but a single one is yet to be done.
    assert_eq!((pause("a", false), pause("b", false)), (0, 0));
    hako.after(9);
    let due = hako.due();
    assert!(due.len() == 1 && due[0].text.contains("b の"));
    // As it is already.
    assert_eq!(pause("b", false), 1);
}

#[test]
fn says_what_the_user_sees_of_them_when_that_changes() {
    let hako = has(&[]);
    let id = &hako.bot.id;
    let told = || loop {
        if let Told::Schedules(rows) = hako.told.recv_timeout(LIMIT).unwrap() {
            return json!(rows);
        }
    };
    let made = Schedule {
        id: "s1".into(),
        name: "朝".into(),
        prompt: "見て".into(),
        when: When::Daily {
            time: "09:00".into(),
        },
        paused: false,
        since: 0,
        due: None,
    };
    let change = |change: &dyn Fn(&mut Vec<Schedule>)| {
        hako.talks.change_schedules(id, change).unwrap();
    };
    change(&|all| all.push(made.clone()));
    let row = |paused| json!([{"id": "s1", "name": "朝", "when": "毎日 9:00", "prompt": "見て", "paused": paused}]);
    assert_eq!(told(), row(false));
    assert_eq!(
        json!(hako.talks.setup(id).unwrap())["schedules"],
        row(false)
    );
    // That it is due shows nowhere.
    change(&|all| all[0].since = 1);
    hako.talks.pause_schedule(id, "s1", true).unwrap();
    assert_eq!(told(), row(true));
    hako.talks.remove_schedule(id, "none").unwrap();
    hako.talks.remove_schedule(id, "s1").unwrap();
    assert_eq!(told(), json!([]));
    assert!(hako.talks.schedule_rows(None).is_empty());
}

#[test]
fn a_bot_that_is_deleted_does_nothing_any_more() {
    let hako = has(&[("a", every(10))]);
    hako.talks.delete(&hako.bot.id).unwrap();
    assert!(!hako.after(10));
    hako.asks_nothing();
}

#[test]
fn a_bot_that_could_not_be_deleted_goes_on() {
    let hako = has(&[("a", every(10))]);
    fs::create_dir_all(hako.folder.join("trash/a")).unwrap();
    assert!(hako.talks.delete(&hako.bot.id).is_err());
    assert!(hako.after(10));
    hako.start();
}

#[test]
fn a_bot_has_schedules_of_its_own() {
    let hako = has(&[]);
    hako.open();
    hako.start();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    let list = || {
        let (done, did, _) = hako.wants_of(&hear, OfBots::ListSchedules);
        assert_eq!(did, None);
        serde_json::from_str::<Value>(&done.unwrap()).unwrap()
    };
    assert_eq!(list(), json!([]));

    let (done, did, _) = hako.wants_of(&hear, new(" 朝の\nまとめ ", "まとめて", every(10)));
    let id = hako.kept()[0].id.clone();
    assert!(done.unwrap().contains(&id));
    let did = did.unwrap();
    assert_eq!(
        (&did["name"], &did["did"]),
        (&json!("朝の まとめ"), &json!(Put::Created))
    );
    let listed = list();
    let at = |of: &Value, field: &str| of[0][field].as_str().unwrap().to_string();
    assert_eq!(at(&listed, "prompt"), "まとめて");
    assert_eq!(at(&listed, "next").len(), "2026-12-30T09:00".len());
    assert_eq!(
        listed[0]["when"],
        json!({"repeat": "interval", "minutes": 10})
    );

    let (done, did, _) = hako.wants_of(&hear, OfBots::UpdateSchedule(changed(&id)));
    assert_eq!((done, did), (Ok("It is so already.".into()), None));
    let change = ChangedSchedule {
        name: Some("夜のまとめ".into()),
        when: Some(once(60)),
        ..changed(&id)
    };
    let (done, did, _) = hako.wants_of(&hear, OfBots::UpdateSchedule(change));
    assert!(done.unwrap().contains("next time"));
    assert_eq!(did.unwrap()["before"], "朝の まとめ");
    assert_eq!(hako.kept()[0].prompt, "まとめて");

    let which = || {
        OfBots::DeleteSchedule(OneSchedule {
            schedule: id.clone(),
        })
    };
    let (done, did, _) = hako.wants_of(&hear, which());
    assert_eq!(
        (done, did.unwrap()["did"].clone()),
        (Ok("Deleted.".into()), json!(Put::Deleted))
    );
    assert!(hako.kept().is_empty());
    assert!(hako.wants_of(&hear, which()).0.is_err());
}

#[test]
fn says_why_a_schedule_cannot_be_made() {
    let hako = has(&[("a", every(10))]);
    hako.open();
    hako.start();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    let of = |change| OfBots::UpdateSchedule(change);
    for (what, why) in [
        (new("\u{200b}", "a", every(1)), "name"),
        (new("a", " \n", every(1)), "prompt"),
        (new("a", "a", every(0)), "minutes"),
        (new("a", "a", once(-60)), "over"),
        (of(changed("none")), "list_schedules"),
        (
            of(ChangedSchedule {
                name: Some(String::new()),
                ..changed("a")
            }),
            "name",
        ),
        (
            of(ChangedSchedule {
                when: Some(once(-60)),
                ..changed("a")
            }),
            "over",
        ),
    ] {
        let (done, did, _) = hako.wants_of(&hear, what);
        assert!(done.unwrap_err().contains(why), "{why}");
        assert_eq!(did, None);
    }
    assert_eq!(hako.kept().len(), 1);
}

/// It was for the time that is not to be any more.
#[test]
fn does_not_do_what_was_due_before_another_time_was_set() {
    let hako = has(&[("a", every(10)), ("b", every(10))]);
    hako.after(10);
    let (hear, due) = hako.begins();
    assert_eq!(due.len(), 2);
    let change = ChangedSchedule {
        when: Some(every(30)),
        ..changed("a")
    };
    let (_, _, now) = hako.wants_of(&hear, OfBots::UpdateSchedule(change));
    assert_eq!(now.unwrap(), due[1..]);
    // Another prompt is for what is due as well.
    let change = ChangedSchedule {
        prompt: Some("別のこと".into()),
        ..changed("b")
    };
    let (_, _, now) = hako.wants_of(&hear, OfBots::UpdateSchedule(change));
    let now = now.unwrap();
    assert!(now[0].id == due[1].id && now[0].text.contains("別のこと"));
}

#[test]
fn a_time_that_comes_starts_no_other_bot() {
    let hako = has(&[("a", every(10))]);
    hako.bots.make("レビュー", 1, "").unwrap();
    hako.after(10);
    assert!(is_start(&hako.asks()));
    hako.due();
    hako.asks_nothing();
}

#[test]
fn a_deleted_one_is_not_due_any_more() {
    let hako = has(&[("a", every(10))]);
    hako.after(10);
    let (hear, _) = hako.begins();
    let which = OneSchedule {
        schedule: "a".into(),
    };
    let (_, _, due) = hako.wants_of(&hear, OfBots::DeleteSchedule(which));
    assert_eq!(due.unwrap(), []);
    assert!(!hako.after(20));
}

#[test]
fn one_that_the_user_deletes_is_not_due_any_more() {
    let hako = has(&[("a", every(10)), ("b", every(10))]);
    hako.after(10);
    let _begun = hako.begins();
    hako.talks.remove_schedule(&hako.bot.id, "a").unwrap();
    let due = hako.due();
    assert!(due.len() == 1 && due[0].text.contains("b の"));
}

/// It could come twice, as the next Hako would not know of it.
#[test]
fn hands_on_nothing_that_it_could_not_keep() {
    let hako = has(&[("a", every(10))]);
    let file = hako.folder.join(format!("bots/{}.json", hako.bot.id));
    let kept = fs::read(&file).unwrap();
    fs::write(&file, "").unwrap();
    hako.after(10);
    hako.asks_nothing();
    fs::write(&file, kept).unwrap();
    hako.after(11);
    hako.start();
    assert_eq!(hako.due().len(), 1);
}

/// It broke off in the middle of something, which the user is to have go on first.
#[test]
fn waits_with_what_broke_off() {
    let hako = has(&[("a", every(10))]);
    let (hear, _) = busy(&hako, &["やあ"]);
    hako.happens(&hear, cut_off());
    hako.after(10);
    let due = hako.due();
    assert_eq!(due.len(), 1);
    hako.asks_nothing();
    hako.talks.go_on(&hako.bot.id).unwrap();
    hako.start();
    assert_eq!(hako.due(), due);
}

/// The time after that comes as ever.
#[test]
fn is_done_also_when_the_bot_could_not_answer() {
    let hako = has(&[("a", every(10))]);
    hako.after(10);
    let (hear, due) = hako.begins();
    hako.line(&hear, &began(&due[0].id));
    hako.due();
    hako.line(&hear, SIGNED_OUT);
    hako.state(&hear, "idle", SESSION);
    hako.after(11);
    hako.asks_nothing();
    // Once the user signed in, only another Claude Code knows of it.
    hako.after(20);
    assert_eq!(hako.asked(), Ask::StopOne);
    assert_ne!(hako.due()[0].id, due[0].id);
}
