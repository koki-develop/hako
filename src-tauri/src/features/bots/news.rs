//! What there is new to see of a Bot, which is what its dot in the list and the notices
//! say. Only the notices say it of what waits for an answer: in the list that has a sign of
//! its own, until the answer. No Tauri types.

use serde::{Deserialize, Serialize};

/// What the user knows of a Bot.
#[derive(Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct News {
    /// Up to which of its words ([`Now::words`]) the user knows them.
    known: usize,
    /// Whether it said something else that the user has not seen, or broke off.
    unread: bool,
    /// The IDs of what it, or a worker of it, waited for an answer to, and whether the
    /// user saw it.
    asks: Seen,
    /// The IDs of what the user said to it, or to a worker of it, that a hook of theirs held
    /// back, and whether the user saw that. It is not kept: they lose it when Hako ends.
    held: Seen,
    failed: bool,
}

/// The IDs of what is there for the user, and whether they saw it.
#[derive(Debug, Default, PartialEq, Deserialize, Serialize)]
struct Seen(Vec<(String, bool)>);

impl Seen {
    fn unseen(&self) -> impl Iterator<Item = &str> {
        let unseen = self.0.iter().filter(|(_, seen)| !seen);
        unseen.map(|(id, _)| id.as_str())
    }

    /// Has what there is now. What the user did not see and is new is added to `came`, and
    /// what they saw now, or what is gone, to `over`.
    fn look(&mut self, now: Vec<(String, bool)>, came: &mut Vec<String>, over: &mut Vec<String>) {
        let before = std::mem::replace(&mut self.0, now);
        for (id, seen) in &mut self.0 {
            match before.iter().find(|(known, _)| known == id) {
                Some((_, was_seen)) => *seen |= was_seen,
                None if !*seen => came.push(id.clone()),
                None => {}
            }
        }
        for (id, was_seen) in before {
            if !was_seen && !self.unseen().any(|unseen| unseen == id) {
                over.push(id);
            }
        }
    }
}

/// What there is of the Bot now.
pub struct Now {
    /// Whether the user looks at its conversation.
    pub seen: bool,
    /// Also while it waits for an answer.
    pub at_work: bool,
    pub failed: bool,
    /// Whether the user stopped it since it was last at work, and so waits for nothing
    /// more of it.
    pub stopped: bool,
    /// How often it said something that there is to read.
    pub words: usize,
    /// How much of what the user does not know ([`News::unknown_of`]) is for them, and not
    /// for another Bot.
    pub new: usize,
    /// The IDs of what it, or a worker of it, waits for an answer to, and whether the
    /// user looks at that.
    pub asks: Vec<(String, bool)>,
    /// The IDs of what the user said to it, or to a worker of it, that a hook of theirs held
    /// back, and whether the user looks at that.
    pub held: Vec<(String, bool)>,
}

/// What came since the last look.
#[derive(Debug, Default, PartialEq)]
pub struct Came {
    /// It is done, and said this much that the user did not see.
    pub said: usize,
    /// It cannot go on, or ended while it was at work.
    pub broke_off: bool,
    /// The IDs of what now waits for an answer and the user did not see.
    pub asks: Vec<String>,
    /// The same of what a hook held back.
    pub held: Vec<String>,
    /// Whether the user saw what it said, or why it broke off.
    pub seen: bool,
    /// The IDs of what the user saw now, or what waits for no answer any more, or is no more.
    pub over: Vec<String>,
}

impl News {
    /// Of a Bot that said this much in the conversations before. `failed` is whether the
    /// user knows already that it broke off.
    pub fn new(words: usize, unread: bool, failed: bool) -> News {
        News {
            known: words,
            unread,
            failed,
            ..News::default()
        }
    }

    /// How much of these words the user does not know.
    pub fn unknown_of(&self, words: usize) -> usize {
        words.saturating_sub(self.known)
    }

    /// The words are counted anew, and the user does not know the last ones of them.
    pub fn count_anew(&mut self, words: usize, unknown: usize) {
        self.known = words.saturating_sub(unknown);
    }

    /// Something of it broke off that is not its own conversation.
    pub fn broke_off(&mut self) {
        self.unread = true;
    }

    /// The user goes elsewhere, and is to come back to what still waits for an answer.
    pub fn leave(&mut self) {
        for (_, seen) in &mut self.asks.0 {
            *seen = false;
        }
    }

    /// Whether there is something that the user did not see, as of the last look. What waits
    /// for an answer does so whether they saw it or not, and the list says that apart.
    pub fn is_any_but_asks(&self) -> bool {
        self.unread || self.held().next().is_some()
    }

    /// Whether there is something new for the next Hako to say: not what is gone once this one
    /// ends, but what waited for an answer, which nobody can give any more.
    pub fn is_kept(&self) -> bool {
        self.unread || self.asks().next().is_some()
    }

    /// The IDs of what a hook held back and the user did not see, as of the last look.
    pub fn held(&self) -> impl Iterator<Item = &str> {
        self.held.unseen()
    }

    /// The IDs of what waits for an answer and the user did not see, as of the last look.
    pub fn asks(&self) -> impl Iterator<Item = &str> {
        self.asks.unseen()
    }

    /// Looks what came. While the Bot is at work there is more to come, and what it says
    /// until then is not new yet. What was answered is not new any more, wherever the user
    /// did that.
    pub fn look(&mut self, now: Now) -> Came {
        let mut came = Came::default();
        self.asks.look(now.asks, &mut came.asks, &mut came.over);
        self.held.look(now.held, &mut came.held, &mut came.over);
        let had_failed = std::mem::replace(&mut self.failed, now.failed);
        let broke_off = now.failed && !had_failed;
        if now.seen {
            self.known = now.words;
            came.seen = std::mem::take(&mut self.unread);
        }
        if !now.at_work {
            self.known = now.words;
            if !now.seen && !now.stopped {
                came.said = now.new;
                came.broke_off = broke_off;
            }
        }
        self.unread |= came.said > 0 || came.broke_off;
        came
    }
}
