//! What there is new to see of a Bot, which is what its dot in the list and the notices
//! say. No Tauri types.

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

/// What came since the last look.
#[derive(Debug, Default, PartialEq)]
pub struct Came {
    /// It is done, and said this much that the user did not see.
    pub said: usize,
    /// It ended while it was at work.
    pub broke_off: bool,
    /// The IDs of what now waits for an answer and the user did not see.
    pub asks: Vec<String>,
    /// The ones of what does not any more.
    pub over: Vec<String>,
}

impl Came {
    /// Whether there is something new.
    pub fn is_any(&self) -> bool {
        self.said > 0 || self.broke_off || !self.asks.is_empty()
    }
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

    /// The IDs of what waits for an answer, as of the last look.
    pub fn asks(&self) -> &[String] {
        &self.asks
    }

    /// Looks what came. While the Bot is at work there is more to come, and what it says
    /// until then is not new yet.
    pub fn look(&mut self, now: Now) -> Came {
        let not_in = |ids: &[String], others: &[String]| {
            let ids = ids.iter().filter(|id| !others.contains(id));
            ids.cloned().collect::<Vec<_>>()
        };
        let mut came = Came {
            asks: not_in(&now.asks, &self.asks),
            over: not_in(&self.asks, &now.asks),
            ..Came::default()
        };
        self.asks = now.asks;
        let was_at_work = std::mem::replace(&mut self.at_work, now.at_work);
        if now.seen {
            self.known = now.words;
            came.asks.clear();
        }
        if now.at_work {
            return came;
        }
        let known = std::mem::replace(&mut self.known, now.words);
        let stopped = std::mem::take(&mut self.stopped);
        if !now.seen && !stopped {
            came.said = now.words.saturating_sub(known);
            came.broke_off = was_at_work && now.failed;
        }
        came
    }
}
