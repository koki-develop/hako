//! Bots that say something to each other, all fake. What each does with what it is told is
//! in a file for each time, and until the test writes that, the Bot is at work.

use std::cell::RefCell;

use hako_runner::messages::{
    Ask, Awaited, Choice, Event, Message, Names, OfBots, Session, Start, What, Workers,
};
use hako_runner::reports::{self, Kind, Of, OfBot};
use serde_json::{Value, json};

use crate::host::{Host, LIMIT};
use crate::workers::line;

/// What a Bot does from its start on. In the file for each time there can be `tells`,
/// `replies` to the request that came last, and what is in `fake-claude.sh`.
const DOES: &str = r#"settings
    of_last() { printf '%s' "$line" | sed -n "s/.*$1=\\\\\"\([^\\\\]*\)\\\\\".*/\1/p"; }
    tells() { calls message_bot "{\"bot\":\"$1\",\"message\":\"$2\"${3:+,\"reply_to\":\"$3\"}}"; }
    replies() { tells "$from" "$1" "$request"; }
    while hears; do
      case "$line" in
        *'"shouldQuery":false'*) answers; continue ;;
        *'kind=\"request\"'*) request=$(of_last request); from=$(of_last '<bot id') ;;
      esac
      n=$(($(cat times 2>/dev/null || echo 0) + 1)); echo $n >times
      awaits $n; . ./$n
    done"#;

const STOPPED: &str =
    r#"result '"is_error":true,"terminal_reason":"aborted_streaming"'; state idle"#;
pub const USED_UP: &str = r#"result '"is_error":true,"api_error":"usage_limit_reached","api_error_status":429,"result":"used up"'; state idle"#;

pub struct Bots {
    pub host: Host,
    messages: RefCell<Vec<Message>>,
    /// How far it was looked, for each kind of thing.
    seen: RefCell<Vec<(String, usize)>>,
}

impl Bots {
    /// Starts these.
    pub fn new(names: &[&str]) -> Bots {
        let bots = Bots {
            host: Host::new(),
            messages: RefCell::default(),
            seen: RefCell::default(),
        };
        for name in names {
            bots.start(name);
        }
        bots
    }

    pub fn start(&self, name: &str) {
        self.start_with(name, DOES);
    }

    pub fn start_with(&self, name: &str, script: &str) {
        let start = Start {
            folder: self.host.folder().join(name),
            workers: Some(Box::new(Workers {
                arguments: Vec::new(),
                logs: self.host.folder().join("projects"),
                worktrees: self.host.folder().join("worktrees"),
                known: Vec::new(),
            })),
            session: Session::New(format!("s-{name}")),
            runs: Choice::default(),
            ..self.host.fake("")
        };
        self.host.write(&format!("{name}/claude.sh"), script);
        self.host.ask_in(name, Ask::Start(start));
    }

    pub fn does(&self, name: &str, time: usize, what: &str) {
        // The file is there at once with all that is in it.
        let to = self.host.folder().join(name);
        self.host
            .write(&format!("{name}/next"), &format!("{what}\n"));
        std::fs::rename(to.join("next"), to.join(time.to_string())).unwrap();
    }

    pub fn say(&self, name: &str, text: &str) {
        let id = format!("u-{text}");
        let line = json!({"type": "user", "message": {"role": "user", "content": text},
            "parent_tool_use_id": null, "uuid": id});
        let line = line.to_string();
        self.host.ask_in(name, Ask::Send { line });
    }

    fn next_of<T>(&self, kind: &str, is: impl Fn(&Message) -> Option<T>) -> T {
        let mut seen = self.seen.borrow_mut();
        let known = seen.iter().position(|(known, _)| known == kind);
        let known = known.unwrap_or_else(|| {
            seen.push((kind.into(), 0));
            seen.len() - 1
        });
        loop {
            let at = seen[known].1;
            if at == self.messages.borrow().len() {
                self.takes(self.host.message());
            }
            seen[known].1 += 1;
            if let Some(found) = is(&self.messages.borrow()[at]) {
                return found;
            }
        }
    }

    /// Hako says that every Bot is there, whose name is its ID in capitals.
    fn takes(&self, message: Message) {
        if let What::Asks { question, what } = &message.what
            && let OfBots::Message(to) = what
        {
            let from = message.conversation.to_uppercase();
            let to = to.bot.to_uppercase();
            let names = if to == "NOBODY" {
                Err("There is no such Bot.".into())
            } else {
                Ok(Names { from, to })
            };
            let question = question.clone();
            let ask = Ask::MayMessage { question, names };
            self.host.ask_in(&message.conversation, ask);
        }
        self.messages.borrow_mut().push(message);
    }

    pub fn event<T>(&self, kind: &str, name: &str, is: impl Fn(&Event) -> Option<T>) -> T {
        self.next_of(&format!("{kind} {name}"), |message| match &message.what {
            What::Happened(numbered) if message.conversation == name => is(&numbered.event),
            _ => None,
        })
    }

    /// What the Bot is told next by the others, and whether it is to answer.
    fn told(&self, name: &str) -> (Vec<(OfBot, String)>, bool) {
        self.event("told", name, |event| {
            let line = line(event).filter(|line| line["isSynthetic"] == true)?;
            let all = reports::read(line["message"]["content"].as_str()?).into_iter();
            let of_bots = all.filter_map(|report| match report.of {
                Of::Bot(of) => Some((of, report.text)),
                Of::Worker(..) | Of::Schedule(_) => None,
            });
            let of_bots: Vec<_> = of_bots.collect();
            (!of_bots.is_empty()).then_some((of_bots, line["shouldQuery"] != false))
        })
    }

    /// The only thing that it is told next, with who it is of and the request.
    pub fn hears(&self, name: &str) -> (String, Kind, String, String) {
        let (mut all, wakes) = self.told(name);
        assert!(wakes && all.len() == 1, "{all:?}");
        let (of, text) = all.remove(0);
        assert_eq!(of.name, of.bot.to_uppercase());
        (of.bot, of.kind, text, of.request)
    }

    /// What came of the next tool that it used.
    pub fn result(&self, name: &str) -> Value {
        self.event("result", name, |event| {
            let line = line(event).filter(|line| line["type"] == "told")?;
            Some(line["answer"]["response"]["response"]["mcp_response"]["result"].clone())
        })
    }

    pub fn result_text(&self, name: &str) -> (String, bool) {
        let result = self.result(name);
        let text = result["content"][0]["text"].as_str().unwrap();
        (text.into(), result["isError"] == true)
    }

    /// What there is between it and the others now.
    pub fn state(&self, name: &str) -> (Vec<String>, bool) {
        self.event("state", name, |event| match event {
            Event::WithBots { awaits, next } => {
                let of = |is: &Awaited| {
                    assert!(is.since > 1_700_000_000_000);
                    is.request.clone()
                };
                Some((awaits.iter().map(of).collect(), *next))
            }
            _ => None,
        })
    }

    fn waits_for(&self, name: &str, count: usize) {
        while self.state(name).0.len() != count {}
    }

    pub fn is_idle(&self, name: &str) {
        self.event("idle", name, |event| {
            line(event).filter(|line| line["state"] == "idle").map(drop)
        });
    }

    pub fn ended(&self, name: &str) {
        self.event("ended", name, |event| {
            matches!(event, Event::Ended(_)).then_some(())
        });
    }

    /// Waits until all that was asked is done.
    pub fn is_heard(&self) {
        self.host.ask_in("nobody", Ask::CatchUp { after: 0 });
        self.next_of("heard", |message| {
            (message.what == What::NotRunning).then_some(())
        });
    }

    /// All that was said by now.
    pub fn so_far(&self) -> Vec<Message> {
        self.is_heard();
        self.messages.borrow().clone()
    }

    /// How often it was told something by the others so far.
    fn count_told(&self, name: &str) -> usize {
        self.is_heard();
        let messages = self.messages.borrow();
        let said = messages.iter().filter(|message| {
            message.conversation == name
                && matches!(&message.what, What::Happened(is)
                    if matches!(&is.event, Event::Said { text, .. } if text.contains("<bot id")))
        });
        said.count()
    }

    /// `a` asks something of `b`, which begins with it.
    fn asked() -> Bots {
        let bots = Bots::new(&["a", "b"]);
        bots.say("a", "go");
        bots.does("a", 1, "tells b look; answers ok");
        let (from, kind, text, request) = bots.hears("b");
        assert_eq!((&*from, kind, &*text), ("a", Kind::Request, "look"));
        assert_eq!(bots.state("a"), (vec![request], false));
        bots
    }
}

#[test]
fn hands_on_a_request_and_the_reply() {
    let bots = Bots::asked();
    let result = bots.result("a");
    let text = "Sent. Its reply comes to you as a message after your turn.";
    assert_eq!(result["content"], json!([{"type": "text", "text": text}]));
    let did = &result["_meta"]["hako/did"];
    let request = did["request"].as_str().unwrap();
    let expected = json!({"bot": "b", "name": "B", "reply": false, "request": request});
    assert_eq!(*did, expected);

    // While it is at that, it says how it goes, and then what came of it.
    bots.does("b", 1, "replies 'on it'; replies done; answers ok");
    let (from, kind, text, of) = bots.hears("a");
    assert_eq!((&*from, kind, &*text), ("b", Kind::Reply, "on it"));
    assert_eq!(of, request);
    let result = bots.result("b");
    let expected = json!({"bot": "a", "name": "A", "reply": true, "request": request});
    assert_eq!(result["_meta"]["hako/did"], expected);
    assert_eq!(result["content"][0]["text"], "Sent.");
    bots.does("a", 2, "answers ok");
    let (_, kind, text, of) = bots.hears("a");
    assert_eq!((kind, &*text, &*of), (Kind::Reply, "done", request));
    bots.does("a", 3, "answers ok");
    bots.waits_for("a", 0);
    bots.is_idle("b");
    // Nobody waits for more.
    assert_eq!((bots.count_told("a"), bots.count_told("b")), (2, 1));
}

/// Also when all of them come at once, and the user says something meanwhile.
#[test]
fn hands_on_requests_one_by_one_once_a_bot_is_done() {
    let bots = Bots::new(&["a", "b", "c"]);
    bots.say("b", "mine");
    bots.event("begins", "b", |event| {
        line(event).filter(|line| line["state"] == "running")
    });
    for (name, text) in [("a", "one"), ("c", "two")] {
        bots.say(name, "go");
        bots.does(name, 1, &format!("tells b {text}; answers ok"));
        bots.result(name);
    }
    assert_eq!(bots.state("b"), (vec![], true));
    bots.say("b", "more");
    assert_eq!(bots.count_told("b"), 0);
    bots.does("b", 1, "answers ok");
    bots.does("b", 2, "answers ok");
    for (time, text) in [(3, "one"), (4, "two")] {
        let (_, kind, heard, _) = bots.hears("b");
        assert_eq!((kind, &*heard), (Kind::Request, text));
        assert_eq!(bots.count_told("b"), time - 2);
        bots.does("b", time, &format!("replies 're {text}'; answers ok"));
    }
    assert_eq!(bots.hears("a").2, "re one");
    assert_eq!(bots.hears("c").2, "re two");
}

#[test]
fn hands_on_all_replies_that_came_while_a_bot_was_at_work() {
    let bots = Bots::new(&["a", "b", "c"]);
    bots.say("a", "go");
    bots.does(
        "a",
        1,
        "tells b look; tells c look; awaits later; answers ok",
    );
    for name in ["b", "c"] {
        bots.hears(name);
        bots.does(name, 1, "replies done; answers ok");
        bots.result(name);
    }
    assert_eq!(bots.count_told("a"), 0);
    bots.host.write("a/later", "");
    let (all, wakes) = bots.told("a");
    let from: Vec<_> = all.iter().map(|(of, _)| &*of.bot).collect();
    assert!(wakes);
    assert_eq!(from, ["b", "c"]);
}

#[test]
fn takes_no_reply_to_what_the_bot_was_not_asked() {
    let bots = Bots::asked();
    let request = bots.result("a")["_meta"]["hako/did"]["request"].clone();
    let request = request.as_str().unwrap();
    // To the wrong one, of another one, and to none that there ever was.
    let said = "tells c done $request; tells a done 12345678; tells b me; tells a '';
        tells nobody look; awaits later; answers ok";
    bots.does("b", 1, said);
    for why in [
        format!("{request} is from a."),
        "Nobody asked you anything with the ID 12345678.".into(),
        "This is your own ID.".into(),
        "The message is empty.".into(),
        "There is no such Bot.".into(),
    ] {
        assert_eq!(bots.result_text("b"), (why, true));
    }
    bots.is_idle("a");
    bots.say("a", "more");
    bots.does("a", 2, &format!("tells b done {request}; answers ok"));
    let (why, is_error) = bots.result_text("a");
    assert!(is_error && why.starts_with("Nobody asked you"), "{why}");
    assert_eq!(bots.count_told("a"), 0);
}

/// The one that asked is told once, whatever ends it, and what comes later still counts.
#[test]
fn says_that_there_will_be_no_reply() {
    for (how, ends) in [
        ("it forgot", "answers ok"),
        ("the user stopped it", STOPPED),
        ("the plan is used up", USED_UP),
        ("it broke off", "exit 1"),
    ] {
        let bots = Bots::asked();
        bots.does("b", 1, ends);
        let (from, kind, text, _) = bots.hears("a");
        assert_eq!((&*from, kind), ("b", Kind::Ended), "{how}");
        assert!(
            text.starts_with("It is done with this and did not reply."),
            "{how}"
        );
        bots.does("a", 2, "answers ok");
        bots.waits_for("a", 0);
        bots.is_idle("a");
        bots.is_idle("a");
        assert_eq!(bots.count_told("a"), 1, "{how}");
        if ends == "exit 1" {
            continue;
        }

        bots.say("b", "go on");
        bots.does("b", 2, "replies late; answers ok");
        let (_, kind, text, _) = bots.hears("a");
        assert_eq!((kind, &*text), (Kind::Reply, "late"), "{how}");
    }
}

/// It never gets to Claude then, and nobody waits for more.
#[test]
fn goes_on_when_a_hook_of_the_user_keeps_a_message_from_a_bot() {
    let blocks = r#"id=${line#*'"uuid":"'}; id=${id%%'"'*}; lifecycle "$id" started
        say '{"type":"system","subtype":"informational","uuid":"n","content":"UserPromptSubmit operation blocked by hook: why Original prompt: SECRET","prompt_submit_outcome":{"kind":"blocked_by_hook","prompt_kept":false,"reason":"why"},"prompt_hook_notice":{"kind":"blocked","reason_at":44}}'
        say '{"type":"result","is_error":false,"num_turns":0,"result":"blocked: SECRET","user_message_uuids":["'"$id"'"]}'; state idle"#;
    let bots = Bots::asked();
    bots.does("b", 1, blocks);
    let (_, kind, text, _) = bots.hears("a");
    assert_eq!(kind, Kind::Ended);
    assert!(!text.contains("SECRET"), "{text}");
    bots.does("a", 2, "answers ok");
    bots.waits_for("a", 0);

    let bots = Bots::asked();
    bots.does("b", 1, "replies done; answers ok");
    assert_eq!(bots.hears("a").1, Kind::Reply);
    bots.does("a", 2, blocks);
    bots.waits_for("a", 0);
    bots.is_idle("a");
    bots.is_idle("a");
    assert_eq!((bots.count_told("a"), bots.count_told("b")), (1, 1));
}

/// Claude would take one for the other in one turn.
#[test]
fn hands_on_a_request_apart_from_what_a_worker_said() {
    let bots = Bots::new(&["a", "b"]);
    bots.host
        .write("w/claude.sh", "settings; hears; answers found; stay");
    let task = json!({"title": "t", "folder": bots.host.folder().join("w"), "prompt": "x"});
    bots.say("b", "go");
    bots.does(
        "b",
        1,
        &format!("calls start_worker '{task}'; awaits ../both; answers ok"),
    );
    bots.next_of("worker", |message| match &message.what {
        What::Happened(is) if message.conversation == "b/w1" => line(&is.event)
            .filter(|line| line["state"] == "idle")
            .map(drop),
        _ => None,
    });
    bots.say("a", "go");
    bots.does("a", 1, "tells b look; answers ok");
    bots.result("a");
    bots.host.write("both", "");
    for time in 2..4 {
        bots.does("b", time, "answers ok");
    }
    let said = [(); 2].map(|()| {
        bots.event("said", "b", |event| match event {
            Event::Said { text, .. } => Some(reports::read(text).into_iter().map(|is| is.of)),
            _ => None,
        })
    });
    let of_worker = said.map(|of| {
        of.map(|of| matches!(of, Of::Worker(..)))
            .collect::<Vec<_>>()
    });
    assert_eq!(of_worker, [vec![true], vec![false]]);
}

#[test]
fn says_that_a_command_still_runs() {
    let bots = Bots::asked();
    bots.does("b", 1, r#"background '{"task_id":"t"}'; answers ok"#);
    let (_, kind, text, _) = bots.hears("a");
    assert_eq!(kind, Kind::Ended);
    assert!(text.ends_with("A command it started still runs."), "{text}");
}

/// A Bot can hand on what it was asked for, to a worker or to another Bot.
#[test]
fn waits_for_what_the_other_one_waits_for() {
    let bots = Bots::asked();
    let worker = "settings; hears; awaits ../go; answers found; stay";
    bots.host.write("w/claude.sh", worker);
    let task = json!({"title": "t", "folder": bots.host.folder().join("w"), "prompt": "x"});
    bots.does(
        "b",
        1,
        &format!("calls start_worker '{task}'; answers started"),
    );
    bots.is_idle("b");
    assert_eq!(bots.count_told("a"), 0);
    bots.start("c");
    bots.does("b", 2, "tells c help; answers ok");
    bots.host.write("go", "");
    bots.hears("c");
    bots.is_idle("b");
    assert_eq!(bots.count_told("a"), 0);
    bots.does("c", 1, "replies helped; answers ok");
    assert_eq!(bots.hears("b").2, "helped");
    bots.does("b", 3, "replies done; answers ok");
    let (_, kind, text, _) = bots.hears("a");
    assert_eq!((kind, &*text), (Kind::Reply, "done"));
}

/// Each waits for the next one, and the last request is given up. One that only waits for
/// one of them goes on doing so.
#[test]
fn gives_up_the_last_request_of_a_circle() {
    let bots = Bots::new(&["a", "b", "c", "d"]);
    bots.say("a", "go");
    bots.does("a", 1, "tells b look; answers ok");
    bots.hears("b");
    bots.does("b", 1, "tells c look; answers ok");
    bots.hears("c");
    bots.does("c", 1, "tells a which; answers ok");
    bots.hears("a");
    bots.say("d", "go");
    bots.does("d", 1, "tells a look; answers ok");
    bots.result("d");
    bots.does("a", 2, "answers ok");
    bots.hears("a");
    bots.does("a", 3, "answers ok");
    let (of, kind, _, _) = bots.hears("c");
    assert_eq!((&*of, kind), ("a", Kind::Ended));
    assert_eq!((bots.count_told("b"), bots.count_told("d")), (1, 0));
    bots.does("c", 2, "answers ok");
    for (name, time) in [("b", 2), ("a", 4)] {
        assert_eq!(bots.hears(name).1, Kind::Ended);
        bots.does(name, time, "answers ok");
    }
    assert_eq!(bots.hears("d").1, Kind::Ended);
}

/// The user stops it before it gets to what was asked of it: that is never done then. What
/// others replied waits for what the user says.
#[test]
fn does_not_go_on_by_itself_once_it_was_stopped() {
    let bots = Bots::asked();
    // A reply and a request wait for `a`.
    bots.start("c");
    bots.is_idle("a");
    bots.say("a", "mine");
    bots.does("b", 1, "replies done; answers ok");
    bots.result("b");
    bots.say("c", "go");
    bots.does("c", 1, "tells a look; answers ok");
    bots.result("c");
    while !bots.state("a").1 {}
    bots.does("a", 2, STOPPED);
    let (_, kind, text, _) = bots.hears("c");
    assert_eq!(kind, Kind::Ended);
    assert!(text.starts_with("It did not read this"), "{text}");
    bots.is_idle("a");
    assert_eq!((bots.count_told("a"), bots.state("a").1), (0, false));

    bots.say("a", "/context");
    bots.does("a", 3, "answers ok");
    bots.is_idle("a");
    assert_eq!(bots.count_told("a"), 0);
    bots.say("a", "well?");
    let (all, wakes) = bots.told("a");
    assert!(!wakes && all.len() == 1 && all[0].1 == "done", "{all:?}");
    bots.does("a", 4, "answers ok");
    bots.is_idle("a");
}

/// Hako starts it then, or says that it cannot.
#[test]
fn waits_for_a_bot_that_does_not_run() {
    let bots = Bots::new(&["a"]);
    bots.say("a", "go");
    bots.does("a", 1, "tells b look; answers ok");
    assert_eq!(bots.state("b"), (vec![], true));
    bots.start("b");
    bots.hears("b");
    assert_eq!(bots.state("b"), (vec![], false));
    bots.does("b", 1, "replies done; answers ok");
    assert_eq!(bots.hears("a").2, "done");
    bots.does("a", 2, "tells c look; answers ok");
    assert_eq!(bots.state("c"), (vec![], true));
    bots.host.ask_in("c", Ask::NotReached);
    let (of, kind, text, _) = bots.hears("a");
    assert_eq!((&*of, kind), ("c", Kind::Ended));
    assert!(text.starts_with("It did not read this"), "{text}");
    assert_eq!(bots.state("c"), (vec![], false));
}

/// As it ended for its next one to go by what the user changed.
#[test]
fn says_it_again_to_the_next_one() {
    let bots = Bots::new(&["a"]);
    // It takes in what is said, and never begins with it.
    let deaf = "trap 'exit' TERM; settings; while :; do sleep 0.05; done";
    bots.start_with("b", deaf);
    bots.say("a", "go");
    bots.does("a", 1, "tells b look; answers ok");
    let is_sent = |event: &Event| matches!(event, Event::Said { .. }).then_some(());
    bots.event("sent", "b", is_sent);
    bots.host.ask_in("b", Ask::StopOne);
    bots.ended("b");
    bots.start("b");
    assert_eq!(bots.hears("b").2, "look");
}

#[test]
fn tries_a_bot_once_more_whose_plan_was_used_up() {
    let bots = Bots::new(&["a", "b", "c"]);
    bots.say("b", "go");
    bots.does("b", 1, USED_UP);
    bots.is_idle("b");
    bots.say("a", "go");
    bots.does("a", 1, "tells b look; answers ok");
    assert_eq!(bots.hears("b").2, "look");
    // It goes on by itself then, as before.
    bots.does("b", 2, "tells c help; answers ok");
    bots.hears("c");
    bots.does("c", 1, "replies helped; answers ok");
    assert_eq!(bots.hears("b").2, "helped");
}

/// Of all Bots, but for the first reply to each request.
#[test]
fn sends_only_so_many_until_the_user_says_something() {
    let bots = Bots::new(&["a", "b"]);
    bots.say("a", "go");
    let nine = "for i in 1 2 3 4 5 6 7 8 9; do tells b x; done; answers ok";
    bots.does("a", 1, nine);
    for _ in 0..9 {
        assert!(!bots.result_text("a").1);
    }
    // The second and the third reply count.
    bots.does(
        "b",
        1,
        "replies one; replies two; replies three; tells a y; answers ok",
    );
    for is_error in [false, false, true, true] {
        let (text, error) = bots.result_text("b");
        assert_eq!(error, is_error, "{text}");
        assert!(
            !error || text.starts_with("Not sent. The Bots sent each other 10"),
            "{text}"
        );
    }
    // To a worker or a Bot, or none that there is.
    bots.say("c", "hello");
    bots.does("b", 2, "replies first; tells a y; answers ok");
    for _ in 0..2 {
        assert!(!bots.result_text("b").1);
    }
}

/// It knows nothing of it any more, and does not begin to talk of it.
#[test]
fn waits_for_nothing_once_its_conversation_was_cleared() {
    let bots = Bots::asked();
    bots.is_idle("a");
    bots.say("a", "/clear");
    bots.does("a", 2, "session=another; init; answers ok");
    bots.waits_for("a", 0);
    bots.is_idle("a");
    bots.does("b", 1, "replies done; answers ok");
    assert!(!bots.result_text("b").1);
    bots.is_idle("b");
    assert_eq!(bots.count_told("a"), 0);
    bots.say("a", "hello");
    let (all, wakes) = bots.told("a");
    assert!(!wakes && all[0].1 == "done", "{all:?}");
}

#[test]
fn drops_what_a_deleted_bot_asked_for_and_was_asked() {
    let bots = Bots::new(&["a", "b", "c"]);
    bots.say("b", "mine");
    for name in ["a", "c"] {
        bots.say(name, "go");
        bots.does(name, 1, &format!("tells b 'of {name}'; answers ok"));
        bots.result(name);
    }
    bots.is_idle("a");
    bots.host.ask_in("a", Ask::Stop);
    bots.ended("a");
    bots.does("b", 1, "answers ok");
    assert_eq!(bots.hears("b").2, "of c");
    bots.host.ask_in("b", Ask::Stop);
    bots.ended("b");
    let (of, kind, _, _) = bots.hears("c");
    assert_eq!((&*of, kind), ("b", Kind::Ended));
}

/// Hako was asked, and the Bot does not wait for it any more by the time it answers.
#[test]
fn sends_nothing_that_the_bot_gave_up() {
    let bots = Bots::new(&["b"]);
    let gives_up = r#"asks_hako c '{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":"y"}}'"#;
    let wants = crate::bots::call("y", "message_bot", &json!({"bot": "b", "message": "x"}));
    let script = format!("settings; hears; say '{wants}'; {gives_up}; echo x >gone; stay");
    bots.start_with("a", &script);
    bots.say("a", "go");
    let since = std::time::Instant::now();
    let question = loop {
        assert!(since.elapsed() < LIMIT);
        if let What::Asks { question, .. } = bots.host.message().what {
            break question;
        }
    };
    bots.host.written("a/gone");
    let (from, to) = ("A".into(), "B".into());
    let names = Ok(Names { from, to });
    let may = Ask::MayMessage { question, names };
    bots.host.ask_in("a", may);
    assert_eq!(bots.count_told("b"), 0);
}

/// The user takes back something else that waits, or has the Bot read it at once.
#[test]
fn goes_on_when_something_of_the_user_was_taken_back() {
    let bots = Bots::new(&["a", "b"]);
    bots.say("b", "mine");
    bots.event("begins", "b", |event| {
        line(event).filter(|line| line["state"] == "running")
    });
    bots.say("a", "go");
    bots.does("a", 1, "tells b look; answers ok");
    bots.result("a");
    bots.does("b", 1, "lifecycle x cancelled; answers ok");
    assert_eq!(bots.hears("b").2, "look");

    bots.say("a", "more");
    bots.does("b", 2, "replies done; answers ok");
    bots.result("b");
    bots.does("a", 2, "lifecycle x cancelled; answers ok");
    assert_eq!(bots.hears("a").2, "done");
}

/// Its worker goes on, and what that says would wake the Bot, which only the user can start.
#[test]
fn says_that_there_will_be_no_reply_of_a_bot_that_broke_off_and_left_a_worker() {
    let bots = Bots::asked();
    let worker = "settings; hears; awaits ../go; answers found; stay";
    bots.host.write("w/claude.sh", worker);
    let task = json!({"title": "t", "folder": bots.host.folder().join("w"), "prompt": "x"});
    bots.does("b", 1, &format!("calls start_worker '{task}'; exit 1"));
    bots.ended("b");
    assert_eq!(bots.count_told("a"), 0);
    bots.host.write("go", "");
    // It is to run for that, and Hako says that it cannot.
    while !bots.state("b").1 {}
    bots.host.ask_in("b", Ask::NotReached);
    let (_, kind, _, request) = bots.hears("a");
    assert_eq!(kind, Kind::Ended);
    while bots.state("b").1 {}
    // The user has it go on, and it hears of the worker then.
    bots.start("b");
    bots.does("b", 2, &format!("tells a late {request}; answers ok"));
    bots.does("a", 2, "answers ok");
    assert_eq!(bots.hears("a").2, "late");
}

/// What it was to hear waits until the user had that seen to.
#[test]
fn hears_the_reply_once_a_bot_can_be_started_again() {
    let bots = Bots::asked();
    bots.is_idle("a");
    bots.host.ask_in("a", Ask::StopOne);
    bots.ended("a");
    bots.does("b", 1, "replies done; answers ok");
    while !bots.state("a").1 {}
    bots.host.ask_in("a", Ask::NotReached);
    while bots.state("a").1 {}
    bots.start("a");
    assert_eq!(bots.hears("a").2, "done");
}

#[test]
fn says_that_a_bot_did_not_read_it_that_was_deleted_before_it_ran() {
    let bots = Bots::new(&["a"]);
    bots.say("a", "go");
    bots.does("a", 1, "tells b look; answers ok");
    assert_eq!(bots.state("b"), (vec![], true));
    bots.host.ask_in("b", Ask::Stop);
    let (_, kind, text, _) = bots.hears("a");
    assert_eq!(kind, Kind::Ended);
    assert!(text.starts_with("It did not read this"), "{text}");
}

#[test]
fn sends_nothing_of_a_bot_that_is_being_deleted() {
    let bots = Bots::new(&["b"]);
    let slow = "trap '' TERM; settings; hears; tells() { calls message_bot \"{\\\"bot\\\":\\\"b\\\",\\\"message\\\":\\\"x\\\"}\"; }; tells; stay";
    bots.start_with("a", slow);
    bots.say("a", "go");
    let question = loop {
        if let What::Asks { question, .. } = bots.host.message().what {
            break question;
        }
    };
    bots.host.ask_in("a", Ask::Stop);
    let names = Ok(Names {
        from: "A".into(),
        to: "B".into(),
    });
    bots.host.ask_in("a", Ask::MayMessage { question, names });
    assert_eq!(bots.count_told("b"), 0);
}

/// The user stopped the Bot before it got to that, and nobody is to begin with it again.
#[test]
fn says_that_a_bot_did_not_read_what_claude_code_dropped() {
    let bots = Bots::new(&["a"]);
    let drops = r#"settings; read -r line; id=${line#*'"uuid":"'}
        lifecycle "${id%%'"'*}" cancelled; state idle; stay"#;
    bots.start_with("b", drops);
    bots.say("a", "go");
    bots.does("a", 1, "tells b look; answers ok");
    let (_, kind, text, _) = bots.hears("a");
    assert_eq!(kind, Kind::Ended);
    assert!(text.starts_with("It did not read this"), "{text}");
    assert_eq!(bots.count_told("b"), 1);
}

/// The user is to say something to it first.
#[test]
fn does_not_go_on_with_a_reply_while_its_plan_is_used_up() {
    let bots = Bots::asked();
    bots.is_idle("a");
    bots.say("a", "more");
    bots.does("a", 2, USED_UP);
    bots.is_idle("a");
    bots.does("b", 1, "replies done; answers ok");
    bots.is_idle("b");
    assert_eq!(bots.count_told("a"), 0);
    bots.say("a", "again");
    let (all, wakes) = bots.told("a");
    assert!(!wakes && all[0].1 == "done", "{all:?}");
}

#[test]
fn does_not_go_on_with_a_reply_that_waited_when_its_conversation_was_cleared() {
    let bots = Bots::asked();
    bots.is_idle("a");
    bots.say("a", "/clear");
    bots.does("b", 1, "replies done; answers ok");
    assert!(!bots.result_text("b").1);
    bots.does("a", 2, "session=another; init; answers ok");
    bots.is_idle("a");
    assert_eq!(bots.count_told("a"), 0);
}

/// A request that came after Hako said that the Bot cannot be started, which it says again.
#[test]
fn has_hako_say_again_that_a_bot_cannot_be_started() {
    let bots = Bots::new(&["a"]);
    bots.host.ask_in("b", Ask::NotReached);
    bots.say("a", "go");
    bots.does("a", 1, "tells b look; answers ok");
    assert_eq!(bots.state("b"), (vec![], true));
    bots.host.ask_in("b", Ask::NotReached);
    assert_eq!(bots.hears("a").1, Kind::Ended);
}
