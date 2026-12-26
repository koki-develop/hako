//! What there is new to see of a Bot, which is what its dot in the list and the notices
//! say. No Tauri types.

/// What the user knows of a Bot.
#[derive(Default)]
pub struct News {
    /// Up to which of its words ([`Now::words`]) the user knows them.
    known: usize,
    /// Whether it said something else that the user has not seen, or broke off.
    unread: bool,
    /// The IDs of what it, or a worker of it, waited for an answer to, and whether the
    /// user saw it.
    asks: Vec<(String, bool)>,
    failed: bool,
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
    /// The IDs of what it, or a worker of it, waits for an answer to, and whether the
    /// user looks at that.
    pub asks: Vec<(String, bool)>,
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
    /// Whether the user saw what it said, or why it broke off.
    pub seen: bool,
    /// The IDs of what the user saw now, or what waits for no answer any more.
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

    /// Something of it broke off that is not its own conversation.
    pub fn broke_off(&mut self) {
        self.unread = true;
    }

    /// The user goes elsewhere, and is to come back to what still waits for an answer.
    pub fn leave(&mut self) {
        for (_, seen) in &mut self.asks {
            *seen = false;
        }
    }

    /// Whether there is something that the user did not see, as of the last look.
    pub fn is_any(&self) -> bool {
        self.unread || self.asks().next().is_some()
    }

    /// The IDs of what waits for an answer and the user did not see, as of the last look.
    pub fn asks(&self) -> impl Iterator<Item = &str> {
        let unseen = self.asks.iter().filter(|(_, seen)| !seen);
        unseen.map(|(id, _)| id.as_str())
    }

    /// Looks what came. While the Bot is at work there is more to come, and what it says
    /// until then is not new yet. What was answered is not new any more, wherever the user
    /// did that.
    pub fn look(&mut self, now: Now) -> Came {
        let mut came = Came::default();
        let before = std::mem::replace(&mut self.asks, now.asks);
        for (id, seen) in &mut self.asks {
            match before.iter().find(|(asked, _)| asked == id) {
                Some((_, was_seen)) => *seen |= was_seen,
                None if !*seen => came.asks.push(id.clone()),
                None => {}
            }
        }
        for (id, was_seen) in before {
            if !was_seen && !self.asks().any(|asks| asks == id) {
                came.over.push(id);
            }
        }
        let had_failed = std::mem::replace(&mut self.failed, now.failed);
        let broke_off = now.failed && !had_failed;
        if now.seen {
            self.known = now.words;
            came.seen = std::mem::take(&mut self.unread);
        }
        if !now.at_work {
            let known = std::mem::replace(&mut self.known, now.words);
            if !now.seen && !now.stopped {
                came.said = now.words.saturating_sub(known);
                came.broke_off = broke_off;
            }
        }
        self.unread |= came.said > 0 || came.broke_off;
        came
    }
}
