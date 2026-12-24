//! One conversation: its process, while it runs, and what happened in it.

use std::mem;
use std::path::PathBuf;

use crate::claude::{self, Says};
use crate::keep::Keeper;
use crate::kept::Kept;
use crate::messages::{Ended, Event, NotStarted, Numbered, Session, Start, Unread, What};
use crate::process::{Output, Process};

#[derive(Default)]
pub struct Conversation {
    kept: Kept,
    run: Option<Run>,
}

struct Run {
    process: Process,
    phase: Phase,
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
    /// It is not known yet whether it could read its settings. What it is to
    /// begin with and what was sent meanwhile wait here, so that no tool runs
    /// without what the user does not allow.
    Starting(Vec<String>),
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
            phase: Phase::Starting(vec![claude::initialize(start)]),
            at_work: AtWork::default(),
            unanswered: Vec::new(),
            answered: Vec::new(),
            asked: None,
            file,
        });
    }

    pub fn did_not_start(&mut self, why: String) -> What {
        self.happened(Event::NotStarted(NotStarted::Other(why)))
    }

    /// Whether it runs, and is not to stop, so that the line can get there.
    pub fn send(&mut self, line: String) -> bool {
        let Some(run) = self.run.as_mut().filter(|run| run.asked.is_none()) else {
            return false;
        };
        if let Some(id) = claude::answered(&line) {
            run.unanswered.retain(|(asked, _)| *asked != id);
        }
        run.at_work.unreached.extend(claude::said(&line));
        match &mut run.phase {
            Phase::Starting(waiting) => waiting.push(line),
            Phase::Refused(_) => {}
            Phase::Started => run.process.send(line),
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

    /// Takes in what comes from the process, and says what there is to tell.
    pub fn came(&mut self, output: Output) -> Option<What> {
        match output {
            Output::Line(line) => self.line(line),
            Output::Closed(error) => self.closed(error),
        }
    }

    fn line(&mut self, line: String) -> Option<What> {
        let run = self.run.as_mut()?;
        let says = match Says::read(&line) {
            Some(Says::Settings(settings)) => return self.settings(settings),
            Some(Says::AsksHako(id, message)) => {
                run.process.send(claude::answer_of_hako(&id, &message));
                run.answered.push(id);
                return None;
            }
            says => says,
        };
        if let Some(id) = claude::answered(&line)
            && let Some(at) = run.answered.iter().position(|answered| *answered == id)
        {
            run.answered.swap_remove(at);
            return None;
        }
        let session = matches!(says, Some(Says::Idle(_)))
            .then(|| claude::session(&line))
            .flatten();
        let numbered = self.kept.add(Event::Output { line });
        match says {
            Some(Says::Idle(idle)) => {
                run.at_work.busy = !idle;
                if let (Some(file), Some(session)) = (&mut run.file, session) {
                    file.session = session;
                    file.keep();
                }
            }
            Some(Says::Background(runs)) => run.at_work.background = runs,
            Some(Says::Reached(id)) => run.at_work.unreached.retain(|said| *said != id),
            Some(Says::Asks(id)) => run.unanswered.push((id, numbered.clone())),
            Some(Says::TakesBack(id)) => run.unanswered.retain(|(asked, _)| *asked != id),
            Some(Says::Settings(_) | Says::AsksHako(..)) | None => {}
        }
        Some(What::Happened(numbered))
    }

    fn settings(&mut self, settings: Result<Vec<Unread>, String>) -> Option<What> {
        let run = self.run.as_mut()?;
        let why = match settings {
            Ok(unread) if unread.is_empty() => {
                if let Phase::Starting(waiting) = mem::replace(&mut run.phase, Phase::Started) {
                    for line in waiting {
                        run.process.send(line);
                    }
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

    fn closed(&mut self, error: String) -> Option<What> {
        let run = self.run.take()?;
        let status = run.process.end();
        if let Some(file) = &run.file {
            file.keep();
        }
        let event = match run.phase {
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
        };
        Some(self.happened(event))
    }

    fn happened(&mut self, event: Event) -> What {
        What::Happened(self.kept.add(event))
    }
}
