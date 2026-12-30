//! Hako Bots, which runs the Claude Code of the Bots: it starts it, hands it
//! lines of JSON, hands on its own, and stops it.
//!
//! It is an app of its own, so that macOS gives the Bots permissions of their
//! own and none of Hako's. The app is made in `src-tauri/bots/`. In here is what
//! runs in it (`app.rs`), and how Hako starts it and talks to it (`outside.rs`).
//!
//! Hako Bots goes on while Hako updates or restarts. So two things stay true:
//!
//! - It says and hears nothing but the messages in [`messages`]. It cannot call
//!   Hako or Tauri, being a package of its own, and has no other way in or out.
//! - What happens has a number, and stays here until whoever asks says that it
//!   can go. After it was away, it asks for what came after the last number it
//!   had. What a Bot has Hako do ([`messages::What::Asks`]) has none, and the Bot waits.
//!   While one Hako takes over from another, it says nothing ([`messages::Ask::Pause`]).

pub mod app;
mod between;
pub mod claude;
mod conversation;
mod conversations;
mod due;
pub mod hooks;
pub mod keep;
mod kept;
mod mcp;
pub mod messages;
mod outside;
mod permissions;
mod process;
pub mod reports;
mod runs;
pub mod settings;
mod workers;
pub mod worktree;

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use between::Between;
pub use between::Sent;
pub use claude::is_known;
use conversation::{Conversation, News};
use conversations::Conversations;
use keep::Keeper;
pub use mcp::{Letter, META, Tool, is_tool, number, tool};
use messages::{Ask, Message, Request, Start, What};
pub use outside::{HakoBots, Over, Paused, Said};
use process::{Output, Processes};
pub use workers::started;
use workers::{Look, Team};

/// Takes requests, from any thread.
#[derive(Clone)]
struct Runner {
    inputs: Sender<Input>,
    processes: Processes,
    keeper: Keeper,
}

impl Runner {
    /// `messages` gets all that the runner says, in order.
    fn new(messages: Sender<Message>) -> Runner {
        let (inputs, received) = channel();
        let processes = Processes::default();
        let keeper = Keeper::default();
        let all = All {
            conversations: Conversations::new(
                processes.clone(),
                keeper.clone(),
                inputs.clone(),
                messages,
            ),
            teams: HashMap::new(),
            between: Between::default(),
        };
        thread::spawn(move || all.run(received));
        Runner {
            inputs,
            processes,
            keeper,
        }
    }

    /// Does not wait for it to be done. Of what is not known, this gets the conversation.
    fn ask(&self, request: Result<Request, String>) {
        // The thread ends only with this process.
        let _ = self.inputs.send(match request {
            Ok(request) => Input::Asked(request),
            Err(conversation) => Input::AskedUnknown { conversation },
        });
    }

    /// Stops every Claude Code, and starts none after that.
    fn end(&self) {
        // First, so that each conversation knows what this cuts off, whatever
        // Claude Code says on its way out.
        let _ = self.inputs.send(Input::End);
        self.processes.end();
        self.keeper.keep_all();
    }
}

/// All that the one thread that has the conversations acts on. As it is one, an
/// answer to [`Ask::CatchUp`] is told between two things that happen, and
/// nothing is told twice or left out.
enum Input {
    Asked(Request),
    /// For something that is not known, in this conversation.
    AskedUnknown {
        conversation: String,
    },
    End,
    /// From the process with this number.
    Came {
        conversation: String,
        process: u64,
        output: Output,
    },
    /// Whether the folder for a worker is in a git repository, or why it is not
    /// for a worker.
    Looked {
        bot: String,
        look: Look,
        found: Result<bool, String>,
    },
}

struct All {
    conversations: Conversations,
    /// The Bots, by the names of their conversations.
    teams: HashMap<String, Team>,
    between: Between,
}

impl All {
    fn run(mut self, inputs: Receiver<Input>) {
        for input in inputs {
            let conversation = match input {
                Input::End => {
                    self.conversations.stop_all();
                    continue;
                }
                Input::Asked(Request { conversation, ask }) => {
                    self.asked(&conversation, ask);
                    conversation
                }
                Input::AskedUnknown { conversation } => {
                    self.conversations.tell_now(&conversation, What::Unknown);
                    continue;
                }
                Input::Came {
                    conversation,
                    process,
                    output,
                } => {
                    if let Some(news) = self.conversations.came(&conversation, process, output) {
                        self.hear(&conversation, news);
                    }
                    conversation
                }
                Input::Looked { bot, look, found } => {
                    if let Some(team) = self.teams.get_mut(&bot) {
                        team.looked(&mut self.conversations, &look, found);
                    }
                    bot
                }
            };
            if let Some((team, _)) = team_of(&mut self.teams, &conversation) {
                team.settle(&mut self.conversations);
            }
            self.between
                .settle(&mut self.teams, &mut self.conversations);
        }
    }

    fn hear(&mut self, name: &str, news: News) {
        let Some((team, worker)) = team_of(&mut self.teams, name) else {
            return;
        };
        if worker.is_some() {
            team.hear(&mut self.conversations, worker, news);
            return;
        }
        let is_cleared = team.is_cleared_by(&news);
        self.between
            .hear(&self.teams, &self.conversations, name, &news);
        if is_cleared {
            self.between.clear(name);
        }
        let Some(team) = self.teams.get_mut(name) else {
            return;
        };
        team.hear(&mut self.conversations, None, news);
        for (question, letter) in team.take_letters() {
            let (teams, conversations) = (&mut self.teams, &mut self.conversations);
            self.between
                .ask(teams, conversations, name, question, letter);
        }
    }

    fn asked(&mut self, name: &str, ask: Ask) {
        if let Ask::Send { line } = &ask
            && claude::said(line).is_some()
        {
            self.said(name, line);
        }
        let team = team_of(&mut self.teams, name);
        let done = match ask {
            Ask::Start(start) => {
                self.start(name, start);
                return;
            }
            Ask::Send { line } => match team {
                Some((team, worker)) => team.send(&mut self.conversations, worker, line),
                None => self.conversations.send(name, line),
            },
            Ask::Answer {
                question,
                done,
                meta,
            } => {
                if let Some((team, None)) = team {
                    team.did(&mut self.conversations, &question, done, meta);
                }
                true
            }
            Ask::MayMessage { question, names } => {
                let (teams, conversations) = (&mut self.teams, &mut self.conversations);
                self.between
                    .may_message(teams, conversations, &question, names);
                true
            }
            Ask::Due(all) => {
                self.between.are_due(name, all);
                true
            }
            Ask::NotReached => {
                self.between
                    .is_stuck(&self.teams, &self.conversations, name);
                true
            }
            Ask::Choose(choice) => match team {
                Some((team, worker)) => team.choose(&mut self.conversations, worker, choice),
                None => self.conversations.choose(name, choice),
            },
            Ask::Stop => {
                let is_worker = matches!(team, Some((_, Some(_))));
                if let Some((team, None)) = team {
                    team.stop(&mut self.conversations);
                }
                // It is being deleted, also one that never ran.
                if !is_worker {
                    self.between.delete(&self.teams, &self.conversations, name);
                }
                self.conversations.stop(name)
            }
            Ask::StopOne => self.conversations.stop(name),
            Ask::CatchUp { after } => {
                let at = self.conversations.get(name);
                let answer = at.map_or(What::NotRunning, |at| at.catch_up(after));
                self.conversations.tell_now(name, answer);
                true
            }
            Ask::Forget { through } => {
                if let Some(at) = self.conversations.get_mut(name) {
                    at.forget(through);
                }
                true
            }
            Ask::Pause { number } => {
                self.conversations.pause(number);
                true
            }
            Ask::GoOn => {
                self.conversations.go_on();
                true
            }
        };
        if !done {
            self.conversations.tell(name, What::NotRunning);
        }
    }

    /// The user says something to a Bot or a worker, and is about to.
    fn said(&mut self, name: &str, line: &str) {
        self.between.is_seen();
        let is_open = self
            .conversations
            .get(name)
            .is_some_and(Conversation::is_open);
        // As with what a Bot does not know of its workers yet.
        if is_open && !claude::words(line).starts_with('/') {
            self.between.write_quiet(&mut self.conversations, name);
        }
    }

    fn start(&mut self, name: &str, start: Start) {
        if self.conversations.is_running(name) {
            return;
        }
        self.between.starts(name);
        let started = self.conversations.start(name, &start).is_ok();
        if let Some(workers) = &start.workers {
            let team = self
                .teams
                .entry(name.to_string())
                .or_insert_with(|| Team::new(name, &start, workers));
            if started {
                team.started(&mut self.conversations, start);
            }
        }
    }
}

/// The Bot that a conversation is of, and the number of the worker when it is
/// the one of a worker.
fn team_of<'a>(
    teams: &'a mut HashMap<String, Team>,
    conversation: &str,
) -> Option<(&'a mut Team, Option<u64>)> {
    let (bot, worker) = match conversation.rsplit_once("/w") {
        Some((bot, number)) => (bot, Some(number.parse().ok()?)),
        None => (conversation, None),
    };
    teams.get_mut(bot).map(|team| (team, worker))
}
