//! Which model a conversation has, and how much effort it makes.
//!
//! Claude Code takes these over from its settings by itself only when a conversation
//! is new. A resumed one goes on with the model it had, and what it is told to go
//! back to is the default of the account, not of the settings. So what was not
//! chosen is looked up in the settings and set, each time.

use std::collections::HashMap;

use std::mem;

use crate::claude::{self, Runs};
use crate::messages::{Choice, Event, Session, Start};

pub struct Running {
    choice: Choice,
    step: Step,
    /// Whether another choice came while one was being set, which is to end first.
    again: bool,
    /// The number of what was asked last. An answer to anything before it is
    /// outdated.
    asked: u64,
    /// Whether an effort was set, so that the settings do not count by themselves.
    effort_set: bool,
    told: Option<Event>,
    /// The IDs of the models, by their names in the settings.
    models: HashMap<String, String>,
}

/// What is done with the next answer. Each waits for the one before, as Claude Code
/// does not answer in order.
#[derive(Clone, Copy, PartialEq)]
enum Step {
    /// The settings are known, to set the model.
    Model,
    ModelIsSet,
    /// The model is known, to set the effort.
    Effort,
    EffortIsSet,
    Tell,
}

impl Running {
    /// How it starts, before it is asked anything.
    pub fn of(start: &Start) -> Running {
        let by_itself = matches!(start.session, Session::New(_)) || start.runs.model.is_some();
        Running {
            choice: start.runs.clone(),
            step: if by_itself { Step::Tell } else { Step::Model },
            again: false,
            asked: 0,
            effort_set: start.runs.effort.is_some(),
            told: None,
            models: HashMap::new(),
        }
    }

    /// Whether something is still to be set, which what is said waits for.
    pub fn is_setting(&self) -> bool {
        self.step != Step::Tell
    }

    /// What it runs with is told in any case then, also when nothing changes: whoever
    /// chose expects the choice, and the settings can have the last word.
    pub fn choose(&mut self, choice: Choice) -> Option<String> {
        self.choice = choice;
        self.told = None;
        self.again = matches!(self.step, Step::ModelIsSet | Step::EffortIsSet);
        if self.again {
            return None;
        }
        self.step = Step::Model;
        // Nothing was asked before it began, and it goes by the choice then.
        (self.asked > 0).then(|| self.ask())
    }

    /// It has read its settings now, and says which models there are.
    pub fn begin(&mut self, models: HashMap<String, String>) -> String {
        self.models = models;
        self.ask()
    }

    pub fn ask(&mut self) -> String {
        self.asked += 1;
        claude::runs_question(self.asked)
    }

    /// What to send next, and what there is to tell.
    pub fn answered(&mut self, number: u64, runs: Option<Runs>) -> (Option<String>, Option<Event>) {
        if number != self.asked {
            return (None, None);
        }
        if matches!(self.step, Step::ModelIsSet | Step::EffortIsSet) {
            self.step = match self.step {
                _ if mem::take(&mut self.again) => Step::Model,
                Step::ModelIsSet => Step::Effort,
                _ => Step::Tell,
            };
            return (Some(self.ask()), None);
        }
        let Some(runs) = runs else {
            // What is said is not to wait for it.
            self.step = Step::Tell;
            return (None, None);
        };
        if self.step == Step::Model {
            let model = self.choice.model.as_deref();
            let model = model.unwrap_or_else(|| runs.in_settings.model());
            // Claude Code notes each change down in the conversation, for Claude to
            // read, also when it is none.
            if self.models.get(model) != Some(&runs.model) {
                self.step = Step::ModelIsSet;
                self.asked += 1;
                return (Some(claude::set_model(self.asked, model)), None);
            }
            self.step = Step::Effort;
        }
        if self.step == Step::Effort && (self.effort_set || self.choice.effort.is_some()) {
            let effort = self.choice.effort.as_deref();
            let effort = effort.or_else(|| runs.in_settings.effort(&runs.model));
            self.effort_set = true;
            self.step = Step::EffortIsSet;
            self.asked += 1;
            return (Some(claude::set_effort(self.asked, effort)), None);
        }
        self.step = Step::Tell;
        let Runs { model, effort, .. } = runs;
        let now = Some(Event::Runs { model, effort });
        if self.told == now {
            return (None, None);
        }
        self.told.clone_from(&now);
        (None, now)
    }
}
