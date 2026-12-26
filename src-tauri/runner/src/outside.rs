//! Hako Bots as Hako has it: started, asked, and heard. It is also handed on, to the next
//! Hako that takes the place of this one.

use std::fmt;
use std::fs::File;
use std::io::{self, BufReader};
use std::ops::ControlFlow;
use std::os::fd::OwnedFd;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use crate::app::Why;
use crate::messages::{self, Ask, Message, NO_CONVERSATION, Request, Unknown, What};

/// It runs until this is dropped, which stops every Bot.
pub struct HakoBots {
    /// Nothing closes its input.
    to_write: Sender<ToWrite>,
    pausing: Arc<Mutex<Option<Pausing>>>,
}

enum ToWrite {
    Request(Box<Request>),
    Close,
    /// The input, once all before is written.
    LetGo(Sender<File>),
}

/// The one who reads is to stop at the answer to the [`Ask::Pause`] with this number.
struct Pausing {
    number: u64,
    to: Sender<Read>,
}

/// What the one who reads has.
struct Read {
    stdout: File,
    /// None when another Hako started it.
    child: Option<Child>,
    tell: Tell,
}

type Tell = Box<dyn Fn(Said) + Send>;

/// Hako Bots that keeps back what it has to say, and that nobody reads. Dropped, it ends.
pub struct Paused {
    stdin: File,
    read: Read,
}

#[derive(Debug, PartialEq)]
pub enum Said {
    Message(Message),
    /// The last there is. No conversation runs any more, and a new Hako Bots is
    /// needed for the next one.
    Over(Over),
}

/// How it ended. Its text is for the record, and says nothing of what the Bots
/// work with.
#[derive(Debug, PartialEq)]
pub enum Over {
    Itself(Why),
    /// It said something Hako does not know, as one of another version can.
    UnknownMessage,
    /// Someone else ended it.
    Otherwise(String),
}

impl HakoBots {
    /// `inside` is the executable in Hako.app, and `copy` the one it becomes
    /// (`app.rs`). `tell` gets all that it says, in order, on another thread.
    pub fn start(
        inside: &Path,
        copy: &Path,
        tell: impl Fn(Said) + Send + 'static,
    ) -> io::Result<HakoBots> {
        let mut child = Command::new(inside)
            .arg(copy)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // A panic of its own could have in it what the Bots work with.
            .stderr(Stdio::null())
            // macOS ends the group of an app that it started at login together with the app,
            // and this one is to outlive it.
            .process_group(0)
            .spawn()?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            unreachable!("both are pipes");
        };
        Ok(HakoBots::with(
            OwnedFd::from(stdin).into(),
            Read {
                stdout: OwnedFd::from(stdout).into(),
                child: Some(child),
                tell: Box::new(tell),
            },
        ))
    }

    /// Has one that another Hako started, by its input and its output. It is still paused.
    pub fn taken(
        stdin: OwnedFd,
        stdout: OwnedFd,
        tell: impl Fn(Said) + Send + 'static,
    ) -> HakoBots {
        HakoBots::with(
            stdin.into(),
            Read {
                stdout: stdout.into(),
                child: None,
                tell: Box::new(tell),
            },
        )
    }

    fn with(mut stdin: File, mut read: Read) -> HakoBots {
        // On a thread, as it waits while the pipe is full. It fails when Hako
        // Bot ends, which the thread that reads tells of.
        let (to_write, writes) = channel();
        let is_closed = Arc::new(AtomicBool::new(false));
        let closed = is_closed.clone();
        thread::spawn(move || {
            for each in writes {
                match each {
                    ToWrite::Request(request) => {
                        if messages::write(&mut stdin, &*request).is_err() {
                            return;
                        }
                    }
                    ToWrite::Close => {
                        closed.store(true, Ordering::Release);
                        return;
                    }
                    ToWrite::LetGo(to) => {
                        let _ = to.send(stdin);
                        return;
                    }
                }
            }
        });

        let pausing: Arc<Mutex<Option<Pausing>>> = Arc::default();
        let (pauses, close) = (pausing.clone(), to_write.clone());
        thread::spawn(move || {
            let mut from = BufReader::new(&mut read.stdout);
            let mut to = None;
            let rest = messages::read_some(&mut from, |message| {
                if let What::Paused { number } = message.what
                    && let Some(is) = lock(&pauses).take_if(|is| is.number == number)
                {
                    to = Some(is.to);
                    return ControlFlow::Break(());
                }
                (read.tell)(Said::Message(message));
                ControlFlow::Continue(())
            });
            if let Some(to) = to {
                // Nothing comes after that by itself, so nothing is left in the buffer.
                let _ = to.send(read);
                return;
            }
            let _ = close.send(ToWrite::Close);
            let over = match (rest, &mut read.child) {
                (Err(Unknown), _) => Over::UnknownMessage,
                (Ok(_), Some(child)) => Over::of(child.wait()),
                // Only who started it can tell how it ended.
                (Ok(_), None) if is_closed.load(Ordering::Acquire) => Over::Itself(Why::Closed),
                (Ok(_), None) => Over::Otherwise("it ended".into()),
            };
            if let (Over::UnknownMessage, Some(child)) = (&over, &mut read.child) {
                let _ = child.wait();
            }
            (read.tell)(Said::Over(over));
        });

        HakoBots { to_write, pausing }
    }

    /// Does not wait for it to be done. When Hako Bots is over, nothing comes of
    /// it.
    pub fn ask(&self, request: Request) {
        let _ = self.to_write.send(ToWrite::Request(request.into()));
    }

    /// Has it keep back what it has to say, once all that it was asked for is written. All
    /// that it says until then is told as ever before this is back. When that takes longer
    /// than `patience`, it goes on as before.
    pub fn pause(self, number: u64, patience: Duration) -> Result<Paused, HakoBots> {
        let of_none = |ask| Request {
            conversation: NO_CONVERSATION.into(),
            ask,
        };
        let (to, paused) = channel();
        *lock(&self.pausing) = Some(Pausing { number, to });
        self.ask(of_none(Ask::Pause { number }));
        let read = paused.recv_timeout(patience).or_else(|_| {
            // It can have come just now.
            *lock(&self.pausing) = None;
            paused.recv()
        });
        let Ok(read) = read else {
            self.ask(of_none(Ask::GoOn));
            return Err(self);
        };
        let (to, let_go) = channel();
        let _ = self.to_write.send(ToWrite::LetGo(to));
        match let_go.recv() {
            Ok(stdin) => Ok(Paused { stdin, read }),
            // It ended, which was to be told.
            Err(_) => {
                (read.tell)(Said::Over(Over::Otherwise("it ended".into())));
                Err(self)
            }
        }
    }
}

impl Paused {
    /// The input and the output, for the next Hako.
    pub fn pipes(&self) -> [&File; 2] {
        [&self.stdin, &self.read.stdout]
    }

    /// There is no next Hako after all.
    pub fn go_on(self) -> HakoBots {
        let bots = HakoBots::with(self.stdin, self.read);
        bots.ask(Request {
            conversation: NO_CONVERSATION.into(),
            ask: Ask::GoOn,
        });
        bots
    }
}

fn lock<T>(what: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Drop for HakoBots {
    fn drop(&mut self) {
        // The thread that reads has a sender too, so that it would not be closed
        // by itself.
        let _ = self.to_write.send(ToWrite::Close);
    }
}

impl Over {
    fn of(ended: io::Result<ExitStatus>) -> Over {
        match ended {
            Ok(status) => match status.code().and_then(Why::of) {
                Some(why) => Over::Itself(why),
                None => Over::Otherwise(status.to_string()),
            },
            Err(error) => Over::Otherwise(error.to_string()),
        }
    }
}

impl fmt::Display for Over {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Over::Itself(why) => to.write_str(why.text()),
            Over::UnknownMessage => to.write_str("it said something Hako does not know"),
            Over::Otherwise(how) => to.write_str(how),
        }
    }
}
