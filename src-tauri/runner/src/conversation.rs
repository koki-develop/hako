//! One conversation: its process, while it runs, and what happened in it.

use std::mem;
use std::path::PathBuf;

use serde_json::Value;

use crate::claude::{self, Runs, Says, State};
use crate::keep::Keeper;
use crate::kept::Kept;
use crate::messages::{
    Choice, Ended, Event, INITIALIZED, NotStarted, Numbered, Session, Start, Unread, What,
};
use crate::process::{Output, Process};
use crate::runs::Running;

#[derive(Default)]
pub struct Conversation {
    kept: Kept,
    run: Option<Run>,
}

/// What there is to know of a conversation, besides what is told of it.
pub enum News {
    /// It read its settings, and gets what is sent to it.
    Started,
    Says(Says),
    /// What it runs with now.
    Runs(Choice),
    /// It ended, or did not start.
    Over(Event),
}

struct Run {
    process: Process,
    phase: Phase,
    runs: Running,
    /// What was sent before it could go on: not before it is known to have read its
    /// settings, so that no tool runs without what the user does not allow. What the
    /// user says waits also while its model or effort is to change.
    held: Vec<String>,
    at_work: AtWork,
    /// The questions that wait for an answer, by their IDs.
    unanswered: Vec<(String, Numbered)>,
    /// What the runner answered for the tools of Hako, by the IDs of the
    /// questions. Claude Code says each answer once more.
    answered: Vec<String>,
    /// How it was doing when it was asked to stop. It says that all is done
    /// while it stops.
    asked: Option<AtWork>,
    file: Option<File>,
}

/// What keeps the conversation from being deleted, when it is not to be.
struct File {
    keeper: Keeper,
    logs: PathBuf,
    /// The current one. `/clear` makes another.
    session: String,
}

impl File {
    fn keep(&self) {
        self.keeper.keep(&self.logs, &self.session);
    }
}

enum Phase {
    /// It is not known yet whether it could read its settings. This is what it is
    /// to begin with.
    Starting(String),
    Refused(NotStarted),
    Started,
}

#[derive(Clone, Default)]
struct AtWork {
    busy: bool,
    background: bool,
    /// What was said and Claude Code has not got to, by ID. It is `idle` for a
    /// moment before it does.
    unreached: Vec<String>,
}

impl Run {
    fn is_started(&self) -> bool {
        matches!(self.phase, Phase::Started)
    }

    /// Whether what the user says gets to it now.
    fn is_ready(&self) -> bool {
        self.is_started() && !self.runs.is_setting()
    }

    /// Sends what can go now. Another model can take Claude Code long, as it asks
    /// Anthropic about one that it does not know. Only what the user says waits for that:
    /// a stop goes at once, with all that was said before, for it to give that back.
    fn send_held(&mut self) {
        let count = if self.is_ready() {
            self.held.len()
        } else if self.is_started() {
            let last = self
                .held
                .iter()
                .rposition(|line| claude::said(line).is_none());
            last.map_or(0, |at| at + 1)
        } else {
            0
        };
        for line in self.held.drain(..count) {
            self.process.send(line);
        }
    }

    /// Goes on with what it is to run with, and gives what there is to tell.
    fn runs_with(&mut self, number: u64, runs: Option<Runs>) -> Option<Event> {
        let (line, event) = self.runs.answered(number, runs);
        if let Some(line) = line {
            self.process.send(line);
        }
        self.send_held();
        event
    }
}

impl Conversation {
    pub fn is_running(&self) -> bool {
        self.run.is_some()
    }

    pub fn started(&mut self, process: Process, start: &Start, keeper: &Keeper) {
        let file = start.keep.as_ref().map(|keep| {
            for session in &keep.earlier {
                keeper.keep(&keep.logs, session);
            }
            let (Session::New(session) | Session::Resume(session)) = &start.session;
            let file = File {
                keeper: keeper.clone(),
                logs: keep.logs.clone(),
                session: session.clone(),
            };
            file.keep();
            file
        });
        process.send(claude::settings_question());
        self.run = Some(Run {
            process,
            phase: Phase::Starting(claude::initialize(start)),
            runs: Running::of(start),
            held: Vec::new(),
            at_work: AtWork::default(),
            unanswered: Vec::new(),
            answered: Vec::new(),
            asked: None,
            file,
        });
    }

    /// Whether it is done with all it was told, and hears what comes next at once.
    pub fn is_free(&self) -> bool {
        self.run.as_ref().is_some_and(|run| {
            run.is_started()
                && run.asked.is_none()
                && !run.at_work.busy
                && run.at_work.unreached.is_empty()
        })
    }

    /// Whether a command that it left running still runs.
    pub fn has_background(&self) -> bool {
        self.run.as_ref().is_some_and(|run| run.at_work.background)
    }

    /// Whether it waits for an answer of the user.
    pub fn has_asked(&self) -> bool {
        self.run
            .as_ref()
            .is_some_and(|run| !run.unanswered.is_empty())
    }

    /// Answers what it asked of the tools of Hako.
    pub fn answer(&mut self, id: String, answer: &Value) {
        if let Some(run) = &mut self.run {
            run.process.send(claude::answer_of_hako(&id, answer));
            run.answered.push(id);
        }
    }

    /// Whether it runs and is not to stop.
    pub fn is_open(&self) -> bool {
        self.run.as_ref().is_some_and(|run| run.asked.is_none())
    }

    /// Whether it runs, and is not to stop, so that the line can get there. A
    /// question is answered once: the user can see it in two places.
    pub fn send(&mut self, line: String) -> bool {
        let Some(run) = self.run.as_mut().filter(|run| run.asked.is_none()) else {
            return false;
        };
        if let Some(id) = claude::answered(&line) {
            let Some(at) = run.unanswered.iter().position(|(asked, _)| *asked == id) else {
                return true;
            };
            run.unanswered.remove(at);
        }
        run.at_work.unreached.extend(claude::said(&line));
        run.held.push(line);
        run.send_held();
        true
    }

    /// Whether it runs, and is not to stop.
    pub fn choose(&mut self, choice: Choice) -> bool {
        let Some(run) = self.run.as_mut().filter(|run| run.asked.is_none()) else {
            return false;
        };
        if let Some(line) = run.runs.choose(choice) {
            run.process.send(line);
        }
        true
    }

    /// Whether it runs.
    pub fn stop(&mut self) -> bool {
        let Some(run) = &mut self.run else {
            return false;
        };
        if run.asked.is_none() {
            run.asked = Some(run.at_work.clone());
            run.process.ask_to_stop();
        }
        true
    }

    pub fn catch_up(&self, after: u64) -> What {
        What::CaughtUp {
            running: self.is_running(),
            newest: self.kept.newest(),
            forgotten: self.kept.forgotten(),
            kept: self.kept.after(after),
            unanswered: self
                .run
                .iter()
                .flat_map(|run| &run.unanswered)
                .map(|(_, question)| question.clone())
                .collect(),
        }
    }

    pub fn forget(&mut self, through: u64) {
        self.kept.forget(through);
    }

    /// Takes in what comes from the process, and gives what there is to tell, and
    /// what else there is to know.
    pub fn came(&mut self, output: Output) -> (Option<What>, Option<News>) {
        match output {
            Output::Line(line) => self.line(line),
            Output::Closed(error) => match self.closed(error) {
                Some(event) => (Some(self.happened(event.clone())), Some(News::Over(event))),
                None => (None, None),
            },
        }
    }

    fn line(&mut self, line: String) -> (Option<What>, Option<News>) {
        let Some(run) = &mut self.run else {
            return (None, None);
        };
        let says = match Says::read(&line) {
            Some(Says::Settings(settings)) => {
                let started = self.settings(settings);
                let news = started.is_some().then_some(News::Started);
                return (started, news);
            }
            Some(Says::AsksHako(id, message)) => {
                return (None, Some(News::Says(Says::AsksHako(id, message))));
            }
            Some(Says::Runs(number, runs)) => {
                let event = run.runs_with(number, runs);
                let news = match &event {
                    Some(Event::Runs { model, effort }) => Some(News::Runs(Choice {
                        model: Some(model.clone()),
                        effort: effort.clone(),
                    })),
                    _ => None,
                };
                return (event.map(|event| self.happened(event)), news);
            }
            says => says,
        };
        if let Some(id) = claude::answered(&line) {
            if let Some(at) = run.answered.iter().position(|answered| *answered == id) {
                run.answered.swap_remove(at);
                return (None, Some(News::Says(Says::GotAnswer(id))));
            }
            // Only now does it have all that the settings say.
            if id == INITIALIZED {
                run.process.send(run.runs.begin(claude::models(&line)));
            }
        }
        let session = matches!(says, Some(Says::Is(_)))
            .then(|| claude::session(&line))
            .flatten();
        let event = Event::Output { line };
        let numbered = match &says {
            Some(Says::Writes(by)) => self.kept.add_piece(event, by.clone()),
            Some(Says::Wrote(by, _)) => {
                self.kept.drop_pieces(by.as_deref());
                self.kept.add(event)
            }
            _ => self.kept.add(event),
        };
        match &says {
            Some(Says::Is(state)) => {
                run.at_work.busy = *state != State::Idle;
                // What the user wrote to it can have changed it (`/model`).
                if !run.at_work.busy && run.is_ready() && run.asked.is_none() {
                    run.process.send(run.runs.ask());
                }
                if let (Some(file), Some(session)) = (&mut run.file, session) {
                    file.session = session;
                    file.keep();
                }
            }
            Some(Says::Background(runs)) => run.at_work.background = *runs,
            Some(Says::Began(id) | Says::Dropped(id)) => {
                run.at_work.unreached.retain(|said| said != id);
            }
            Some(Says::Asks(id, _)) => run.unanswered.push((id.clone(), numbered.clone())),
            Some(Says::TakesBack(id)) => run.unanswered.retain(|(asked, _)| asked != id),
            _ => {}
        }
        (Some(What::Happened(numbered)), says.map(News::Says))
    }

    fn settings(&mut self, settings: Result<Vec<Unread>, String>) -> Option<What> {
        let run = self.run.as_mut()?;
        let why = match settings {
            Ok(unread) if unread.is_empty() => {
                if let Phase::Starting(begin) = mem::replace(&mut run.phase, Phase::Started) {
                    run.process.send(begin);
                    run.send_held();
                }
                return Some(self.happened(Event::Started));
            }
            Ok(unread) => NotStarted::Settings(unread),
            Err(error) => NotStarted::Other(error),
        };
        // It is told once the process is gone, when it can be started again.
        run.phase = Phase::Refused(why);
        run.process.ask_to_stop();
        None
    }

    fn closed(&mut self, error: String) -> Option<Event> {
        let run = self.run.take()?;
        let status = run.process.end();
        if let Some(file) = &run.file {
            file.keep();
        }
        Some(match run.phase {
            Phase::Refused(why) => Event::NotStarted(why),
            Phase::Starting(_) if run.asked.is_none() => {
                Event::NotStarted(NotStarted::Other(format!("{status}\n{error}")))
            }
            _ => {
                let asked = run.asked.is_some();
                let at_work = run.asked.unwrap_or(run.at_work);
                Event::Ended(Ended {
                    asked,
                    cut_off: at_work.busy || !at_work.unreached.is_empty(),
                    background: at_work.background,
                    status,
                    error,
                })
            }
        })
    }

    pub fn happened(&mut self, event: Event) -> What {
        What::Happened(self.kept.add(event))
    }
}
