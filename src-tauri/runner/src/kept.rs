//! What happened in a conversation, by number, until it is forgotten.

use std::collections::VecDeque;

use crate::messages::{Event, Numbered};

#[derive(Default)]
pub struct Kept {
    events: VecDeque<Numbered>,
    newest: u64,
}

impl Kept {
    pub fn add(&mut self, event: Event) -> Numbered {
        self.newest += 1;
        let numbered = Numbered {
            number: self.newest,
            event,
        };
        self.events.push_back(numbered.clone());
        numbered
    }

    pub fn after(&self, number: u64) -> Vec<Numbered> {
        let known = self.events.partition_point(|event| event.number <= number);
        self.events.range(known..).cloned().collect()
    }

    pub fn forget(&mut self, through: u64) {
        let known = self.events.partition_point(|event| event.number <= through);
        self.events.drain(..known);
    }

    pub fn newest(&self) -> u64 {
        self.newest
    }

    /// The highest number that was forgotten.
    pub fn forgotten(&self) -> u64 {
        self.newest - self.events.len() as u64
    }
}
