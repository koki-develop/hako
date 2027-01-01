//! The notices of macOS that say what is new in a conversation nobody looks at: which
//! there are, and which go away again. What is new is for `news.rs` to say. No Tauri
//! types.

mod platform;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

pub use platform::hear_of_presses;

/// How long quitting waits for the notices that are of no use after it to be gone.
const END: Duration = Duration::from_millis(500);
/// The same for all that is still to be shown or removed as the next Hako takes over: each
/// waits for macOS.
const SHOWN: Duration = Duration::from_secs(5);

/// What the IDs start with. macOS keeps them, also for the Hako that starts next.
const SAID: &str = "said";
const ASKS: &str = "asks";

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    /// macOS has one with each ID, and shows a new one in the place of it.
    pub id: String,
    pub title: String,
    pub body: String,
}

/// The ID of the notice of the last thing that the Bot said.
pub fn of_words(bot: &str) -> String {
    format!("{SAID}/{bot}")
}

/// The ID of the notice of what the Bot, or a worker of it, waits for an answer to.
pub fn of_question(bot: &str, question: &str) -> String {
    format!("{ASKS}/{bot}/{question}")
}

fn is_of_a_question(id: &str) -> bool {
    id.split('/').next() == Some(ASKS)
}

/// The Bot that the notice with this ID is of.
pub fn bot_of(id: &str) -> Option<&str> {
    let mut parts = id.split('/');
    let kind = parts.next()?;
    parts.next().filter(|_| [SAID, ASKS].contains(&kind))
}

#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// There is something new. Its notice takes the place of the one before.
    New(Notice),
    /// The user saw what these were about, or nobody waits for an answer any more.
    Over(Vec<String>),
}

/// Where the notices go, which is macOS. All of it waits until it is done.
trait Center {
    /// Asks the user whether Hako may show notices, unless they said. Does not wait for
    /// what they say.
    fn ask(&self);
    fn may_show(&self) -> bool;
    fn show(&self, notice: &Notice);
    fn remove(&self, ids: &[String]);
    /// The IDs of the ones that are there.
    fn all(&self) -> Vec<String>;
}

enum Task {
    Ask,
    /// Shows it, if this is still its number in `new`.
    Show(Notice, u64),
    Remove(Vec<String>),
    RemoveQuestions,
    /// Says so once all before it is done.
    Tell(Sender<()>),
    End(Sender<()>),
}

/// The numbers of the ones to show, by their IDs, until they are.
#[derive(Default)]
struct New {
    numbers: HashMap<String, u64>,
    last: u64,
}

/// Shows and removes notices, one after the other in the order they were told of.
pub struct Notices {
    tasks: Sender<Task>,
    new: Arc<Mutex<New>>,
    /// Whether there can be one of a question that this Hako could be asked.
    may_ask: AtomicBool,
}

impl Notices {
    /// Of this Mac.
    ///
    /// Those of the questions that the Hako before asked are removed, as no answer goes to
    /// that, unless this one took over what it had.
    pub fn start(took_over: bool) -> Notices {
        let (notices, tasks) = Notices::new(took_over);
        if !took_over {
            notices.have_done(Task::RemoveQuestions);
        }
        let new = Arc::clone(&notices.new);
        thread::spawn(move || work(&platform::OfTheMac, tasks, &new));
        notices
    }

    fn new(may_ask: bool) -> (Notices, Receiver<Task>) {
        let (tasks, asked) = mpsc::channel();
        let notices = Notices {
            tasks,
            new: Arc::default(),
            may_ask: may_ask.into(),
        };
        (notices, asked)
    }

    /// Has macOS ask the user whether Hako may show notices, unless they said.
    pub fn ask(&self) {
        self.have_done(Task::Ask);
    }

    pub fn tell(&self, told: Told) {
        // Also while it is told on, which keeps the order.
        let mut new = self.new.lock().unwrap_or_else(PoisonError::into_inner);
        self.have_done(match told {
            Told::New(notice) => {
                if is_of_a_question(&notice.id) {
                    self.may_ask.store(true, Ordering::Relaxed);
                }
                new.last += 1;
                let number = new.last;
                new.numbers.insert(notice.id.clone(), number);
                Task::Show(notice, number)
            }
            Told::Over(ids) => {
                for id in &ids {
                    new.numbers.remove(id);
                }
                Task::Remove(ids)
            }
        });
    }

    /// The next Hako takes over, which knows nothing of what is still to be shown or removed.
    pub fn finish(&self) {
        let (tell, told) = mpsc::channel();
        self.have_done(Task::Tell(tell));
        if told.recv_timeout(SHOWN).is_err() {
            log::error!("not all of the notices were shown or removed in time");
        }
    }

    /// No answer goes to what the Hako before asked after all.
    pub fn remove_questions(&self) {
        self.have_done(Task::RemoveQuestions);
    }

    /// Hako quits, and nobody can answer a question any more. What was said stays.
    ///
    /// macOS is asked only when there can be one, as a busy Mac takes long to answer. Those of
    /// the Hako before are gone by now, or for the next one to remove.
    pub fn end(&self) {
        if !self.may_ask.load(Ordering::Relaxed) {
            return;
        }
        let (tell, told) = mpsc::channel();
        self.have_done(Task::End(tell));
        if told.recv_timeout(END).is_err() {
            log::error!("the notices of the questions were not gone in time");
        }
    }

    fn have_done(&self, task: Task) {
        // It works until Hako quits.
        let _ = self.tasks.send(task);
    }
}

fn work(center: &impl Center, tasks: impl IntoIterator<Item = Task>, new: &Mutex<New>) {
    let remove_questions = || {
        let mut ids = center.all();
        ids.retain(|id| is_of_a_question(id));
        center.remove(&ids);
    };
    for task in tasks {
        match task {
            Task::Ask => center.ask(),
            Task::Show(notice, number) => {
                let may_show = center.may_show();
                // After it, as that takes a moment.
                let mut new = new.lock().unwrap_or_else(PoisonError::into_inner);
                let is_wanted = new.numbers.get(&notice.id) == Some(&number);
                if is_wanted {
                    new.numbers.remove(&notice.id);
                }
                drop(new);
                match (is_wanted, may_show) {
                    (true, true) => center.show(&notice),
                    (true, false) => log::info!("a notice did not show, as Hako may not"),
                    _ => {}
                }
            }
            Task::Remove(ids) => center.remove(&ids),
            Task::RemoveQuestions => remove_questions(),
            Task::Tell(tell) => {
                let _ = tell.send(());
            }
            Task::End(tell) => {
                remove_questions();
                let _ = tell.send(());
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// A macOS where something can come `meanwhile`, as it is asked whether Hako may.
    struct Fake<'a> {
        may: bool,
        there: RefCell<Vec<Notice>>,
        shown: RefCell<Vec<String>>,
        meanwhile: &'a dyn Fn(),
    }

    impl Fake<'_> {
        fn new(may: bool) -> Self {
            Fake {
                may,
                there: RefCell::default(),
                shown: RefCell::default(),
                meanwhile: &|| {},
            }
        }

        fn there(&self) -> Vec<String> {
            let there = self.there.borrow();
            there.iter().map(|notice| notice.body.clone()).collect()
        }
    }

    impl Center for Fake<'_> {
        fn ask(&self) {}

        fn may_show(&self) -> bool {
            (self.meanwhile)();
            self.may
        }

        fn show(&self, notice: &Notice) {
            self.remove(std::slice::from_ref(&notice.id));
            self.there.borrow_mut().push(notice.clone());
            self.shown.borrow_mut().push(notice.body.clone());
        }

        fn remove(&self, ids: &[String]) {
            let mut there = self.there.borrow_mut();
            there.retain(|notice| !ids.contains(&notice.id));
        }

        fn all(&self) -> Vec<String> {
            let there = self.there.borrow();
            there.iter().map(|notice| notice.id.clone()).collect()
        }
    }

    fn notice(id: String, body: &str) -> Notice {
        Notice {
            id,
            title: "Hako".into(),
            body: body.into(),
        }
    }

    fn new(id: String, body: &str) -> Told {
        Told::New(notice(id, body))
    }

    #[test]
    fn shows_one_for_what_a_bot_said_and_one_for_each_question() {
        let mac = Fake::new(true);
        let (notices, tasks) = Notices::new(false);
        for told in [
            new(of_words("a"), "1"),
            new(of_words("b"), "2"),
            new(of_question("a", "q"), "3"),
            new(of_question("a", "a/w1/q"), "4"),
            new(of_words("a"), "5"),
            Told::Over(vec![of_question("a", "q"), of_words("b")]),
        ] {
            notices.tell(told);
            work(&mac, tasks.try_iter(), &notices.new);
        }
        assert_eq!(mac.there(), ["4", "5"]);
        assert_eq!(*mac.shown.borrow(), ["1", "2", "3", "4", "5"]);
    }

    #[test]
    fn shows_what_came_after_the_user_saw_the_one_before() {
        let mac = Fake::new(true);
        let (notices, tasks) = Notices::new(false);
        // It gets to all of them only then.
        notices.tell(new(of_words("a"), "1"));
        notices.tell(Told::Over(vec![of_words("a")]));
        notices.tell(new(of_words("a"), "2"));
        work(&mac, tasks.try_iter(), &notices.new);
        assert_eq!(mac.there(), ["2"]);
        assert_eq!(*mac.shown.borrow(), ["2"]);
    }

    #[test]
    fn shows_nothing_when_it_may_not() {
        let mac = Fake::new(false);
        let (notices, tasks) = Notices::new(false);
        notices.tell(new(of_words("a"), "1"));
        work(&mac, tasks.try_iter(), &notices.new);
        assert!(mac.shown.borrow().is_empty());
    }

    #[test]
    fn shows_nothing_that_was_seen_meanwhile() {
        let (notices, tasks) = Notices::new(false);
        let seen = || notices.tell(Told::Over(vec![of_words("a")]));
        let mac = Fake {
            meanwhile: &seen,
            ..Fake::new(true)
        };
        notices.tell(new(of_words("a"), "1"));
        work(&mac, tasks.try_iter(), &notices.new);
        assert!(mac.shown.borrow().is_empty());
    }

    #[test]
    fn has_no_questions_of_a_hako_that_quit() {
        let mac = Fake::new(true);
        let there = |notices: &[(String, &str)]| {
            let notices = notices.iter().map(|(id, body)| notice(id.clone(), body));
            mac.there.replace(notices.collect());
        };
        there(&[(of_words("a"), "1"), (of_question("a", "q"), "2")]);
        let (notices, tasks) = Notices::new(false);
        notices.have_done(Task::RemoveQuestions);
        work(&mac, tasks.try_iter(), &notices.new);
        assert_eq!(mac.there(), ["1"]);

        there(&[(of_question("a", "a/w1/q"), "3"), (of_words("a"), "4")]);
        let (tell, told) = mpsc::channel();
        notices.have_done(Task::End(tell));
        work(&mac, tasks.try_iter(), &notices.new);
        assert_eq!(told.recv(), Ok(()));
        assert_eq!(mac.there(), ["4"]);
    }

    /// What is there of a question and of words once a Hako quit that was told of `told`.
    fn left_by_one_that_quits(took_over: bool, told: Option<Told>) -> Vec<String> {
        let (notices, tasks) = Notices::new(took_over);
        let new = Arc::clone(&notices.new);
        if let Some(told) = told {
            notices.tell(told);
        }
        let mac = thread::spawn(move || {
            let mac = Fake::new(true);
            let there = [(of_question("b", "q"), "1"), (of_words("b"), "2")];
            mac.there
                .replace(there.map(|(id, body)| notice(id, body)).into());
            work(&mac, tasks, &new);
            mac.there()
        });
        notices.end();
        drop(notices);
        mac.join().unwrap()
    }

    #[test]
    fn quitting_leaves_no_question_that_could_be_asked() {
        let question = || Some(new(of_question("a", "q"), "3"));
        assert_eq!(left_by_one_that_quits(false, question()), ["2"]);
        assert_eq!(left_by_one_that_quits(true, None), ["2"]);
    }

    /// The one of a question is there to see that nobody asked macOS.
    #[test]
    fn quitting_asks_macos_nothing_when_no_question_was_asked() {
        let words = Some(new(of_words("a"), "3"));
        assert_eq!(left_by_one_that_quits(false, words), ["1", "2", "3"]);
        assert_eq!(left_by_one_that_quits(false, None), ["1", "2"]);
    }

    #[test]
    fn knows_the_bot_of_a_notice() {
        for (id, bot) in [
            (of_words("a1"), Some("a1")),
            (of_question("a1", "q"), Some("a1")),
            (of_question("a1", "a1/w1/q"), Some("a1")),
            ("other/a1".into(), None),
            (String::new(), None),
        ] {
            assert_eq!(bot_of(&id), bot, "{id}");
        }
    }
}
