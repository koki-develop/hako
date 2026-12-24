//! The processes of Claude Code, and the threads that read and write its pipes.

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use crate::claude;
use crate::messages::Start;

/// One that was asked to stop is killed after this. The Agent SDK of Anthropic
/// waits for as long.
pub const PATIENCE: Duration = Duration::from_secs(5);

/// How long to wait before looking again whether one has ended.
const GLANCE: Duration = Duration::from_millis(10);

/// How much of what it wrote to standard error is told, from the end.
const ERROR_LINES: usize = 20;

/// Every Claude Code there is, to end them all without the thread that has the
/// conversations: that one can have much to do first.
#[derive(Clone, Default)]
pub struct Processes(Arc<Mutex<All>>);

#[derive(Default)]
struct All {
    /// No other one starts any more.
    ending: bool,
    children: Vec<Arc<Mutex<Child>>>,
}

pub struct Process {
    child: Arc<Mutex<Child>>,
    lines: Sender<String>,
}

pub enum Output {
    Line(String),
    /// It is at its end, with the last of its standard error.
    Closed(String),
}

impl Processes {
    /// `tell` gets what comes from it, on another thread.
    pub fn start(
        &self,
        start: &Start,
        tell: impl Fn(Output) + Send + 'static,
    ) -> Result<Process, io::Error> {
        let mut all = lock(&self.0);
        if all.ending {
            return Err(io::Error::other("Hako Bots is about to end"));
        }
        let process = Process::start(start, tell)?;
        all.children.retain(runs);
        all.children.push(process.child.clone());
        Ok(process)
    }

    /// Stops all of them, and waits until they have ended.
    pub fn end(&self) {
        let children = {
            let mut all = lock(&self.0);
            all.ending = true;
            all.children.clone()
        };
        children.iter().for_each(ask_to_stop);
        while children.iter().any(runs) {
            thread::sleep(GLANCE);
        }
    }
}

impl Process {
    fn start(start: &Start, tell: impl Fn(Output) + Send + 'static) -> Result<Process, io::Error> {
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
        thread::spawn(move || {
            read_lines(stdout, |line| tell(Output::Line(line)));
            tell(Output::Closed(error.join().unwrap_or_default()));
        });

        Ok(Process {
            child: Arc::new(Mutex::new(child)),
            lines,
        })
    }

    pub fn send(&self, line: String) {
        // The thread that writes is gone when the process is.
        let _ = self.lines.send(line);
    }

    /// Asks it to stop. It stops what it runs first, and does not finish its
    /// answer, as it would if only its input was closed. When it does not stop,
    /// it is killed, and a command that it runs may go on after that.
    pub fn ask_to_stop(&self) {
        ask_to_stop(&self.child);
    }

    /// Waits until it has ended, which it has when it is `Closed`, and says how.
    pub fn end(self) -> String {
        loop {
            // The lock is free in between, for whoever is to kill it.
            match lock(&self.child).try_wait() {
                Ok(Some(status)) => return status.to_string(),
                Ok(None) => {}
                Err(error) => return error.to_string(),
            }
            thread::sleep(GLANCE);
        }
    }
}

fn ask_to_stop(child: &Arc<Mutex<Child>>) {
    {
        let mut child = lock(child);
        if matches!(child.try_wait(), Ok(None)) {
            // SAFETY: kill reads no memory of this process. The ID is still of
            // this child: macOS can give it to another one only once someone
            // has waited for it, which takes the lock.
            unsafe { libc::kill(child.id().cast_signed(), libc::SIGTERM) };
        }
    }
    let child = child.clone();
    thread::spawn(move || {
        thread::sleep(PATIENCE);
        // Does nothing to one that has ended and was waited for.
        let _ = lock(&child).kill();
    });
}

/// Asks one that was started in a group of its own to stop, with all in it.
pub fn stop_group(child: &Child) {
    // SAFETY: killpg reads no memory of this process. The ID is still of this
    // child, as `child` was not waited for.
    unsafe { libc::killpg(child.id().cast_signed(), libc::SIGTERM) };
}

fn runs(child: &Arc<Mutex<Child>>) -> bool {
    matches!(lock(child).try_wait(), Ok(None))
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messages::{Choice, Session};

    /// One that was asked for before the end can come to its turn after it.
    #[test]
    fn starts_none_once_all_are_to_end() {
        let start = Start {
            program: "/bin/cat".into(),
            folder: "/".into(),
            path: String::new(),
            session: Session::New(String::new()),
            runs: Choice::default(),
            arguments: Vec::new(),
            workers: None,
            keep: None,
        };
        let processes = Processes::default();
        assert!(processes.start(&start, |_| {}).is_ok());
        processes.end();
        assert!(processes.start(&start, |_| {}).is_err());
    }
}
