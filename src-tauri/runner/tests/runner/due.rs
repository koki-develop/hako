//! What a Bot is to begin with as its time came, which Hako says again and again. The Bots are
//! the fake ones of `between.rs`.

use hako_runner::messages::{Ask, Due, Event, What};
use serde_json::Value;

use crate::between::{Bots, USED_UP};
use crate::workers::line;

/// It gets the first thing that is said to it, and never begins with it.
const NEVER_BEGINS: &str = "settings; read -r line; say \"$line\"; awaits over; exit 1";

impl Bots {
    fn are_due(&self, name: &str, ids: &[&str]) {
        let due = |id: &&str| Due {
            id: (*id).into(),
            text: format!("do {id}"),
        };
        let all = ids.iter().map(due).collect();
        self.host.ask_in(name, Ask::Due(all));
    }

    /// What the Bot is told next as its time came.
    fn is_told(&self, name: &str) -> String {
        self.event("due", name, |event| {
            let line = line(event).filter(|line| line["origin"]["kind"].is_string())?;
            assert_eq!(line["origin"]["subkind"], "scheduled-trigger");
            // Else Claude Code does not take it for that.
            assert_eq!(line["isSynthetic"], Value::Null);
            let id = line["uuid"].as_str()?;
            assert_eq!(line["message"]["content"], format!("do {id}"));
            Some(id.into())
        })
    }

    /// All that it was told so as its time came.
    fn all_told(&self, name: &str) -> Vec<String> {
        let mut all = Vec::new();
        for message in self.so_far() {
            if message.conversation == name
                && let What::Happened(is) = &message.what
                && let Event::Said { id, text } = &is.event
                && text.starts_with("do ")
            {
                all.push(id.clone());
            }
        }
        all
    }
}

#[test]
fn a_bot_that_is_free_begins_at_once_and_only_once() {
    let bots = Bots::new(&["a"]);
    bots.are_due("a", &["x"]);
    assert_eq!(bots.is_told("a"), "x");
    // While it is at that, and once it is done.
    bots.are_due("a", &["x"]);
    bots.does("a", 1, "answers ok");
    bots.is_idle("a");
    bots.are_due("a", &["x"]);
    assert_eq!(bots.all_told("a"), ["x"]);

    bots.are_due("a", &["x", "y"]);
    assert_eq!(bots.is_told("a"), "y");
}

/// Also when all of it is there at once, and with two that came due at the same time.
#[test]
fn comes_one_by_one_after_all_else() {
    let bots = Bots::new(&["a", "b"]);
    bots.say("b", "mine");
    bots.event("begins", "b", |event| {
        line(event).filter(|line| line["state"] == "running")
    });
    bots.are_due("b", &["x", "y"]);
    assert_eq!(bots.state("b"), (vec![], true));
    bots.say("a", "go");
    bots.does("a", 1, "tells b look; answers ok");
    bots.result("a");
    bots.say("b", "more");
    assert_eq!(bots.all_told("b"), [""; 0]);

    bots.does("b", 1, "answers ok");
    bots.does("b", 2, "answers ok");
    assert_eq!(bots.hears("b").2, "look");
    assert_eq!(bots.all_told("b"), [""; 0]);
    bots.does("b", 3, "answers ok");
    assert_eq!(bots.is_told("b"), "x");
    assert_eq!(bots.all_told("b"), ["x"]);
    bots.does("b", 4, "answers ok");
    assert_eq!(bots.is_told("b"), "y");
    assert_eq!(bots.state("b"), (vec![], false));
}

#[test]
fn hako_can_take_it_back_or_have_another_one_until_the_bot_gets_it() {
    let bots = Bots::new(&["a"]);
    bots.say("a", "mine");
    bots.are_due("a", &["x", "y"]);
    bots.are_due("a", &["z"]);
    bots.does("a", 1, "answers ok");
    assert_eq!(bots.is_told("a"), "z");
    bots.are_due("a", &["z", "w"]);
    bots.are_due("a", &[]);
    bots.is_heard();
    bots.does("a", 2, "answers ok");
    bots.is_idle("a");
    bots.is_idle("a");
    assert_eq!(bots.all_told("a"), ["z"]);
}

#[test]
fn is_there_again_when_claude_code_ended_before_it_got_to_it() {
    let bots = Bots::new(&[]);
    for name in ["a", "b"] {
        bots.start_with(name, NEVER_BEGINS);
        bots.are_due(name, &["x"]);
        assert_eq!(bots.is_told(name), "x");
        if name == "b" {
            // Unless Hako took it back.
            bots.are_due(name, &[]);
            bots.is_heard();
        }
        bots.host.write(&format!("{name}/over"), "");
        bots.ended(name);
        bots.start(name);
    }
    assert_eq!(bots.is_told("a"), "x");
    bots.say("b", "go on");
    bots.does("b", 1, "answers ok");
    bots.is_idle("b");
    assert_eq!(bots.all_told("b"), ["x"]);
}

/// It was at it, which goes on as anything else does.
#[test]
fn does_not_come_again_when_claude_code_ended_in_the_middle_of_it() {
    let bots = Bots::new(&["a"]);
    bots.are_due("a", &["x"]);
    bots.does("a", 1, "exit 1");
    bots.ended("a");
    bots.start("a");
    bots.say("a", "go on");
    bots.does("a", 2, "answers ok");
    bots.is_idle("a");
    assert_eq!(bots.all_told("a"), ["x"]);
}

#[test]
fn waits_until_the_bot_can_be_started() {
    let bots = Bots::new(&[]);
    bots.are_due("a", &["x"]);
    assert_eq!(bots.state("a"), (vec![], true));
    // The user is to see to something first.
    bots.host.ask_in("a", Ask::NotReached);
    assert_eq!(bots.state("a"), (vec![], false));
    bots.start("a");
    assert_eq!(bots.is_told("a"), "x");
}

#[test]
fn does_not_come_again_when_the_user_stopped_it_before_the_bot_began() {
    let bots = Bots::new(&[]);
    let drops = r#"settings; read -r line; id=${line#*'"uuid":"'}; id=${id%%'"'*}
        lifecycle "$id" cancelled; state idle; stay"#;
    bots.start_with("a", drops);
    bots.are_due("a", &["x"]);
    bots.is_idle("a");
    assert!(bots.state("a").1);
    assert!(!bots.state("a").1);
    assert_eq!(bots.all_told("a"), ["x"]);
}

/// Nobody says anything for days, and what the Bots sent for the time before does not count.
#[test]
fn has_messages_again_for_each_time() {
    let bots = Bots::new(&["a", "b"]);
    let ten = "for i in 1 2 3 4 5 6 7 8 9 10; do tells b $i; done; tells b more; answers ok";
    bots.say("a", "go");
    let sends_ten = |time| {
        bots.does("a", time, ten);
        for _ in 0..10 {
            assert!(!bots.result_text("a").1);
        }
        assert!(bots.result_text("a").1);
    };
    sends_ten(1);
    for (time, id) in [(2, "x"), (3, "y")] {
        bots.are_due("a", &[id]);
        assert_eq!(bots.is_told("a"), id);
        sends_ten(time);
    }
}

/// It can be over by the next time, and nobody has to say anything for that.
#[test]
fn hears_what_comes_of_it_also_when_the_plan_was_used_up_the_time_before() {
    let bots = Bots::new(&["a", "b"]);
    bots.are_due("a", &["x"]);
    bots.does("a", 1, USED_UP);
    bots.is_idle("a");
    bots.are_due("a", &["y"]);
    bots.does("a", 2, "tells b look; answers ok");
    bots.hears("b");
    bots.does("b", 1, "replies seen; answers ok");
    assert_eq!(bots.hears("a").2, "seen");
}
