//! Hako Bots, which runs the Claude Code of the Bots: it starts it, hands it
//! lines of JSON, hands on its own, and stops it.
//!
//! It is an app of its own, so that macOS gives the Bots permissions of their
//! own and none of Hako's. The app is made in `src-tauri/bots/`. In here is what
//! runs in it (`app.rs`), and how Hako starts it and talks to it (`outside.rs`).
//!
//! Hako Bots is to go on while Hako updates, later. So two things stay true:
//!
//! - It says and hears nothing but the messages in [`messages`]. It cannot call
//!   Hako or Tauri, being a package of its own, and has no other way in or out.
//! - What happens has a number, and stays here until whoever asks says that it
//!   can go. After it was away, it asks for what came after the last number it
//!   had.

pub mod app;
pub mod claude;
mod conversation;
pub mod keep;
mod kept;
mod mcp;
pub mod messages;
mod outside;
mod permissions;
mod process;

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use conversation::Conversation;
use keep::Keeper;
use messages::{Ask, Message, Request, Start, What};
pub use outside::{HakoBots, Over, Said};
use process::{Output, Processes};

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
            conversations: HashMap::new(),
            started: 0,
            processes: processes.clone(),
            keeper: keeper.clone(),
            inputs: inputs.clone(),
            messages,
        };
        thread::spawn(move || all.run(received));
        Runner {
            inputs,
            processes,
            keeper,
        }
    }

    /// Does not wait for it to be done.
    fn ask(&self, request: Request) {
        // The thread ends only with this process.
        let _ = self.inputs.send(Input::Asked(request));
    }

    /// Stops every Claude Code, and starts none after that.
    fn end(&self) {
        self.processes.end();
        self.keeper.keep_all();
    }
}

/// All that the one thread that has the conversations acts on. As it is one, an
/// answer to [`Ask::CatchUp`] is told between two things that happen, and
/// nothing is told twice or left out.
enum Input {
    Asked(Request),
    /// From the process with this number.
    Came {
        conversation: String,
        process: u64,
        output: Output,
    },
}

struct All {
    conversations: HashMap<String, (u64, Conversation)>,
    /// How many were started, which is the number of the last one.
    started: u64,
    processes: Processes,
    keeper: Keeper,
    inputs: Sender<Input>,
    messages: Sender<Message>,
}

impl All {
    fn run(mut self, inputs: Receiver<Input>) {
        for input in inputs {
            let (conversation, what) = match input {
                Input::Asked(Request { conversation, ask }) => {
                    let what = self.asked(&conversation, ask);
                    (conversation, what)
                }
                Input::Came {
                    conversation,
                    process,
                    output,
                } => {
                    // The last one can still have something to say once the next
                    // one runs.
                    let what = self
                        .conversations
                        .get_mut(&conversation)
                        .filter(|(current, _)| *current == process)
                        .and_then(|(_, at)| at.came(output));
                    (conversation, what)
                }
            };
            if let Some(what) = what {
                // Nobody may listen just now. It can be asked for again.
                let _ = self.messages.send(Message { conversation, what });
            }
        }
    }

    /// Does what was asked, and says what there is to tell at once.
    fn asked(&mut self, name: &str, ask: Ask) -> Option<What> {
        if let Ask::Start(start) = ask {
            return self.start(name, &start);
        }
        let Some((_, at)) = self.conversations.get_mut(name) else {
            return Some(What::NotRunning);
        };
        match ask {
            Ask::Start(_) => None,
            Ask::Send { line } => (!at.send(line)).then_some(What::NotRunning),
            Ask::CatchUp { after } => Some(at.catch_up(after)),
            Ask::Forget { through } => {
                at.forget(through);
                None
            }
            Ask::Stop => (!at.stop()).then_some(What::NotRunning),
        }
    }

    fn start(&mut self, name: &str, start: &Start) -> Option<What> {
        let (process, at) = self.conversations.entry(name.to_string()).or_default();
        if at.is_running() {
            return None;
        }
        self.started += 1;
        *process = self.started;
        let number = self.started;
        let inputs = self.inputs.clone();
        let conversation = name.to_string();
        match self.processes.start(start, move |output| {
            let _ = inputs.send(Input::Came {
                conversation: conversation.clone(),
                process: number,
                output,
            });
        }) {
            Ok(started) => {
                at.started(started, start, &self.keeper);
                None
            }
            Err(error) => Some(at.did_not_start(format!(
                "{} in {}: {error}",
                start.program.display(),
                start.folder.display()
            ))),
        }
    }
}
