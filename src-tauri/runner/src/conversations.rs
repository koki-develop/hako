//! All conversations, by their names, and what is told of them.

use std::collections::HashMap;
use std::sync::mpsc::Sender;

use crate::Input;
use crate::conversation::{Conversation, News};
use crate::keep::Keeper;
use crate::messages::{Choice, Event, Message, NO_CONVERSATION, NotStarted, Start, What};
use crate::process::{Output, Processes};

pub struct Conversations {
    /// With the number of the process that each had last.
    all: HashMap<String, (u64, Conversation)>,
    /// How many were started, which is the number of the last one.
    started: u64,
    processes: Processes,
    keeper: Keeper,
    pub inputs: Sender<Input>,
    messages: Sender<Message>,
    /// What there is to say once this is to go on, while it is paused.
    kept_back: Option<Vec<Message>>,
}

impl Conversations {
    pub fn new(
        processes: Processes,
        keeper: Keeper,
        inputs: Sender<Input>,
        messages: Sender<Message>,
    ) -> Self {
        Conversations {
            all: HashMap::new(),
            started: 0,
            processes,
            keeper,
            inputs,
            messages,
            kept_back: None,
        }
    }

    pub fn get(&self, name: &str) -> Option<&Conversation> {
        self.all.get(name).map(|(_, at)| at)
    }

    pub fn get_mut(&mut self, name: &str) -> Option<&mut Conversation> {
        self.all.get_mut(name).map(|(_, at)| at)
    }

    pub fn is_running(&self, name: &str) -> bool {
        self.get(name).is_some_and(Conversation::is_running)
    }

    /// Whether the line can get there.
    pub fn send(&mut self, name: &str, line: String) -> bool {
        self.get_mut(name).is_some_and(|at| at.send(line))
    }

    /// Whether it runs, and is not to stop.
    pub fn choose(&mut self, name: &str, choice: Choice) -> bool {
        self.get_mut(name).is_some_and(|at| at.choose(choice))
    }

    /// Whether it runs.
    pub fn stop(&mut self, name: &str) -> bool {
        self.get_mut(name).is_some_and(Conversation::stop)
    }

    /// All that run are to stop.
    pub fn stop_all(&mut self) {
        for (_, at) in self.all.values_mut() {
            at.stop();
        }
    }

    /// Tells it once this is not paused.
    pub fn tell(&mut self, name: &str, what: What) {
        match &mut self.kept_back {
            Some(kept_back) => kept_back.push(Message {
                conversation: name.to_string(),
                what,
            }),
            None => self.tell_now(name, what),
        }
    }

    /// Tells it also while this is paused.
    pub fn tell_now(&self, name: &str, what: What) {
        // Nobody may listen just now. It can be asked for again.
        let _ = self.messages.send(Message {
            conversation: name.to_string(),
            what,
        });
    }

    /// Keeps back what there is to tell from now on.
    pub fn pause(&mut self, number: u64) {
        self.kept_back.get_or_insert_default();
        self.tell_now(NO_CONVERSATION, What::Paused { number });
    }

    pub fn go_on(&mut self) {
        for message in self.kept_back.take().into_iter().flatten() {
            let _ = self.messages.send(message);
        }
    }

    pub fn happened(&mut self, name: &str, event: Event) {
        let (_, at) = self.all.entry(name.to_string()).or_default();
        let what = at.happened(event);
        self.tell(name, what);
    }

    /// Starts one that does not run, and gives back what happened when it did not
    /// start.
    pub fn start(&mut self, name: &str, start: &Start) -> Result<(), Event> {
        self.started += 1;
        let number = self.started;
        let inputs = self.inputs.clone();
        let conversation = name.to_string();
        let started = self.processes.start(start, move |output| {
            let _ = inputs.send(Input::Came {
                conversation: conversation.clone(),
                process: number,
                output,
            });
        });
        match started {
            Ok(process) => {
                let (current, at) = self.all.entry(name.to_string()).or_default();
                *current = number;
                at.started(process, start, &self.keeper);
                Ok(())
            }
            Err(error) => {
                let event = Event::NotStarted(NotStarted::Other(format!(
                    "{} in {}: {error}",
                    start.program.display(),
                    start.folder.display()
                )));
                self.happened(name, event.clone());
                Err(event)
            }
        }
    }

    /// Takes in what comes from the process with this number, and tells of it.
    pub fn came(&mut self, name: &str, process: u64, output: Output) -> Option<News> {
        // The last one can still have something to say once the next one runs.
        let (_, at) = self
            .all
            .get_mut(name)
            .filter(|(current, _)| *current == process)?;
        let (what, news) = at.came(output);
        if let Some(what) = what {
            self.tell(name, what);
        }
        news
    }
}
