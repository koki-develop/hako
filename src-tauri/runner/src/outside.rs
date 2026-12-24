//! Hako Bots as Hako has it: started, asked, and heard.

use std::fmt;
use std::io;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{Sender, channel};
use std::thread;

use crate::app::Why;
use crate::messages::{self, Message, Request, Rest};

/// It runs until this is dropped, which stops every Bot.
pub struct HakoBots {
    to_write: Sender<Write>,
}

enum Write {
    Request(Request),
    Close,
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
            .spawn()?;
        let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            unreachable!("both are pipes");
        };

        // On a thread, as it waits while the pipe is full. It fails when Hako
        // Bot ends, which the thread that reads tells of.
        let (to_write, writes) = channel();
        thread::spawn(move || {
            for write in writes {
                let Write::Request(request) = write else {
                    return;
                };
                if messages::write(&mut stdin, &request).is_err() {
                    return;
                }
            }
        });

        let close = to_write.clone();
        thread::spawn(move || {
            let rest = messages::read_each(stdout, |message| tell(Said::Message(message)));
            let _ = close.send(Write::Close);
            let ended = child.wait();
            tell(Said::Over(match rest {
                Rest::Unknown => Over::UnknownMessage,
                Rest::Closed | Rest::CutOff => Over::of(ended),
            }));
        });

        Ok(HakoBots { to_write })
    }

    /// Does not wait for it to be done. When Hako Bots is over, nothing comes of
    /// it.
    pub fn ask(&self, request: Request) {
        let _ = self.to_write.send(Write::Request(request));
    }
}

impl Drop for HakoBots {
    fn drop(&mut self) {
        // The thread that reads has a sender too, so that it would not be closed
        // by itself.
        let _ = self.to_write.send(Write::Close);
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
