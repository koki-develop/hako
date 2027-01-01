//! What the user said to a Bot and Claude Code did not read yet. It is read, or goes
//! back to the box to write in, or the user drops it: none is lost, and none is said
//! twice. No Tauri types.
//!
//! What is said while the Bot is at work is in the queue, which the window shows
//! above the box, and becomes part of the conversation once it is read. Claude Code
//! has a queue of its own and decides itself when it reads it. So each text is given
//! to it at once, and it is asked for one that is to come back. Only its answer
//! counts then: it says that it dropped one also when it had read it.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::said::{self, Part};

#[derive(Default, Deserialize, Serialize)]
pub struct Waiting {
    /// In the conversation already.
    shown: Vec<Text>,
    queue: Vec<Text>,
    /// The IDs of those that the Claude Code that runs has.
    given: HashSet<String>,
    /// The IDs of those that the Hako Bots that runs has. It tells the Bot of what a
    /// worker did not read.
    told: HashSet<String>,
    /// What stays in the conversation though nobody reads it any more.
    left: Vec<Text>,
    /// Whether the queue waits for the user: the Claude Code before ended, and the
    /// user said nothing since. The Bot may only have been opened.
    held: bool,
    /// What Claude Code began to read since it last ended an answer.
    begun: Vec<Text>,
    /// The IDs of those of them that it has in the conversation that it keeps.
    #[serde(default)]
    kept: HashSet<String>,
    asked: Vec<Asked>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Text {
    pub id: String,
    pub parts: Vec<Part>,
}

/// What Claude Code was asked and did not answer yet.
#[derive(Deserialize, Serialize)]
struct Asked {
    request: String,
    what: What,
}

#[derive(Deserialize, Serialize)]
enum What {
    /// To stop, when these were not read.
    Stop(Vec<String>),
    /// For one text, which goes back to the box or is dropped.
    One { id: String, back: bool },
}

/// What the user gets back.
#[derive(Debug, Default, PartialEq)]
pub struct Back {
    /// All of it for the box, in the order it was said.
    pub parts: Option<Vec<Part>>,
    /// The IDs of those that are no more in the conversation.
    pub shown: Vec<String>,
}

impl Waiting {
    /// With what was said before Hako was opened again, as it is after a Claude Code ended.
    pub fn left_over(queue: Vec<Text>) -> Waiting {
        Waiting {
            queue,
            held: true,
            ..Waiting::default()
        }
    }

    /// What the window shows above the box.
    pub fn queue(&self) -> &[Text] {
        &self.queue
    }

    /// Whether Claude Code is about to read something.
    pub fn is_any_next(&self) -> bool {
        !self.shown.is_empty() || !self.held && !self.queue.is_empty()
    }

    pub fn is_any(&self) -> bool {
        !(self.shown.is_empty() && self.queue.is_empty())
    }

    /// Whether Claude Code is to read something still, if it ended now.
    pub fn is_any_left(&self) -> bool {
        self.left_and_asked_back().0.next().is_some()
    }

    /// Whether Claude Code is at work on something that it read.
    pub fn is_any_begun(&self) -> bool {
        !self.begun.is_empty()
    }

    /// What is to be there still when Hako ends now, in the order it was said, and what
    /// goes back to the box then. What Claude Code reads is of the first: only what it
    /// keeps says whether it got that far.
    pub fn if_it_ended(&self) -> (Vec<Text>, Option<Vec<Part>>) {
        let (left, back) = self.left_and_asked_back();
        let said = self.begun.iter().chain(left).cloned().collect();
        (said, joined(back.cloned().collect()).parts)
    }

    /// What is to be there still when the next Hako takes over, which knows itself what the
    /// user does not want read.
    pub fn all(&self) -> Vec<Text> {
        let all = self.begun.iter().chain(&self.shown).chain(&self.queue);
        all.cloned().collect()
    }

    /// What nobody read yet, apart from what Claude Code is asked for and the user does not
    /// want read.
    fn left_and_asked_back(&self) -> (impl Iterator<Item = &Text>, impl Iterator<Item = &Text>) {
        let asked = |id: &str, is_dropped: bool| {
            self.asked.iter().any(|asked| match &asked.what {
                What::Stop(ids) => !is_dropped && ids.iter().any(|one| one == id),
                What::One { id: one, back } => *back != is_dropped && one == id,
            })
        };
        let texts = || self.shown.iter().chain(&self.queue);
        let left = texts().filter(move |text| !asked(&text.id, true) && !asked(&text.id, false));
        let back = texts().filter(move |text| asked(&text.id, false));
        (left, back)
    }

    /// The user says something. False when it is in the queue, and is not part of the
    /// conversation yet.
    pub fn say(&mut self, id: &str, parts: Vec<Part>, at_work: bool) -> bool {
        self.held = false;
        let is_shown = !at_work && self.queue.is_empty();
        let to = if is_shown {
            &mut self.shown
        } else {
            &mut self.queue
        };
        to.push(Text {
            id: id.into(),
            parts,
        });
        is_shown
    }

    /// The user wants the queue read.
    pub fn go_on(&mut self) {
        self.held = false;
    }

    /// What Claude Code is to be given now, in order. `content` makes what it is given of
    /// the parts.
    pub fn give(&mut self, content: impl Fn(&[Part]) -> Value) -> Vec<String> {
        // What is in the conversation is said again in any case, and all after it.
        self.held &= self.shown.is_empty();
        let queue = if self.held { &[][..] } else { &self.queue };
        let texts = self.shown.iter().chain(queue);
        texts
            .filter(|text| self.given.insert(text.id.clone()))
            .inspect(|text| {
                self.told.insert(text.id.clone());
            })
            .map(|text| line(&text.id, &content(&text.parts)))
            .collect()
    }

    /// Claude Code reads the one with this ID. That is given when it is to be shown
    /// in the conversation from now on.
    pub fn began(&mut self, id: &str) -> Option<Text> {
        let is_shown = take(&mut self.shown, id).or_else(|| take(&mut self.left, id));
        if let Some(text) = is_shown {
            self.begun.push(text);
            return None;
        }
        let text = take(&mut self.queue, id)?;
        self.begun.push(text.clone());
        Some(text)
    }

    /// The one with this ID, when Claude Code is at work on it.
    pub fn at_work_on(&self, id: &str) -> Option<&Text> {
        self.begun.iter().find(|text| text.id == id)
    }

    /// What is in the conversation, and Claude Code did not begin to read.
    pub fn shown(&self) -> impl Iterator<Item = &Text> {
        self.left.iter().chain(&self.shown)
    }

    /// A hook of the user kept these from Claude, which began to read them. The ones of the
    /// user come back.
    pub fn held(&mut self, ids: &[String]) -> Back {
        let is_it = |text: &mut Text| ids.contains(&text.id);
        joined(self.begun.extract_if(.., is_it).collect())
    }

    /// Hako Bots ended.
    pub fn over(&mut self) {
        self.told.clear();
    }

    /// Nobody reads it any more. What Hako Bots has is in the conversation from now on, and
    /// these are the ones that were not yet. The rest is for the user.
    pub fn end(&mut self) -> (Vec<Text>, Back) {
        self.asked.clear();
        let ids = self.ids().into_iter();
        let ours: Vec<_> = ids.filter(|id| !self.told.contains(id)).collect();
        let back = self.back(&ours);
        self.left.append(&mut self.shown);
        let queue = std::mem::take(&mut self.queue);
        self.left.extend(queue.iter().cloned());
        (queue, back)
    }

    /// Everything goes back, as no Claude Code has it yet.
    pub fn take_all(&mut self) -> Back {
        let all = self.ids();
        self.back(&all)
    }

    /// The line that stops Claude Code and has it give back what it did not read. What
    /// it does not have yet goes back at once, and is not given to it any more.
    pub fn stop(&mut self, request: String) -> (String, Back) {
        let ids = self.ids().into_iter();
        let (given, ours): (Vec<_>, Vec<_>) = ids.partition(|id| self.given.contains(id));
        let back = self.back(&ours);
        let line = ask(
            &request,
            json!({"subtype": "interrupt", "cancel_queued": true}),
        );
        let what = What::Stop(given);
        self.asked.push(Asked { request, what });
        (line, back)
    }

    /// Takes the one with this ID out of the queue, for the box or to drop it. When
    /// Claude Code has it, this is the line that asks for it.
    pub fn take_one(&mut self, id: &str, back: bool, request: String) -> (Option<String>, Back) {
        if !self.queue.iter().any(|text| text.id == id) {
            return (None, Back::default());
        }
        if !self.given.contains(id) {
            return (None, self.one(id, back));
        }
        let line = json!({"subtype": "cancel_async_message", "message_uuid": id});
        let line = ask(&request, line);
        let id = id.into();
        let what = What::One { id, back };
        self.asked.push(Asked { request, what });
        (Some(line), Back::default())
    }

    /// Claude Code answered the request with this ID.
    pub fn answered(&mut self, request: &str, line: &str) -> Back {
        #[derive(Deserialize)]
        struct Line {
            response: Response,
        }
        #[derive(Deserialize)]
        struct Response {
            response: Answer,
        }
        #[derive(Deserialize)]
        struct Answer {
            cancelled: Cancelled,
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Cancelled {
            These(Vec<String>),
            One(bool),
        }
        let Some(at) = self.asked.iter().position(|asked| asked.request == request) else {
            return Back::default();
        };
        let asked = self.asked.remove(at);
        let answer = serde_json::from_str::<Line>(line);
        match (
            asked.what,
            answer.map(|line| line.response.response.cancelled),
        ) {
            (What::Stop(_), Ok(Cancelled::These(cancelled))) => self.back(&cancelled),
            (What::One { id, back }, Ok(Cancelled::One(true))) => self.one(&id, back),
            _ => Back::default(),
        }
    }

    /// Takes in a line of Claude Code, which can be the end of an answer. A hook of
    /// the user can hold back what was said, and when it is stopped then, Claude
    /// never gets that. A skill with an agent of its own ends with no answer of Claude
    /// either, but Claude Code has kept what was said by then, and Claude gets it with what
    /// is said next.
    pub fn ended_one(&mut self, line: &str) -> Back {
        #[derive(Deserialize)]
        struct Line {
            r#type: String,
            #[serde(rename = "isReplay", default)]
            is_replay: bool,
            timestamp: Option<String>,
            terminal_reason: Option<String>,
            num_turns: Option<u64>,
        }
        let Ok(line) = serde_json::from_str::<Line>(line) else {
            return Back::default();
        };
        // Texts that it reads together come one by one, and only the last says when: that
        // is the one that it keeps, with all of them in it.
        if line.is_replay && line.timestamp.is_some() {
            let ids = self.begun.iter().map(|text| text.id.clone());
            self.kept.extend(ids);
        }
        if line.r#type != "result" {
            return Back::default();
        }
        let mut begun = std::mem::take(&mut self.begun);
        let kept = std::mem::take(&mut self.kept);
        let why = line.terminal_reason.unwrap_or_default();
        if why.starts_with("aborted") && line.num_turns == Some(0) {
            begun.retain(|text| !kept.contains(&text.id));
            joined(begun)
        } else {
            Back::default()
        }
    }

    /// There is no Claude Code any more. What it was asked for and did not answer is
    /// done as if it had, and the rest waits for the next one.
    pub fn ended(&mut self) -> Back {
        let mut all = Vec::new();
        for Asked { what, .. } in std::mem::take(&mut self.asked) {
            match what {
                What::Stop(ids) => all.extend(ids),
                What::One { id, back: true } => all.push(id),
                What::One { id, back: false } => drop(take(&mut self.queue, &id)),
            }
        }
        self.rests();
        let back = self.back(&all);
        self.given.clear();
        self.held = true;
        back
    }

    /// Claude Code does nothing any more, so it is done with all that it read. It does not
    /// end an answer to each command of its own.
    pub fn rests(&mut self) {
        self.begun.clear();
        self.kept.clear();
    }

    fn ids(&self) -> Vec<String> {
        let texts = self.shown.iter().chain(&self.queue);
        texts.map(|text| text.id.clone()).collect()
    }

    fn one(&mut self, id: &str, back: bool) -> Back {
        let ids = [id.to_string()];
        let taken = self.back(&ids);
        if back { taken } else { Back::default() }
    }

    /// Takes the ones with these IDs out.
    fn back(&mut self, ids: &[String]) -> Back {
        let ids: HashSet<_> = ids.iter().collect();
        let out = |texts: &mut Vec<Text>| -> Vec<Text> {
            texts
                .extract_if(.., |text| ids.contains(&text.id))
                .collect()
        };
        let shown = out(&mut self.shown);
        let queue = out(&mut self.queue);
        let ids = shown.iter().map(|text| text.id.clone()).collect();
        Back {
            shown: ids,
            ..joined([shown, queue].concat())
        }
    }
}

/// All of them, which were in the conversation.
fn joined(texts: Vec<Text>) -> Back {
    let shown = texts.iter().map(|text| text.id.clone()).collect();
    let texts: Vec<_> = texts.into_iter().map(|text| text.parts).collect();
    Back {
        parts: (!texts.is_empty()).then(|| said::joined(texts)),
        shown,
    }
}

fn take(texts: &mut Vec<Text>, id: &str) -> Option<Text> {
    let at = texts.iter().position(|text| text.id == id)?;
    Some(texts.remove(at))
}

/// The line that has Claude Code read the queue at once, whatever it is doing. The
/// documentation does not have `send_now`, so the tests with the real Claude Code
/// (`talks/real.rs`) are what says that it is still there.
pub fn read_now(request: &str) -> String {
    ask(request, json!({"subtype": "interrupt", "send_now": true}))
}

fn ask(id: &str, request: Value) -> String {
    json!({"type": "control_request", "request_id": id, "request": request}).to_string()
}

fn line(id: &str, content: &Value) -> String {
    json!({
        "type": "user",
        "uuid": id,
        "message": { "role": "user", "content": content },
        "parent_tool_use_id": null,
        // Without it, it is not certain that a person said it.
        "origin": { "kind": "human" },
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the first one in the conversation, and all of it given.
    fn waiting(ids: &[&str]) -> Waiting {
        let mut waiting = Waiting::default();
        for id in ids {
            say(&mut waiting, id);
        }
        give(&mut waiting);
        waiting
    }

    fn give(waiting: &mut Waiting) -> Vec<String> {
        waiting.give(|parts| said::content(parts, |_| None))
    }

    /// Each says its ID.
    fn say(waiting: &mut Waiting, id: &str) -> bool {
        let at_work = waiting.is_any_next();
        waiting.say(id, vec![id.into()], at_work)
    }

    fn queue(waiting: &Waiting) -> Vec<&str> {
        waiting.queue.iter().map(|text| text.id.as_str()).collect()
    }

    fn ids(lines: &[String]) -> Vec<String> {
        let lines = lines.iter().map(|line| {
            let line: Value = serde_json::from_str(line).unwrap();
            assert_eq!(line["uuid"], line["message"]["content"]);
            line["uuid"].as_str().unwrap().to_string()
        });
        lines.collect()
    }

    fn got(text: &str, shown: &[&str]) -> Back {
        Back {
            parts: Some(vec![text.into()]),
            shown: shown.iter().copied().map(String::from).collect(),
        }
    }

    fn answer(cancelled: &Value) -> String {
        json!({"type": "control_response", "response": {
            "subtype": "success", "request_id": "r", "response": {"cancelled": cancelled},
        }})
        .to_string()
    }

    #[test]
    fn what_is_said_while_the_bot_is_at_work_is_in_the_queue_until_it_is_read() {
        let mut waiting = Waiting::default();
        assert!(say(&mut waiting, "a"));
        assert!(!say(&mut waiting, "b"));
        assert!(!waiting.say("c", vec!["c".into()], true));
        assert_eq!(ids(&give(&mut waiting)), ["a", "b", "c"]);
        assert_eq!(give(&mut waiting), [""; 0]);

        assert_eq!(waiting.began("a"), None);
        assert_eq!(waiting.began("b").unwrap().parts, ["b".into()]);
        // Claude Code says so more than once.
        assert_eq!(waiting.began("b"), None);
        assert_eq!(queue(&waiting), ["c"]);
        // One that is said when the Bot is done does not get ahead of the queue.
        assert!(!waiting.say("d", vec!["d".into()], false));
        assert_eq!(queue(&waiting), ["c", "d"]);
        waiting.began("c");
        waiting.began("d");
        assert!(!waiting.is_any_next());
    }

    #[test]
    fn a_stop_gives_back_what_was_not_read_in_the_order_it_was_said() {
        let mut waiting = waiting(&["a", "b", "c", "d"]);
        let line: Value = serde_json::from_str(&waiting.stop("r".into()).0).unwrap();
        assert_eq!(line["request_id"], "r");
        assert_eq!(line["request"]["cancel_queued"], true);
        // Said and read after the stop.
        say(&mut waiting, "e");
        give(&mut waiting);
        assert!(waiting.began("b").is_some());
        let back = waiting.answered("r", &answer(&json!(["d", "a", "c"])));
        assert_eq!(back, got("a\nc\nd", &["a"]));
        assert_eq!(queue(&waiting), ["e"]);
        assert_eq!(
            waiting.answered("r", &answer(&json!(["e"]))),
            Back::default()
        );
    }

    /// It went on by itself, for a worker, after the one before ended.
    #[test]
    fn a_stop_gives_back_at_once_what_claude_code_does_not_have() {
        let mut waiting = waiting(&["a", "b", "c"]);
        waiting.began("a");
        waiting.ended();
        assert_eq!(waiting.stop("r".into()).1, got("b\nc", &[]));
        // Said before it answers.
        say(&mut waiting, "d");
        assert_eq!(ids(&give(&mut waiting)), ["d"]);
        let back = waiting.answered("r", &answer(&json!([])));
        assert_eq!(back, Back::default());
        assert_eq!(queue(&waiting), [""; 0]);
    }

    #[test]
    fn a_stop_before_claude_code_runs_gives_all_back() {
        let mut waiting = Waiting::default();
        say(&mut waiting, "a");
        say(&mut waiting, "b");
        assert_eq!(waiting.take_all(), got("a\nb", &["a"]));
        assert_eq!(waiting.take_all(), Back::default());
    }

    #[test]
    fn one_of_the_queue_comes_back_or_is_dropped() {
        for (back, expected) in [(true, got("b", &[])), (false, Back::default())] {
            // Claude Code has it, and gives it back.
            let mut waiting = waiting(&["a", "b", "c"]);
            let (line, now) = waiting.take_one("b", back, "r".into());
            let line: Value = serde_json::from_str(&line.unwrap()).unwrap();
            assert_eq!(line["request"]["message_uuid"], "b");
            assert_eq!(now, Back::default());
            assert_eq!(waiting.answered("r", &answer(&json!(true))), expected);
            assert_eq!(queue(&waiting), ["c"]);

            // It reads it already.
            waiting.take_one("c", back, "r".into());
            assert_eq!(
                waiting.answered("r", &answer(&json!(false))),
                Back::default()
            );
            assert!(waiting.began("c").is_some());

            // It does not have it.
            say(&mut waiting, "d");
            assert_eq!(waiting.take_one("d", back, "r".into()).0, None);
            assert_eq!(queue(&waiting), [""; 0]);
        }
        let mut waiting = waiting(&["a"]);
        assert_eq!(
            waiting.take_one("a", true, "r".into()),
            (None, Back::default())
        );
    }

    #[test]
    fn what_was_asked_for_is_done_when_claude_code_ends_before_it_answers() {
        let mut waiting = waiting(&["a", "b", "c", "d"]);
        waiting.take_one("b", false, "r1".into());
        waiting.take_one("d", true, "r2".into());
        assert_eq!(waiting.ended(), got("d", &[]));
        assert_eq!(queue(&waiting), ["c"]);

        give(&mut waiting);
        waiting.stop("r3".into());
        assert_eq!(waiting.ended(), got("a\nc", &["a"]));
        assert!(!waiting.is_any_next());
    }

    #[test]
    fn the_queue_waits_for_the_user_after_claude_code_ended() {
        let after = |ids: &[&str]| {
            let mut waiting = waiting(ids);
            waiting.began("a");
            assert_eq!(waiting.ended(), Back::default());
            waiting
        };
        let mut waiting = after(&["a", "b"]);
        assert!(!waiting.is_any_next());
        assert_eq!(give(&mut waiting), [""; 0]);
        waiting.go_on();
        assert_eq!(ids(&give(&mut waiting)), ["b"]);

        let mut waiting = after(&["a", "b"]);
        assert!(!waiting.say("c", vec!["c".into()], false));
        assert_eq!(ids(&give(&mut waiting)), ["b", "c"]);

        // What is in the conversation is said again in any case.
        let mut waiting = self::waiting(&["a", "b"]);
        waiting.ended();
        assert_eq!(ids(&give(&mut waiting)), ["a", "b"]);
    }

    #[test]
    fn what_a_hook_kept_from_claude_comes_back() {
        let mut waiting = waiting(&["a", "b", "c"]);
        for id in ["a", "b", "c"] {
            waiting.began(id);
        }
        let ids = ["c", "a", "of a worker"].map(String::from);
        assert_eq!(waiting.held(&ids), got("a\nc", &["a", "c"]));
        assert_eq!(waiting.held(&ids), Back::default());
        assert!(waiting.at_work_on("b").is_some());
    }

    #[test]
    fn what_a_hook_held_back_when_the_bot_was_stopped_comes_back() {
        let ended = |why: &str, turns: u64| {
            json!({"type": "result", "terminal_reason": why, "num_turns": turns}).to_string()
        };
        for (line, back) in [
            (ended("aborted_streaming", 0), got("a\nb", &["a", "b"])),
            (ended("aborted_streaming", 1), Back::default()),
            // Such as a command of Claude Code itself.
            (ended("completed", 0), Back::default()),
        ] {
            let mut waiting = waiting(&["a", "b"]);
            waiting.began("a");
            waiting.began("b");
            assert_eq!(waiting.ended_one(&line), back);
            assert_eq!(
                waiting.ended_one(&ended("aborted_streaming", 0)),
                Back::default()
            );
        }
    }

    #[test]
    fn what_claude_code_kept_stays_when_the_bot_was_stopped() {
        let stopped = r#"{"type":"result","terminal_reason":"aborted_streaming","num_turns":0}"#;
        // It says when something was said only in what it keeps.
        let says = |id: &str, more: &str| {
            format!(r#"{{"type":"user","uuid":"{id}","isReplay":true{more}}}"#)
        };
        let kept = r#","timestamp":"t""#;
        for (lines, back) in [
            (vec![says("b", kept)], Back::default()),
            (vec![says("a", ""), says("b", kept)], Back::default()),
            (vec![says("a", "")], got("a\nb", &["a", "b"])),
        ] {
            let mut waiting = waiting(&["a", "b", "c"]);
            waiting.began("a");
            waiting.began("b");
            for line in lines {
                assert_eq!(waiting.ended_one(&line), Back::default());
            }
            assert_eq!(waiting.ended_one(stopped), back);
            // Only what was read by then.
            waiting.began("c");
            assert_eq!(waiting.ended_one(stopped), got("c", &["c"]));
        }

        let mut waiting = waiting(&["a", "b"]);
        waiting.began("a");
        waiting.ended_one(&says("a", kept));
        waiting.began("b");
        assert_eq!(waiting.ended_one(stopped), got("b", &["b"]));
    }
}
