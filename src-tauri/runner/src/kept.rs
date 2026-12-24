//! What happened in a conversation, by number, until it is forgotten.

use std::collections::VecDeque;

use crate::messages::{Event, Numbered};

#[derive(Default)]
pub struct Kept {
    events: VecDeque<Numbered>,
    newest: u64,
    forgotten: u64,
    /// The numbers of the pieces of what is being written, and who writes it: the
    /// agent of the tool with this ID, or the one the conversation is with.
    pieces: Vec<(u64, Option<String>)>,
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

    /// Adds a piece of what is being written.
    pub fn add_piece(&mut self, event: Event, by: Option<String>) -> Numbered {
        let numbered = self.add(event);
        self.pieces.push((numbered.number, by));
        numbered
    }

    /// The whole is there now, and has all that was in the pieces.
    pub fn drop_pieces(&mut self, by: Option<&str>) {
        let is_of = |(_, of): &mut (u64, Option<String>)| of.as_deref() == by;
        let dropped: Vec<u64> = self.pieces.extract_if(.., is_of).map(|(n, _)| n).collect();
        if !dropped.is_empty() {
            self.events
                .retain(|event| dropped.binary_search(&event.number).is_err());
        }
    }

    pub fn after(&self, number: u64) -> Vec<Numbered> {
        let known = self.events.partition_point(|event| event.number <= number);
        self.events.range(known..).cloned().collect()
    }

    pub fn forget(&mut self, through: u64) {
        let known = self.events.partition_point(|event| event.number <= through);
        self.events.drain(..known);
        self.pieces.retain(|(number, _)| *number > through);
        self.forgotten = self.forgotten.max(through.min(self.newest));
    }

    pub fn newest(&self) -> u64 {
        self.newest
    }

    /// The highest number that was forgotten. Pieces that were dropped do not count.
    pub fn forgotten(&self) -> u64 {
        self.forgotten
    }
}
