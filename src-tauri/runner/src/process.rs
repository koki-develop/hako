//! One process of Claude Code, and the threads that read and write its pipes.

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::Duration;

use crate::claude;
use crate::messages::Start;

/// One that was asked to stop is killed after this. The Agent SDK of Anthropic
/// waits for as long.
const PATIENCE: Duration = Duration::from_secs(5);

/// How much of what it wrote to standard error is told, from the end.
const ERROR_LINES: usize = 20;

pub struct Process {
    child: Child,
    lines: Sender<String>,
    tell: Arc<dyn Fn(Output) + Send + Sync>,
}

pub enum Output {
    Line(String),
    /// It had the time to stop. This comes after `Closed` when it did.
    Late,
    /// It is at its end, with the last of its standard error.
    Closed(String),
}

impl Process {
    /// `tell` gets what comes from it, on another thread.
    pub fn start(
        start: &Start,
        tell: impl Fn(Output) + Send + Sync + 'static,
    ) -> Result<Process, io::Error> {
        let mut child = Command::new(&start.program)
            .args(claude::arguments(start))
            .envs(claude::environment(start))
            .current_dir(&start.folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let (Some(mut stdin), Some(stdout), Some(stderr)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            unreachable!("all three are pipes");
        };

        // On a thread, as it waits while the pipe is full. It fails when the
        // process ends, which the thread that reads tells of.
        let (lines, to_write) = channel::<String>();
        thread::spawn(move || {
            for line in to_write {
                if writeln!(stdin, "{line}")
                    .and_then(|()| stdin.flush())
                    .is_err()
                {
                    return;
                }
            }
        });

        // Read all the time, or the process waits once the pipe is full. Both
        // are at their end once it has ended: Claude Code gives neither to the
        // commands and the servers that it starts.
        let error = thread::spawn(move || last_lines(stderr));
        let tell: Arc<dyn Fn(Output) + Send + Sync> = Arc::new(tell);
        let read = tell.clone();
        thread::spawn(move || {
            read_lines(stdout, |line| read(Output::Line(line)));
            read(Output::Closed(error.join().unwrap_or_default()));
        });

        Ok(Process { child, lines, tell })
    }

    pub fn send(&self, line: String) {
        // The thread that writes is gone when the process is.
        let _ = self.lines.send(line);
    }

    /// Asks it to stop. It stops what it runs first, and does not finish its
    /// answer, as it would if only its input was closed. [`Output::Late`] comes
    /// when it is to be killed.
    pub fn ask_to_stop(&self) {
        // SAFETY: kill reads no memory of this process. The ID is still of this
        // child, as `end` alone lets macOS give it to another one.
        unsafe { libc::kill(self.child.id().cast_signed(), libc::SIGTERM) };
        let tell = self.tell.clone();
        thread::spawn(move || {
            thread::sleep(PATIENCE);
            tell(Output::Late);
        });
    }

    /// A command that it runs may go on after this.
    pub fn kill(&mut self) {
        let _ = self.child.kill();
    }

    /// Waits until it has ended, which it has when it is `Closed`, and says how.
    pub fn end(mut self) -> String {
        match self.child.wait() {
            Ok(status) => status.to_string(),
            Err(error) => error.to_string(),
        }
    }
}

fn read_lines(from: impl Read, mut each: impl FnMut(String)) {
    let mut from = BufReader::new(from);
    let mut line = Vec::new();
    while from.read_until(b'\n', &mut line).is_ok_and(|read| read > 0) {
        if line.ends_with(b"\n") {
            line.pop();
        }
        each(String::from_utf8_lossy(&line).into_owned());
        line.clear();
    }
}

fn last_lines(from: impl Read) -> String {
    let mut last = VecDeque::new();
    read_lines(from, |line| {
        if last.len() == ERROR_LINES {
            last.pop_front();
        }
        last.push_back(line);
    });
    Vec::from(last).join("\n")
}
