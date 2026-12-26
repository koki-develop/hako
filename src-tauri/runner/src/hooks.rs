//! What a hook of the user kept from Claude, by the lines that Claude Code says of it.
//!
//! It says so in a notice with the reason, and not which text that was. In the middle of an
//! answer it is done with the ones it kept from Claude right before the notices. After an
//! answer, all that it was to read next is one, and the end of that has all of the IDs.
//! With no text at all, it was one of Claude Code itself: that a command is done which it
//! left running.
//!
//! No more is made of the order: when several are kept at once, all of the reasons are for
//! all of the texts.

use std::mem;

use serde::{Deserialize, Serialize};

use crate::claude::{Answered, Says};

/// What Claude Code says when a hook did not let Claude read something, or answer to it.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Notice {
    pub id: String,
    pub at: Option<String>,
    /// Whether Claude has the text, and is only not to answer to it.
    pub kept: bool,
    /// In the words of the hook.
    pub why: Option<String>,
}

/// What a hook held back, once it is known what that is.
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    /// The ones of the first notice.
    pub id: String,
    pub at: Option<String>,
    pub kept: bool,
    /// Each once.
    pub whys: Vec<String>,
    /// The IDs of the texts.
    pub texts: Vec<String>,
}

/// Follows the lines of one Claude Code.
#[derive(Default, Deserialize, Serialize)]
pub struct Hooks {
    /// The IDs of what it got to since the last answer ended.
    began: Vec<String>,
    /// The IDs of what it was done with, and the notices, since Claude last went on.
    done: Vec<String>,
    notices: Vec<Notice>,
}

impl Hooks {
    /// Takes in what the next line says. What was held back is known once Claude goes on,
    /// or does not.
    pub fn take(&mut self, says: &Says) -> Option<Held> {
        match says {
            Says::Hook(notice) => self.notices.push(notice.clone()),
            Says::Began(id) => self.began.push(id.clone()),
            Says::Done(id) => self.done.push(id.clone()),
            Says::Writes(None)
            | Says::Wrote(None, _)
            | Says::Answered(_)
            | Says::MakesWay
            | Says::Is(_)
            | Says::Has { .. } => {
                if matches!(says, Says::Answered(_) | Says::MakesWay) {
                    self.began.clear();
                }
                let mut held = self.resolve();
                if let (Some(held), Says::Answered(Answered::Not(_, said))) = (&mut held, says) {
                    held.texts.clone_from(said);
                }
                return held;
            }
            _ => {}
        }
        None
    }

    /// What was held back, when there is nothing more to come of this Claude Code. It can
    /// end before it says which texts that was, and then it is all that it got to.
    pub fn end(&mut self) -> Option<Held> {
        let began = mem::take(&mut self.began);
        let mut held = self.resolve()?;
        if held.texts.is_empty() {
            held.texts = began;
        }
        Some(held)
    }

    fn resolve(&mut self) -> Option<Held> {
        let done = mem::take(&mut self.done);
        let notices = mem::take(&mut self.notices);
        let first = notices.first()?.clone();
        let mut whys = Vec::new();
        for why in notices.into_iter().filter_map(|notice| notice.why) {
            if !whys.contains(&why) {
                whys.push(why);
            }
        }
        Some(Held {
            id: first.id,
            at: first.at,
            kept: first.kept,
            whys,
            texts: done,
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn done(id: &str) -> String {
        json!({"type": "command_lifecycle", "command_uuid": id, "state": "completed"}).to_string()
    }

    fn began(id: &str) -> String {
        json!({"type": "command_lifecycle", "command_uuid": id, "state": "started"}).to_string()
    }

    fn blocked(why: &str) -> String {
        json!({
            "type": "system", "subtype": "informational", "uuid": why, "written_at": "t",
            "content": format!("UserPromptSubmit operation blocked by hook:\n{why}"),
            "prompt_submit_outcome": {"kind": "blocked_by_hook", "prompt_kept": false, "reason": why},
            "prompt_hook_notice": {"kind": "blocked", "reason_at": 44},
        })
        .to_string()
    }

    fn ended(turns: u64, said: &[&str]) -> String {
        json!({
            "type": "result", "is_error": false, "num_turns": turns, "result": "",
            "user_message_uuids": said,
        })
        .to_string()
    }

    const ANSWERS: &str = r#"{"type":"assistant","message":{"content":[]}}"#;
    const WORKS: &str = r#"{"type":"stream_event","parent_tool_use_id":"agent"}"#;
    const BEGINS: &str = r#"{"type":"system","subtype":"init","session_id":"s","cwd":"/"}"#;

    /// The texts and the reasons of each time that something was held back.
    fn held(lines: &[String]) -> Vec<(Vec<String>, Vec<String>)> {
        let mut hooks = Hooks::default();
        let says = lines.iter().filter_map(|line| Says::read(line));
        says.filter_map(|says| hooks.take(&says))
            .map(|held| (held.texts, held.whys))
            .collect()
    }

    fn all(texts: &[&str], whys: &[&str]) -> (Vec<String>, Vec<String>) {
        let own = |all: &[&str]| all.iter().copied().map(String::from).collect();
        (own(texts), own(whys))
    }

    #[test]
    fn holds_back_what_was_done_with_right_before_the_notices() {
        let lines = [
            began("b"),
            done("b"),
            began("d"),
            // Another agent works on meanwhile.
            WORKS.into(),
            done("d"),
            blocked("one"),
            blocked("two"),
            blocked("one"),
            began("c"),
            ANSWERS.into(),
            // These were read.
            done("c"),
            ended(3, &["a", "c"]),
            done("a"),
        ];
        assert_eq!(held(&lines), [all(&["b", "d"], &["one", "two"])]);
    }

    #[test]
    fn holds_back_all_that_was_to_be_read_next() {
        let lines = [
            ended(1, &["a"]),
            done("a"),
            began("b"),
            began("c"),
            BEGINS.into(),
            blocked("one"),
            ended(0, &["b", "c"]),
            done("b"),
            done("c"),
        ];
        assert_eq!(held(&lines), [all(&["b", "c"], &["one"])]);
        // That a command is done.
        let lines = [BEGINS.into(), blocked("one"), ended(0, &[])];
        assert_eq!(held(&lines), [all(&[], &["one"])]);
    }

    #[test]
    fn reads_the_reason_of_each_form() {
        let read = |line: serde_json::Value| match Says::read(&line.to_string()) {
            Some(Says::Hook(notice)) => (notice.kept, notice.why),
            says => panic!("{says:?}"),
        };
        let mut line = json!({
            "type": "system", "subtype": "informational", "uuid": "u", "written_at": "t",
            // It counts in UTF-16.
            "content": "🎉 blocked by hook:\n理由🎉\n\nOriginal prompt: /a",
            "prompt_hook_notice": {"kind": "blocked", "reason_at": 20, "reason_end": 24},
        });
        assert_eq!(read(line.clone()), (false, Some("理由🎉".into())));
        line["content"] = json!("Operation stopped by hook: why");
        line["prompt_hook_notice"] = json!({"kind": "stopped", "reason_at": 27});
        assert_eq!(read(line.clone()), (false, Some("why".into())));
        line["prompt_submit_outcome"] = json!({"prompt_kept": true, "reason": "why"});
        assert_eq!(read(line.clone()), (true, Some("why".into())));
        line["prompt_submit_outcome"] = json!({"prompt_kept": false, "reason": " "});
        assert_eq!(read(line.clone()), (false, None));
        // Such as a warning of a hook.
        line["prompt_hook_notice"] = json!(null);
        assert_eq!(Says::read(&line.to_string()), None);
    }
}
