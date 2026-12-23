//! Stands in for Hako.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use hako_runner::Runner;
use hako_runner::messages::{
    Ask, Ended, Event, Message, NotStarted, Numbered, Request, Session, Start, What,
};

/// Longer than anything here takes, on a slow Mac too.
const LIMIT: Duration = Duration::from_secs(30);

pub const ID: &str = "6f0c3a0e-3f57-4d2f-8f0e-0f1f3f0c9a11";

/// Hako with one conversation, in a folder of its own.
pub struct Host {
    runner: Runner,
    messages: Receiver<Message>,
    folder: PathBuf,
}

impl Host {
    pub fn new() -> Host {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "hako-runner-test-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let (sender, messages) = channel();
        Host {
            runner: Runner::new(sender),
            messages,
            folder: folder.canonicalize().unwrap(),
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn write(&self, name: &str, text: &str) {
        let path = self.folder.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    pub fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.folder.join(name)).unwrap_or_default()
    }

    pub fn ask(&self, ask: Ask) {
        self.ask_in("bot", ask);
    }

    pub fn ask_in(&self, conversation: &str, ask: Ask) {
        let request = Request {
            conversation: conversation.into(),
            ask,
        };
        let json = serde_json::to_string(&request).unwrap();
        self.runner.ask(serde_json::from_str(&json).unwrap());
    }

    /// The fake one, which does what `script` says (`fake-claude.sh`).
    pub fn fake(&self, script: &str) -> Start {
        self.write("claude.sh", script);
        Start {
            program: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/runner/fake-claude.sh"),
            folder: self.folder.clone(),
            path: "/usr/bin:/bin".into(),
            session: Session::New(ID.into()),
            arguments: Vec::new(),
        }
    }

    pub fn start(&self, script: &str) {
        self.ask(Ask::Start(self.fake(script)));
    }

    pub fn say(&self, id: &str, text: &str) {
        self.ask(Ask::Send {
            line: serde_json::json!({
                "type": "user",
                "message": { "role": "user", "content": text },
                "parent_tool_use_id": null,
                "uuid": id,
            })
            .to_string(),
        });
    }

    /// What the runner says next, of whichever conversation.
    pub fn message(&self) -> Message {
        let message = self
            .messages
            .recv_timeout(LIMIT)
            .expect("the runner says something");
        let json = serde_json::to_string(&message).unwrap();
        serde_json::from_str(&json).unwrap()
    }

    pub fn next(&self) -> What {
        let message = self.message();
        assert_eq!(message.conversation, "bot");
        message.what
    }

    /// The next thing that happens.
    pub fn happens(&self) -> Numbered {
        match self.next() {
            What::Happened(numbered) => numbered,
            other => panic!("{other:?}"),
        }
    }

    /// The first line of Claude Code to come that has this in it.
    pub fn line_with(&self, part: &str) -> Numbered {
        loop {
            let numbered = self.happens();
            match &numbered.event {
                Event::Output { line } if line.contains(part) => return numbered,
                Event::Output { .. } | Event::Started => {}
                other => panic!("{other:?} before {part}"),
            }
        }
    }

    /// The end, after whatever else there is to come.
    pub fn end(&self) -> Ended {
        loop {
            match self.happens().event {
                Event::Ended(ended) => return ended,
                Event::NotStarted(why) => panic!("{why:?}"),
                _ => {}
            }
        }
    }

    pub fn does_not_start(&self) -> NotStarted {
        loop {
            match self.happens().event {
                Event::NotStarted(why) => return why,
                Event::Output { .. } => {}
                other => panic!("{other:?}"),
            }
        }
    }

    /// The answer to a question about all that came after a number: whether it
    /// runs, what is kept, and what waits for an answer.
    pub fn catch_up(&self, after: u64) -> CaughtUp {
        self.ask(Ask::CatchUp { after });
        loop {
            if let What::CaughtUp {
                running,
                newest,
                forgotten,
                kept,
                unanswered,
            } = self.next()
            {
                return CaughtUp {
                    running,
                    newest,
                    forgotten,
                    kept,
                    unanswered,
                };
            }
        }
    }
}

pub struct CaughtUp {
    pub running: bool,
    pub newest: u64,
    pub forgotten: u64,
    pub kept: Vec<Numbered>,
    pub unanswered: Vec<Numbered>,
}

impl Drop for Host {
    fn drop(&mut self) {
        self.ask(Ask::Stop);
        // Until it says that it has ended, or that it had already.
        while let Ok(message) = self.messages.recv_timeout(LIMIT) {
            match message.what {
                What::NotRunning => break,
                What::Happened(Numbered {
                    event: Event::Ended(_) | Event::NotStarted(_),
                    ..
                }) => break,
                _ => {}
            }
        }
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
