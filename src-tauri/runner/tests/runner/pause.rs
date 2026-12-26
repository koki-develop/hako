//! Hako Bots while it is paused, for another Hako to take over (`Ask::Pause`).

use std::time::Duration;

use hako_runner::app::Why;
use hako_runner::messages::{Ask, Event, Message, NO_CONVERSATION, NewBot, Numbered, OfBots, What};
use hako_runner::{Over, Paused};
use serde_json::json;

use crate::bots::call;
use crate::host::{CaughtUp, Host, LIMIT};
use crate::workers::bot;

const QUESTION: &str = r#"{"type":"control_request","request_id":"q1","request":{"subtype":"can_use_tool","input":{}}}"#;

impl Host {
    /// Gives what came until it was paused.
    fn pause(&self) -> Vec<Message> {
        self.pause_as(1)
    }

    fn pause_as(&self, number: u64) -> Vec<Message> {
        self.ask_in(NO_CONVERSATION, Ask::Pause { number });
        let mut before = Vec::new();
        loop {
            let message = self.message();
            if message.what == (What::Paused { number }) {
                assert_eq!(message.conversation, NO_CONVERSATION);
                return before;
            }
            before.push(message);
        }
    }

    fn go_on(&self) {
        self.ask_in(NO_CONVERSATION, Ask::GoOn);
    }

    /// Catches up while it is paused once there is this number, and nothing but the answers
    /// comes meanwhile.
    fn catch_up_alone(&self, after: u64, newest: u64) -> CaughtUp {
        loop {
            self.ask(Ask::CatchUp { after });
            let What::CaughtUp {
                running,
                newest: now,
                forgotten,
                kept,
                unanswered,
            } = self.next()
            else {
                panic!("it is paused");
            };
            if now >= newest {
                return CaughtUp {
                    running,
                    newest: now,
                    forgotten,
                    kept,
                    unanswered,
                };
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

fn number(what: &What) -> u64 {
    match what {
        What::Happened(numbered) => numbered.number,
        other => panic!("{other:?}"),
    }
}

/// The lines of Claude Code in these.
fn lines(events: &[Numbered]) -> Vec<&str> {
    let lines = events.iter().filter_map(|numbered| match &numbered.event {
        Event::Output { line } => Some(line.as_str()),
        _ => None,
    });
    lines.collect()
}

#[test]
fn keeps_back_what_it_says_until_it_is_to_go_on() {
    let host = Host::new();
    host.start(
        "settings; say 2; awaits go; i=3; while [ $i -le 2000 ]; do say $i; i=$((i + 1)); done
        awaits more; say 2001; stay",
    );
    host.line_with("2");
    // Twice, which is two answers to who asks and the same pause.
    for _ in 0..2 {
        assert_eq!(host.pause(), []);
        host.write("go", "");
        host.catch_up_alone(0, 2000);
    }

    host.go_on();
    host.write("more", "");
    for expected in 3..=2001 {
        let Numbered { number, event } = host.happens();
        let line = expected.to_string();
        assert_eq!((number, event), (expected, Event::Output { line }));
    }
    assert_eq!(host.catch_up_alone(2000, 2001).kept.len(), 1);
}

#[test]
fn says_all_that_came_before_it_was_paused() {
    let host = Host::new();
    host.start("settings; i=2; while [ $i -le 3000 ]; do say $i; i=$((i + 1)); done; stay");
    let mut last = 0;
    while last < 3000 {
        let before = host.pause();
        host.go_on();
        let mut numbers: Vec<_> = before.iter().map(|is| number(&is.what)).collect();
        if numbers.last() != Some(&3000) {
            numbers.push(host.happens().number);
        }
        let expected: Vec<_> = (last + 1..).take(numbers.len()).collect();
        assert_eq!(numbers, expected);
        last += numbers.len() as u64;
    }
}

#[test]
fn goes_on_without_a_word_when_it_was_not_paused() {
    let host = Host::new();
    host.go_on();
    host.start("settings; stay");
    assert_eq!(host.happens().event, Event::Started);
    host.pause();
    host.go_on();
    host.go_on();
    assert_eq!(host.catch_up_alone(0, 1).newest, 1);
}

/// What the next Hako does (`Ask::Pause`), with an answer that is written meanwhile and a
/// question that is taken back.
#[test]
fn has_the_next_one_put_it_together_without_a_gap_and_nothing_twice() {
    let host = Host::new();
    host.start(&format!(
        r#"settings
        piece() {{ say '{{"type":"stream_event","piece":"'"$1"'"}}'; }}
        whole() {{ say '{{"type":"assistant","whole":"'"$1"'"}}'; }}
        piece a1; piece a2; awaits paused; piece a3; whole a; say '{QUESTION}'; piece b1
        awaits caught; piece b2; whole b
        say '{{"type":"control_cancel_request","request_id":"q1"}}'; say last; stay"#
    ));
    host.line_with("a2");
    host.pause();
    host.write("paused", "");

    let caught = host.catch_up_alone(0, 7);
    let kept = lines(&caught.kept);
    let [a, question, b1] = kept[..] else {
        panic!("{kept:?}");
    };
    assert!(a.contains("whole") && b1.contains("b1"), "{kept:?}");
    assert_eq!(question, QUESTION);
    assert_eq!(lines(&caught.unanswered), [QUESTION]);

    host.write("caught", "");
    host.catch_up_alone(0, 11);
    host.go_on();
    let mut rest = Vec::new();
    while !lines(&rest).contains(&"last") {
        rest.push(host.happens());
    }
    // All of it, for whoever did not catch up.
    let numbers: Vec<u64> = rest.iter().map(|numbered| numbered.number).collect();
    assert_eq!(numbers, Vec::from_iter(4..=11));
    rest.retain(|numbered| numbered.number > caught.newest);
    let [b2, b, back, _] = lines(&rest)[..] else {
        panic!("{rest:?}");
    };
    assert!(b2.contains("b2") && b.contains("whole"), "{rest:?}");
    assert!(back.contains("control_cancel_request"), "{rest:?}");
}

/// It has no number, and is in no answer.
#[test]
fn asks_once_for_what_a_bot_wants_meanwhile() {
    let host = Host::new();
    let wants = call("q", "create_bot", &json!({"name": "a"}));
    let script = format!(
        r#"settings; awaits paused; say '{wants}'; say after
        read -r answer; say "{{\"told\":$answer}}"; stay"#
    );
    host.ask(Ask::Start(bot(&host, &script, Vec::new())));
    host.happens();
    host.pause();
    host.write("paused", "");
    let caught = host.catch_up_alone(0, 2);
    assert_eq!(lines(&caught.kept), ["after"]);
    assert!(caught.unanswered.is_empty());

    host.go_on();
    let What::Asks { question, what } = host.next() else {
        panic!("it wants a Bot");
    };
    let new = NewBot {
        name: "a".into(),
        instructions: None,
    };
    assert_eq!(what, OfBots::Create(new));
    host.ask(Ask::Answer {
        question,
        done: Ok("Made.".into()),
        meta: None,
    });
    host.line_with("Made.");
}

#[test]
fn does_what_it_is_asked_for_while_it_is_paused() {
    let host = Host::new();
    host.pause();
    // Nothing ran yet, which is an answer to who wants to catch up.
    host.ask(Ask::CatchUp { after: 0 });
    assert_eq!(host.next(), What::NotRunning);

    host.start("settings; read -r line; echo \"$line\" >heard; stay");
    host.say("a", "hello");
    assert!(host.written("heard").contains("hello"));
    host.ask_in("other", Ask::Stop);
    assert!(host.catch_up_alone(0, 1).running);

    host.go_on();
    assert_eq!(host.happens().event, Event::Started);
    // This one is not about catching up, and waited.
    let of_the_other = host.message();
    assert_eq!(of_the_other.conversation, "other");
    assert_eq!(of_the_other.what, What::NotRunning);
}

/// The one there was did not wait for the answer, and tries again later.
#[test]
fn tells_which_pause_an_answer_is_to() {
    let host = Host::new();
    host.ask_in(NO_CONVERSATION, Ask::Pause { number: 1 });
    host.go_on();
    host.start("settings; stay");
    assert_eq!(host.message().what, What::Paused { number: 1 });
    assert_eq!(host.happens().event, Event::Started);
    assert_eq!(host.pause_as(2), []);
}

#[test]
fn has_in_the_answer_that_one_ended_and_another_one_began() {
    let host = Host::new();
    host.start("settings; awaits go");
    assert_eq!(host.happens().event, Event::Started);
    host.pause();
    host.write("go", "");
    let caught = host.catch_up_alone(1, 2);
    assert!(!caught.running);
    assert!(matches!(
        caught.kept[..],
        [Numbered {
            number: 2,
            event: Event::Ended(_)
        }]
    ));

    host.start("settings; say again; stay");
    let caught = host.catch_up_alone(2, 4);
    assert!(caught.running);
    assert_eq!(caught.kept[0].event, Event::Started);
    assert_eq!(lines(&caught.kept), ["again"]);
    host.go_on();
    let numbers: Vec<u64> = (0..3).map(|_| host.happens().number).collect();
    assert_eq!(numbers, [2, 3, 4]);
}

#[test]
fn ends_when_hako_does_while_it_is_paused() {
    let mut host = Host::new();
    host.start("echo $$ >pid; settings; say more; stay");
    host.line_with("more");
    host.pause();
    host.close();
    assert_eq!(host.over(), Over::Itself(Why::Closed));
    let id = host.written("pid").trim().parse().unwrap();
    // SAFETY: kill reads no memory of this process.
    assert_ne!(unsafe { libc::kill(id, 0) }, 0);
}

/// Each Claude Code goes on with the next Hako, and with the one after that.
#[test]
fn goes_on_with_the_next_hako() {
    let mut host = Host::new();
    host.start("settings; awaits one; say one; awaits two; say two; stay");
    assert_eq!(host.happens().event, Event::Started);
    for name in ["one", "two"] {
        host.is_taken();
        host.write(name, "");
        host.go_on();
        host.line_with(name);
    }
    // As nobody started it here, nobody knows the status it ended with.
    host.close();
    assert_eq!(host.over(), Over::Itself(Why::Closed));
}

#[test]
fn goes_on_with_the_same_hako_when_there_is_no_next_one() {
    let mut host = Host::new();
    host.start("settings; awaits go; say went; stay");
    assert_eq!(host.happens().event, Event::Started);
    assert!(host.hand_on(LIMIT, Paused::go_on));
    host.write("go", "");
    host.line_with("went");
}

/// It is busy with something, and the pause comes too late.
#[test]
fn goes_on_with_the_same_hako_when_it_does_not_pause_in_time() {
    let mut host = Host::new();
    host.start("settings; awaits go; say went; stay");
    assert_eq!(host.happens().event, Event::Started);
    assert!(!host.hand_on(Duration::ZERO, |_| panic!("it is not paused")));
    host.write("go", "");
    loop {
        let what = host.message().what;
        let went = |line: &str| line.contains("went");
        if matches!(&what, What::Happened(Numbered { event: Event::Output { line }, .. }) if went(line))
        {
            break;
        }
    }
}
