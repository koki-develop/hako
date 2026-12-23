//! Runs the Claude Code of the Bots: starts it, hands it lines of JSON, hands
//! on its own, and stops it.
//!
//! This is to go on in a process of its own while Hako updates, later and as it
//! is. So two things stay true:
//!
//! - It says and hears nothing but the messages in [`messages`]. It cannot call
//!   Hako or Tauri, being a package of its own, and has no other way in or out.
//! - What happens has a number, and stays here until whoever asks says that it
//!   can go. After it was away, it asks for what came after the last number it
//!   had.
//!
//! It stops Claude Code when it is asked to and not when nobody listens. To
//! stop it as Hako quits is for Hako to ask.

mod claude;
mod conversation;
mod kept;
pub mod messages;
mod process;

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use conversation::Conversation;
use messages::{Ask, Message, Request, Start, What};
use process::{Output, Process};

/// Takes requests, from any thread.
#[derive(Clone)]
pub struct Runner {
    inputs: Sender<Input>,
}

impl Runner {
    /// `messages` gets all that the runner says, in order.
    pub fn new(messages: Sender<Message>) -> Runner {
        let (inputs, received) = channel();
        let all = All {
            conversations: HashMap::new(),
            processes: 0,
            inputs: inputs.clone(),
            messages,
        };
        thread::spawn(move || all.run(received));
        Runner { inputs }
    }

    /// Does not wait for it to be done.
    pub fn ask(&self, request: Request) {
        // The thread ends only with this process.
        let _ = self.inputs.send(Input::Asked(request));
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
    processes: u64,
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
        self.processes += 1;
        *process = self.processes;
        let number = self.processes;
        let inputs = self.inputs.clone();
        let conversation = name.to_string();
        match Process::start(start, move |output| {
            let _ = inputs.send(Input::Came {
                conversation: conversation.clone(),
                process: number,
                output,
            });
        }) {
            Ok(started) => {
                at.started(started);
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
