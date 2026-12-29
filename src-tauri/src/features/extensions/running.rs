//! Running the script of an extension, in a process of its own: the executable of Hako,
//! started with [`ARGUMENT`], which becomes the script. What the script writes goes to files
//! that nobody else can open, and not through pipes: it can write as much as it likes, and
//! goes on when Hako is gone, as with `nohup`. No Tauri types.

use std::ffi::{OsStr, OsString};
use std::fs::{File, OpenOptions};
use std::io;
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;
use std::time::Duration;

use libc::pid_t;

use super::platform::{self, Stays};

/// What Hako is started with to become a script, followed by the script and what it is
/// started with. It comes first: what the user typed comes after it, and could be anything.
const ARGUMENT: &str = "--run-extension";

/// What a process that could not become the script ends with: as a shell does, and as no
/// script does.
const NOT_STARTED: i32 = 126;
const CANNOT_LET_GO: i32 = 125;

/// Where commands are looked for: those of Homebrew, on Macs with Apple silicon and with
/// Intel, and those of macOS. An app that the Finder opened has the last alone.
const PATH: &str = "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin";

/// An app has none, and without one bash takes 「あ」 for three letters.
const LANGUAGE: &str = "en_US.UTF-8";

/// No answer is longer. One that is goes on without its end, and is not read as one.
const LONGEST_ANSWER: usize = 8 * 1024 * 1024;

/// How far from the end of what went wrong its last line is looked for.
const LONGEST_LINE: usize = 4 * 1024;

/// Why there is no answer.
#[derive(Debug)]
pub enum Failure {
    /// There was no process for it.
    NotRun(io::Error),
    /// The process did not become the script.
    NotStarted(Stays),
    /// The script failed, with the last line it wrote about it, if it wrote any.
    Failed(ExitStatus, Option<String>),
    TimedOut,
    /// Nobody waits for the answer any more.
    Stopped,
}

/// Stops a script, before it starts or while it runs.
#[derive(Clone, Default)]
pub struct Stop(Arc<Mutex<Running>>);

#[derive(Default)]
struct Running {
    stopped: bool,
    /// The number of its group, while that is its own.
    group: Option<pid_t>,
}

impl Stop {
    pub fn stop(&self) {
        let mut running = self.lock();
        running.stopped = true;
        if let Some(group) = running.group {
            platform::end_group(group);
        }
    }

    #[cfg(test)]
    pub fn is_stopped(&self) -> bool {
        self.lock().stopped
    }

    fn lock(&self) -> MutexGuard<'_, Running> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The command that starts `hako` to become `script`, a path from `folder`.
pub fn command(hako: &Path, folder: &Path, script: &Path, arguments: &[String]) -> Command {
    let mut command = Command::new(hako);
    command
        .arg(ARGUMENT)
        .arg(Path::new(".").join(script))
        .args(arguments)
        .current_dir(folder)
        .env("PATH", PATH)
        .env("LANG", LANGUAGE);
    command
}

/// Becomes the script this process was started to become, if it was. When that failed, it
/// gives what the process is to end with.
pub fn become_if_asked(arguments: impl Iterator<Item = OsString>) -> Option<i32> {
    let mut arguments = arguments.skip(1);
    if arguments.next().as_deref() != Some(OsStr::new(ARGUMENT)) {
        return None;
    }
    let stays = arguments.next().map_or(Stays::NotStarted, |script| {
        platform::become_script(&script, &arguments.collect::<Vec<_>>())
    });
    Some(match stays {
        Stays::NotStarted => NOT_STARTED,
        Stays::CannotLetGo => CANNOT_LET_GO,
    })
}

/// Runs the command until it ends, and gives what it wrote. With a limit, what it started
/// ends with it, unless that left its group.
pub fn run(mut command: Command, limit: Option<Duration>, stop: &Stop) -> Result<Vec<u8>, Failure> {
    let failed = Failure::NotRun;
    let answer = file().map_err(failed)?;
    let trouble = file().map_err(failed)?;
    command
        .stdin(Stdio::null())
        .stdout(answer.try_clone().map_err(failed)?)
        .stderr(trouble.try_clone().map_err(failed)?)
        .process_group(0);
    let (mut process, group) = {
        let mut running = stop.lock();
        if running.stopped {
            return Err(Failure::Stopped);
        }
        let process = command.spawn().map_err(failed)?;
        let group = process.id() as pid_t;
        running.group = Some(group);
        (process, group)
    };

    let timed_out = match limit {
        Some(limit) => !ends_within(group, limit),
        None => {
            platform::wait_for_end(group);
            false
        }
    };
    let stopped = {
        let mut running = stop.lock();
        // The number can be that of another one once this one is waited for below.
        running.group = None;
        if limit.is_some() {
            platform::end_group(group);
        }
        running.stopped
    };
    let status = process.wait().map_err(failed)?;
    if stopped {
        Err(Failure::Stopped)
    } else if timed_out {
        Err(Failure::TimedOut)
    } else if status.success() {
        read(&answer, 0, LONGEST_ANSWER).map_err(failed)
    } else {
        Err(match status.code() {
            Some(NOT_STARTED) => Failure::NotStarted(Stays::NotStarted),
            Some(CANNOT_LET_GO) => Failure::NotStarted(Stays::CannotLetGo),
            _ => Failure::Failed(status, last_line(&trouble)),
        })
    }
}

fn ends_within(process: pid_t, limit: Duration) -> bool {
    let (tell, told) = mpsc::channel();
    thread::spawn(move || {
        platform::wait_for_end(process);
        // Nobody waits any more when it took too long.
        let _ = tell.send(());
    });
    told.recv_timeout(limit).is_ok()
}

/// A new file that is gone once it is closed, and has no name that others could open.
fn file() -> io::Result<File> {
    let mut name = [0; 16];
    getrandom::fill(&mut name).map_err(io::Error::other)?;
    let path = std::env::temp_dir().join(format!("hako-{:032x}", u128::from_ne_bytes(name)));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    std::fs::remove_file(path)?;
    Ok(file)
}

/// Reads from there on, and leaves the place in the file alone: whatever the script left
/// behind goes on writing at it.
fn read(file: &File, from: u64, longest: usize) -> io::Result<Vec<u8>> {
    let mut written = Vec::new();
    let mut part = [0; 64 * 1024];
    while written.len() < longest {
        match file.read_at(&mut part, from + written.len() as u64) {
            Ok(0) => break,
            Ok(length) => written.extend_from_slice(&part[..length]),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(written)
}

/// The last line with anything in it.
fn last_line(trouble: &File) -> Option<String> {
    let length = trouble.metadata().ok()?.len();
    let from = length.saturating_sub(LONGEST_LINE as u64);
    let written = read(trouble, from, LONGEST_LINE).ok()?;
    String::from_utf8_lossy(&written)
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
pub mod testing {
    use std::io::Write;
    use std::path::PathBuf;

    use super::*;
    use crate::testing::Folder;

    /// Writes a script that can be started. Another process writes it: one that a test
    /// starts meanwhile would have the file open for writing for a moment, and Linux starts
    /// none that is.
    pub fn write_script(path: &Path, script: &str) {
        let mut writer = Command::new("sh")
            .args(["-c", "cat > \"$0\" && chmod +x \"$0\""])
            .arg(path)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = writer.stdin.take().unwrap();
        write!(stdin, "#!/bin/bash\n{script}\n").unwrap();
        drop(stdin);
        assert!(writer.wait().unwrap().success());
    }

    /// What plays Hako and becomes the script, as a test cannot. That Hako does is tested
    /// on its own.
    pub fn hako(folder: &Folder) -> PathBuf {
        let path = folder.join("hako");
        write_script(&path, "shift; exec \"$@\"");
        path
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::os::unix::fs::MetadataExt;
    use std::time::Instant;

    use super::testing::{hako, write_script};
    use super::*;
    use crate::testing::Folder;

    /// Longer than any script here takes, and shorter than the ones that are to be stopped.
    const LIMIT: Option<Duration> = Some(Duration::from_secs(20));
    const SOON: Option<Duration> = Some(Duration::from_millis(300));

    fn prepared(folder: &Folder, script: &str, arguments: &[&str]) -> Command {
        write_script(&folder.join("script.sh"), script);
        let arguments: Vec<_> = arguments.iter().copied().map(str::to_owned).collect();
        command(
            &hako(folder),
            folder.path(),
            Path::new("script.sh"),
            &arguments,
        )
    }

    fn run_script(
        script: &str,
        arguments: &[&str],
        limit: Option<Duration>,
    ) -> Result<String, Failure> {
        let folder = Folder::new();
        run(
            prepared(&folder, script, arguments),
            limit,
            &Stop::default(),
        )
        .map(|written| String::from_utf8(written).unwrap())
    }

    /// What the script says that went wrong.
    fn said(script: &str) -> Option<String> {
        match run_script(script, &[], LIMIT) {
            Err(Failure::Failed(_, said)) => said,
            other => panic!("{other:?}"),
        }
    }

    /// Waits until the file is there, and gives what is in it.
    fn written_to(path: &Path) -> String {
        let started = Instant::now();
        loop {
            match std::fs::read_to_string(path) {
                Ok(written) if written.ends_with('\n') => return written,
                _ => assert!(started.elapsed() < Duration::from_secs(20)),
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// Whether the process is there still, a moment after it was to end.
    fn goes_on(process: &str) -> bool {
        let is_there = || {
            let state = Command::new("ps")
                .args(["-o", "stat=", "-p", process.trim()])
                .output()
                .unwrap();
            let state = String::from_utf8(state.stdout).unwrap();
            !state.trim().is_empty() && !state.starts_with('Z')
        };
        (0..20).all(|_| {
            thread::sleep(Duration::from_millis(10));
            is_there()
        })
    }

    #[test]
    fn hands_the_script_what_was_typed_as_it_is() {
        for typed in [
            "",
            " a  b ",
            "\"; echo x & $(id) `id` \\ ' *",
            "探す 🔍",
            "--run-extension",
            "-n",
            "a\nb",
        ] {
            let written = run_script("printf '%s|%s' \"$#\" \"$1\"", &[typed], LIMIT).unwrap();
            assert_eq!(written, format!("1|{typed}"));
        }
    }

    #[test]
    fn starts_the_script_in_its_folder_with_what_it_needs() {
        let folder = Folder::new();
        let script = "printf '%s\\n' \"$(pwd -P)\" \"$PATH\" \"$HOME\" \"$LANG\"";
        let written = run(prepared(&folder, script, &[]), LIMIT, &Stop::default()).unwrap();
        let home = std::env::var("HOME").unwrap();
        let place = folder.path().canonicalize().unwrap();
        assert_eq!(
            String::from_utf8(written).unwrap(),
            format!("{}\n{PATH}\n{home}\n{LANGUAGE}\n", place.display())
        );
    }

    /// Has [`plays_a_hako_that_becomes_a_script`] become this one.
    const BECOMES: &str = "HAKO_TEST_BECOMES";

    /// Not a test: the ones below start this one again as another process.
    #[test]
    fn plays_a_hako_that_becomes_a_script() {
        let Ok(script) = std::env::var(BECOMES) else {
            return;
        };
        let arguments = ["hako", ARGUMENT, &script, "a \"b\"", ARGUMENT];
        let code = become_if_asked(arguments.map(OsString::from).into_iter());
        std::process::exit(code.unwrap());
    }

    /// The command that starts a Hako that becomes the script in the folder.
    fn becoming(folder: &Folder, script: &str) -> Command {
        let mut hako = Command::new(std::env::current_exe().unwrap());
        hako.args([
            "--exact",
            "features::extensions::running::tests::plays_a_hako_that_becomes_a_script",
            "--nocapture",
        ])
        .env(BECOMES, script)
        .current_dir(folder.path());
        hako
    }

    #[test]
    fn hako_becomes_the_script() {
        let folder = Folder::new();
        write_script(
            &folder.join("script.sh"),
            "printf '<%s>' \"$@\"; yes | head -1; echo \"${PIPESTATUS[0]}\"",
        );
        let command = becoming(&folder, "./script.sh");
        let written = run(command, LIMIT, &Stop::default()).unwrap();
        let written = String::from_utf8(written).unwrap();
        assert!(
            written.ends_with("<a \"b\"><--run-extension>y\n141\n"),
            "{written}"
        );
    }

    /// The permissions the user gave Hako are those of the process that answers for it.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_script_answers_for_itself() {
        let folder = Folder::new();
        write_script(&folder.join("script.sh"), "echo $$ > process; sleep 60");
        let command = becoming(&folder, "./script.sh");
        let stop = Stop::default();
        let running = {
            let stop = stop.clone();
            thread::spawn(move || run(command, LIMIT, &stop))
        };
        let process = written_to(&folder.join("process")).trim().parse().unwrap();
        assert_eq!(platform::answers_for(process), Some(process));
        stop.stop();
        assert!(matches!(running.join().unwrap(), Err(Failure::Stopped)));
        let own = std::process::id() as pid_t;
        assert_ne!(platform::answers_for(own), Some(own));
    }

    #[test]
    fn says_that_a_script_cannot_be_started() {
        let folder = Folder::new();
        std::fs::write(folder.join("plain.sh"), "#!/bin/sh\n").unwrap();
        for script in ["gone.sh", "./plain.sh"] {
            let ended = run(becoming(&folder, script), LIMIT, &Stop::default());
            assert!(
                matches!(ended, Err(Failure::NotStarted(Stays::NotStarted))),
                "{script}: {ended:?}"
            );
        }
    }

    #[test]
    fn a_hako_that_was_not_started_for_a_script_stays_one() {
        for arguments in [
            &["hako"][..],
            &["hako", "--login"],
            &["hako", "x", ARGUMENT],
        ] {
            assert_eq!(become_if_asked(arguments.iter().map(OsString::from)), None);
        }
    }

    #[test]
    fn gives_the_last_line_the_script_wrote_about_its_failure() {
        assert_eq!(
            said("echo first >&2; echo ' last ' >&2; echo >&2; exit 3").as_deref(),
            Some("last")
        );
        assert_eq!(said("echo answer; exit 1"), None);
        assert_eq!(said("kill -9 $$"), None);
        // Of more than is looked at, and with letters that are none.
        assert_eq!(
            said("head -c 100000 /dev/zero | tr '\\0' 'x' >&2; printf '\\n\\xff!' >&2; exit 1")
                .as_deref(),
            Some("\u{fffd}!")
        );
    }

    #[test]
    fn what_a_script_that_does_not_fail_writes_about_itself_is_passed_over() {
        assert_eq!(
            run_script("echo warning >&2; echo answer", &[], LIMIT).unwrap(),
            "answer\n"
        );
    }

    #[test]
    fn a_script_can_write_much_and_reads_nothing() {
        let written = run_script(
            "cat; head -c 3000000 /dev/zero | tee /dev/stderr | tr '\\0' 'x'",
            &[],
            LIMIT,
        );
        assert_eq!(written.unwrap().len(), 3_000_000);
    }

    #[test]
    fn a_pipe_that_closes_early_is_no_trouble() {
        let script = "yes | head -1; echo \"${PIPESTATUS[0]}\"";
        assert_eq!(run_script(script, &[], LIMIT).unwrap(), "y\n141\n");
    }

    #[test]
    fn a_script_that_takes_too_long_ends_with_all_it_started() {
        let folder = Folder::new();
        let command = prepared(&folder, "sleep 60 & echo $! > child; wait", &[]);
        assert!(matches!(
            run(command, SOON, &Stop::default()),
            Err(Failure::TimedOut)
        ));
        assert!(!goes_on(&written_to(&folder.join("child"))));
    }

    #[test]
    fn a_search_does_not_wait_for_what_the_script_leaves_behind() {
        let folder = Folder::new();
        let command = prepared(&folder, "sleep 60 & echo $! > child; echo answer", &[]);
        let started = Instant::now();
        assert_eq!(run(command, LIMIT, &Stop::default()).unwrap(), b"answer\n");
        assert!(started.elapsed() < Duration::from_secs(20));
        assert!(!goes_on(&written_to(&folder.join("child"))));
    }

    #[test]
    fn what_an_action_leaves_behind_goes_on() {
        let folder = Folder::new();
        let command = prepared(&folder, "sleep 60 & echo $! > child; echo answer", &[]);
        assert_eq!(run(command, None, &Stop::default()).unwrap(), b"answer\n");
        let child = written_to(&folder.join("child"));
        assert!(goes_on(&child));
        Command::new("kill").arg(child.trim()).status().unwrap();
    }

    #[test]
    fn what_an_action_leaves_behind_can_go_on_writing() {
        let answer = file().unwrap();
        let mut behind = answer.try_clone().unwrap();
        behind.write_all(b"first ").unwrap();
        assert_eq!(read(&answer, 0, LONGEST_ANSWER).unwrap(), b"first ");
        behind.write_all(b"second").unwrap();
        assert_eq!(read(&answer, 0, LONGEST_ANSWER).unwrap(), b"first second");
    }

    #[test]
    fn a_script_that_is_stopped_ends_with_all_it_started() {
        let folder = Folder::new();
        let command = prepared(&folder, "sleep 60 & echo $! > child; wait", &[]);
        let stop = Stop::default();
        let running = {
            let stop = stop.clone();
            thread::spawn(move || run(command, LIMIT, &stop))
        };
        let child = written_to(&folder.join("child"));
        stop.stop();
        assert!(matches!(running.join().unwrap(), Err(Failure::Stopped)));
        assert!(!goes_on(&child));
        // Nor does it do any harm later.
        stop.stop();
    }

    #[test]
    fn a_script_that_is_stopped_before_it_starts_does_not() {
        let folder = Folder::new();
        let stop = Stop::default();
        stop.stop();
        let command = prepared(&folder, "touch started", &[]);
        assert!(matches!(run(command, LIMIT, &stop), Err(Failure::Stopped)));
        assert!(!folder.join("started").exists());
    }

    #[test]
    fn what_a_script_writes_has_no_name_that_others_could_open() {
        assert_eq!(file().unwrap().metadata().unwrap().nlink(), 0);
    }
}
