//! Whether there is something new to see of a Bot, which is what its dot in the list
//! says. No Tauri types.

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
    at_work: bool,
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

impl News {
    /// Of a Bot that said this much in the conversations before.
    pub fn new(words: usize, unread: bool) -> News {
        News {
            known: words,
            unread,
            ..News::default()
        }
    }

    /// The user goes elsewhere, and is to come back to what still waits for an answer.
    pub fn leave(&mut self) {
        self.asks.clear();
    }

    /// Whether there is something that the user did not see. While the Bot is at work
    /// there is more to come, and what it says until then is not new yet. What was
    /// answered is not new any more, wherever the user did that.
    pub fn is_any(&mut self, now: Now) -> bool {
        let before = std::mem::take(&mut self.asks);
        self.asks = now.asks;
        for (id, seen) in &mut self.asks {
            *seen |= before.contains(&(id.clone(), true));
        }
        let was_at_work = std::mem::replace(&mut self.at_work, now.at_work);
        if now.seen {
            self.known = now.words;
            self.unread = false;
        }
        if !now.at_work {
            let said = now.words > std::mem::replace(&mut self.known, now.words);
            let is_gone = |id: &String| self.asks.iter().all(|(asks, _)| asks != id);
            let was_to_answer = before.iter().any(|(id, seen)| !seen && is_gone(id));
            let broke_off = now.failed && (was_at_work || was_to_answer);
            self.unread |= !now.seen && !now.stopped && (said || broke_off);
        }
        self.unread || self.asks.iter().any(|(_, seen)| !seen)
    }
}
