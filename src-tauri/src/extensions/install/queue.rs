//! The files the user opened, asked about one after the other. Pure, no Tauri types.

use std::collections::VecDeque;
use std::path::PathBuf;

/// The files, and what is asked about the one whose turn it is.
#[derive(Debug)]
pub struct Queue<A> {
    files: VecDeque<PathBuf>,
    /// Whether Hako can ask yet.
    started: bool,
    turn: Turn<A>,
}

#[derive(Debug)]
enum Turn<A> {
    Nobodys,
    /// A file is looked at.
    Looking,
    Asked(A),
}

impl<A> Default for Queue<A> {
    fn default() -> Queue<A> {
        Queue {
            files: VecDeque::new(),
            started: false,
            turn: Turn::Nobodys,
        }
    }
}

impl<A> Queue<A> {
    pub fn add(&mut self, files: impl IntoIterator<Item = PathBuf>) {
        self.files.extend(files);
    }

    /// Hako can ask from now on. Says whether it has something to ask about.
    pub fn start(&mut self) -> bool {
        self.started = true;
        !self.files.is_empty()
    }

    /// The file to look at now, if it is the turn of one.
    pub fn next(&mut self) -> Option<PathBuf> {
        if !self.started || !matches!(self.turn, Turn::Nobodys) {
            return None;
        }
        let file = self.files.pop_front()?;
        self.turn = Turn::Looking;
        Some(file)
    }

    /// The file was looked at, and this is asked about it.
    pub fn ask(&mut self, about: A) {
        self.turn = Turn::Asked(about);
    }

    pub fn asked(&self) -> Option<&A> {
        match &self.turn {
            Turn::Asked(about) => Some(about),
            Turn::Nobodys | Turn::Looking => None,
        }
    }

    /// Whether it is the turn of a file.
    pub fn is_busy(&self) -> bool {
        !matches!(self.turn, Turn::Nobodys)
    }

    /// The user answered, and it is the turn of the next.
    pub fn answered(&mut self) {
        self.turn = Turn::Nobodys;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn keeps_what_was_opened_until_hako_can_ask() {
        let mut queue: Queue<()> = Queue::default();
        queue.add(files(&["a"]));
        assert_eq!(queue.next(), None);
        assert!(queue.start());
        assert_eq!(queue.next(), Some(PathBuf::from("a")));
    }

    #[test]
    fn has_nothing_to_ask_about_when_no_file_was_opened() {
        let mut queue: Queue<()> = Queue::default();
        assert!(!queue.start());
        assert_eq!(queue.next(), None);
    }

    #[test]
    fn asks_about_one_after_the_other() {
        let mut queue = Queue::default();
        queue.start();
        queue.add(files(&["a", "b"]));
        assert!(!queue.is_busy());
        assert_eq!(queue.next(), Some(PathBuf::from("a")));
        assert_eq!(queue.next(), None, "while it is looked at");
        assert!(queue.is_busy());
        assert_eq!(queue.asked(), None);
        queue.ask("about a");
        assert_eq!(queue.asked(), Some(&"about a"));
        assert_eq!(queue.next(), None, "while it is asked about");
        assert!(queue.is_busy());
        queue.add(files(&["c"]));

        queue.answered();
        assert_eq!(queue.asked(), None);
        assert_eq!(queue.next(), Some(PathBuf::from("b")));
        queue.answered();
        assert_eq!(queue.next(), Some(PathBuf::from("c")));
        queue.answered();
        assert_eq!(queue.next(), None);
        assert!(!queue.is_busy());
    }
}
