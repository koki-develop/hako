//! Whether there is something new to see of a Bot, which is what its dot in the list
//! says. No Tauri types.

/// What the user knows of a Bot.
#[derive(Default)]
pub struct News {
    /// Up to which of its words ([`Now::words`]) the user knows them.
    known: usize,
    /// The IDs of what it, or a worker of it, waited for an answer to.
    asks: Vec<String>,
    at_work: bool,
    /// Whether the user stopped it, and so waits for nothing more of it.
    stopped: bool,
}

/// What there is of the Bot now.
pub struct Now {
    /// Whether the user looks at its conversation.
    pub seen: bool,
    /// Also while it waits for an answer.
    pub at_work: bool,
    pub failed: bool,
    /// How often it said something that there is to read.
    pub words: usize,
    /// The IDs of what it, or a worker of it, waits for an answer to.
    pub asks: Vec<String>,
}

impl News {
    /// Of a Bot that said this much in the conversations before.
    pub fn new(words: usize) -> News {
        News {
            known: words,
            ..News::default()
        }
    }

    /// The user stops the Bot.
    pub fn stop(&mut self) {
        self.stopped = true;
    }

    /// The Bot goes on with something else that the user said.
    pub fn go_on(&mut self) {
        self.stopped = false;
    }

    /// Whether something came that the user did not see. While the Bot is at work there
    /// is more to come, and what it says until then is not new yet.
    pub fn is_any(&mut self, now: Now) -> bool {
        let asks = now.asks.iter().any(|id| !self.asks.contains(id));
        self.asks = now.asks;
        let was_at_work = std::mem::replace(&mut self.at_work, now.at_work);
        if now.seen {
            self.known = now.words;
        }
        if now.at_work {
            return asks && !now.seen;
        }
        let said = now.words > std::mem::replace(&mut self.known, now.words);
        let broke_off = was_at_work && now.failed;
        let stopped = std::mem::take(&mut self.stopped);
        !now.seen && (asks || !stopped && (said || broke_off))
    }
}
