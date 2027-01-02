//! One Hako takes the place of another while what works in the AI features goes on: after an
//! update, or when the user has Hako restart. What is handed over is up to the features
//! (`ai::hand_on`), and in here is how the two meet.
//!
//! 1. The one there is listens at a socket of its own, and opens the next with
//!    [`TAKES_ARG`] and where that is.
//! 2. The next one connects before it does anything else. Until then the one there is goes
//!    on as ever.
//! 3. It gives what it has, and the next one says that it could read that.
//! 4. It says that all of it is given, and ends. Only with this does it change hands: when
//!    anything fails before, it goes on, and the next one ends without having touched
//!    anything.
//!
//! What is given has to be read by every later Hako, so it is only added to, and an earlier
//! form stays in `Got`.

mod platform;

use std::fs::{self, File, Permissions};
use std::io::{self, Read, Write};
use std::mem;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use platform::{executable_of, receive, send};

/// What the next Hako is started with, and where it gets what there is after it.
pub const TAKES_ARG: &str = "--takes";

/// How long the next one gets to connect. macOS looks at a new version for a while before
/// it runs that the first time.
const CONNECTS_WITHIN: Duration = Duration::from_secs(30);

/// How long each has to answer the other. The user can do nothing with the features while
/// it takes.
const ANSWERS_WITHIN: Duration = Duration::from_secs(5);

/// How long the next one waits until all is given: the one there is may have to finish
/// something first.
const GIVES_WITHIN: Duration = Duration::from_secs(60);

/// What each of them says besides what is given.
const HAS_PIPES: u8 = b'p';
const HAS_NONE: u8 = b'n';
const READ: u8 = b'r';
const GIVEN: u8 = b'g';

/// What each of the AI features had in the Hako before, by the name of the feature.
pub type Features = Map<String, Value>;

#[derive(Serialize)]
struct Given {
    features: Features,
}

/// An earlier Hako had no other feature than the Bots, and gave what was theirs alone.
#[derive(Deserialize)]
#[serde(untagged)]
enum Got {
    Features { features: Features },
    Bots { ai: Value },
}

/// The same, with the input and the output of what works in one of them.
#[cfg_attr(
    not(feature = "claude-code"),
    allow(dead_code, reason = "there is no AI feature")
)]
pub struct Taken {
    pub features: Features,
    pub pipes: Option<[OwnedFd; 2]>,
}

/// The next Hako, which connected.
pub struct Next(UnixStream);

/// Has `open` open the next Hako, which gets where to connect, and gives it back once it did.
pub fn meet(open: impl FnOnce(&Path) -> Result<Opening, String>) -> Result<Next, String> {
    let listener = Listener::new().map_err(|error| format!("could not listen: {error}"))?;
    let mut opening = open(&listener.path)?;
    let since = Instant::now();
    loop {
        match listener.at.accept() {
            Ok((next, _)) => {
                if is_hako(&next) {
                    let ready = next
                        .set_nonblocking(false)
                        .and_then(|()| next.set_read_timeout(Some(ANSWERS_WITHIN)))
                        .and_then(|()| next.set_write_timeout(Some(ANSWERS_WITHIN)));
                    ready.map_err(|error| error.to_string())?;
                    return Ok(Next(next));
                }
                log::error!("something else than Hako connected to take over");
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            Err(error) => return Err(format!("nobody could connect: {error}")),
        }
        if let Some(why) = opening.failed() {
            return Err(why);
        }
        if since.elapsed() > CONNECTS_WITHIN {
            return Err("the next Hako did not connect in time".into());
        }
        thread::sleep(Duration::from_millis(20));
    }
}

/// What opens the next Hako: `open` is over only once that started, which waits for this one.
pub struct Opening(Option<Child>);

impl From<Child> for Opening {
    fn from(open: Child) -> Opening {
        Opening(Some(open))
    }
}

impl Drop for Opening {
    /// It ends by itself, and is there until someone hears of that.
    fn drop(&mut self) {
        if let Some(mut open) = self.0.take() {
            thread::spawn(move || open.wait());
        }
    }
}

impl Opening {
    /// Why it could not be opened, once that is known.
    fn failed(&mut self) -> Option<String> {
        let open = self.0.as_mut()?;
        let status = open.try_wait().ok()??;
        if status.success() {
            return None;
        }
        let mut why = String::new();
        if let Some(errors) = &mut open.stderr {
            let _ = errors.read_to_string(&mut why);
        }
        Some(format!("{status}: {}", why.trim()))
    }
}

impl Next {
    /// Gives it all, with the pipes there are. After this the next Hako has them, and this
    /// one is to end at once; when it fails, that one ends instead.
    pub fn give(&mut self, features: Features, pipes: Option<[&File; 2]>) -> Result<(), String> {
        let given = serde_json::to_vec(&Given { features }).map_err(|error| error.to_string())?;
        self.gives(&given, pipes)
            .map_err(|error| format!("the next Hako did not take over: {error}"))
    }

    fn gives(&mut self, given: &[u8], pipes: Option<[&File; 2]>) -> io::Result<()> {
        match pipes {
            Some(pipes) => send(&self.0, HAS_PIPES, pipes.map(AsRawFd::as_raw_fd))?,
            None => self.0.write_all(&[HAS_NONE])?,
        }
        let length = given.len() as u64;
        self.0.write_all(&length.to_le_bytes())?;
        self.0.write_all(given)?;
        let mut answer = [0];
        self.0.read_exact(&mut answer)?;
        if answer != [READ] {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.0.write_all(&[GIVEN])
    }

    /// Keeps the connection until this process ended, for the next one to see that.
    pub fn leave_open(self) {
        mem::forget(self);
    }
}

/// Where the Hako before listens, when this one was started to take its place while its
/// AI features go on.
pub fn asked(mut args: impl Iterator<Item = String>) -> Option<PathBuf> {
    args.find(|arg| arg == TAKES_ARG)?;
    args.next().map(PathBuf::from)
}

/// Takes what the Hako before gives, and comes back once that ended. When this fails, the
/// one before goes on, so this one has to end.
pub fn take(from: &Path) -> Result<Taken, String> {
    takes(from).map_err(|error| format!("could not take over from the Hako before: {error}"))
}

fn takes(from: &Path) -> io::Result<Taken> {
    let mut before = UnixStream::connect(from)?;
    before.set_read_timeout(Some(GIVES_WITHIN))?;
    before.set_write_timeout(Some(ANSWERS_WITHIN))?;
    let (has, pipes) = receive(&before)?;
    if (has == HAS_PIPES) != pipes.is_some() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut length = [0; 8];
    before.read_exact(&mut length)?;
    let mut given = Vec::new();
    let length = u64::from_le_bytes(length);
    Read::by_ref(&mut before)
        .take(length)
        .read_to_end(&mut given)?;
    let features = match serde_json::from_slice(&given)? {
        Got::Features { features } => features,
        Got::Bots { ai } => Features::from_iter([("bots".into(), ai)]),
    };
    // Not after this: macOS refuses it once the other end is gone, and by then there is
    // nobody else to go on.
    before.set_read_timeout(Some(ANSWERS_WITHIN))?;
    before.write_all(&[READ])?;
    let mut answer = [0];
    before.read_exact(&mut answer)?;
    if answer != [GIVEN] {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // It ends now, and has the hotkeys and the files until then.
    let _ = before.read(&mut answer);
    Ok(Taken { features, pipes })
}

/// A socket that only this user can connect to, which is gone with this.
struct Listener {
    at: UnixListener,
    path: PathBuf,
}

impl Listener {
    /// In the folder that macOS has for what each user needs for a short time, which nobody
    /// else gets into. The one with Hako's data can be too deep for the path of a socket.
    fn new() -> io::Result<Listener> {
        let mut name = [0; 8];
        getrandom::fill(&mut name).map_err(|error| io::Error::other(error.to_string()))?;
        let name = u64::from_le_bytes(name);
        let path = std::env::temp_dir().join(format!("hako-{name:016x}"));
        let at = UnixListener::bind(&path)?;
        let listener = Listener { at, path };
        fs::set_permissions(&listener.path, Permissions::from_mode(0o600))?;
        listener.at.set_nonblocking(true)?;
        Ok(listener)
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Whether the other end is the executable that this one was started from, which an update
/// may have put another one in the place of.
fn is_hako(other: &UnixStream) -> bool {
    // macOS says of the other one where it is without symbolic links.
    let own = std::env::current_exe().and_then(|own| own.canonicalize());
    let own = own.ok();
    own.is_some() && executable_of(other) == own
}

#[cfg(test)]
mod tests {
    use std::process::{Command, Stdio};

    use serde_json::json;

    use super::*;

    /// Stands in for what opens the next one, which runs in here.
    fn nothing() -> Opening {
        Command::new("true").spawn().unwrap().into()
    }

    /// A pipe, as its two ends.
    fn pipe() -> (File, File) {
        let mut cat = Command::new("cat")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let ends = (cat.stdin.take().unwrap(), cat.stdout.take().unwrap());
        thread::spawn(move || cat.wait());
        (OwnedFd::from(ends.0).into(), OwnedFd::from(ends.1).into())
    }

    /// What `next` makes of it, and the one that it is given by.
    fn meet_with<T: Send + 'static>(
        next: impl FnOnce(PathBuf) -> T + Send + 'static,
    ) -> (Next, thread::JoinHandle<T>) {
        let mut at = None;
        let next = |path: &Path| {
            let path = path.to_path_buf();
            at = Some(thread::spawn(move || next(path)));
            Ok(nothing())
        };
        (meet(next).unwrap(), at.unwrap())
    }

    fn named(features: Value) -> Features {
        serde_json::from_value(features).unwrap()
    }

    #[test]
    fn the_next_one_has_the_pipes_and_what_there_is_to_know() {
        let (stdin, stdout) = pipe();
        // More than fits into the socket at once.
        let much = "あ".repeat(1_000_000);
        let features = named(json!({ "a": much, "b": null }));
        let (mut next, taken) = meet_with(|path| {
            let mode = fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
            (take(&path).unwrap(), path)
        });
        next.give(features.clone(), Some([&stdin, &stdout]))
            .unwrap();
        drop((stdin, stdout, next));
        let (taken, path) = taken.join().unwrap();
        assert_eq!(taken.features, features);
        assert!(!path.exists());

        let [stdin, stdout] = taken.pipes.unwrap();
        for one in [&stdin, &stdout] {
            // SAFETY: it only asks.
            let flags = unsafe { libc::fcntl(one.as_raw_fd(), libc::F_GETFD) };
            assert_eq!(flags & libc::FD_CLOEXEC, libc::FD_CLOEXEC);
        }
        File::from(stdin).write_all(b"goes on").unwrap();
        let mut text = String::new();
        File::from(stdout).read_to_string(&mut text).unwrap();
        assert_eq!(text, "goes on");
    }

    #[test]
    fn nothing_changes_hands_when_the_next_one_cannot_read_it_or_is_gone() {
        let (mut next, _) = meet_with(|path| {
            let mut stream = UnixStream::connect(path).unwrap();
            // Until there is something for it.
            let _ = stream.read(&mut [0]);
        });
        assert!(next.give(Features::new(), None).is_err());

        let (mut next, _) = meet_with(|path| {
            let mut stream = UnixStream::connect(path).unwrap();
            stream.write_all(b"?").unwrap();
            let _ = stream.read_to_end(&mut Vec::new());
        });
        assert!(next.give(Features::new(), None).is_err());
    }

    #[test]
    fn what_a_hako_gave_that_had_nothing_but_the_bots_is_theirs() {
        let (next, taken) = meet_with(|path| take(&path).unwrap());
        let mut next = next.0;
        let given = br#"{"ai":{"talks":{}}}"#;
        let (stdin, stdout) = pipe();
        let pipes = [&stdin, &stdout].map(AsRawFd::as_raw_fd);
        send(&next, HAS_PIPES, pipes).unwrap();
        next.write_all(&(given.len() as u64).to_le_bytes()).unwrap();
        next.write_all(given).unwrap();
        next.read_exact(&mut [0]).unwrap();
        next.write_all(&[GIVEN]).unwrap();
        drop(next);
        let taken = taken.join().unwrap();
        assert_eq!(taken.features, named(json!({ "bots": { "talks": {} } })));
        assert!(taken.pipes.is_some());
    }

    /// The one before gave up, or ended, after the next one had read all.
    #[test]
    fn the_next_one_has_nothing_until_all_is_given() {
        let (next, taken) = meet_with(|path| take(&path).is_err());
        let mut next = next.0;
        next.write_all(&[HAS_NONE]).unwrap();
        next.write_all(&15_u64.to_le_bytes()).unwrap();
        next.write_all(br#"{"features":{}}"#).unwrap();
        let mut answer = [0];
        next.read_exact(&mut answer).unwrap();
        assert_eq!(answer, [READ]);
        drop(next);
        assert!(taken.join().unwrap());
    }

    #[test]
    fn says_why_the_next_one_did_not_open() {
        let fails = |_: &Path| {
            let mut command = Command::new("sh");
            command.args(["-c", "echo it is damaged >&2; exit 1"]);
            Ok(command.stderr(Stdio::piped()).spawn().unwrap().into())
        };
        let why = meet(fails).err().unwrap();
        assert!(why.contains("it is damaged"), "{why}");
    }

    #[test]
    fn gives_nothing_to_anyone_else() {
        let (one, _other) = UnixStream::pair().unwrap();
        assert!(is_hako(&one));
        let other = Listener::new().unwrap();
        // `python3` is on each Mac with the tools of a developer, and here.
        let code =
            "import socket,sys;s=socket.socket(socket.AF_UNIX);s.connect(sys.argv[1]);s.recv(1)";
        let mut child = Command::new("python3")
            .args(["-c", code])
            .arg(&other.path)
            .spawn()
            .unwrap();
        other.at.set_nonblocking(false).unwrap();
        let (stream, _) = other.at.accept().unwrap();
        assert!(!is_hako(&stream));
        drop(stream);
        child.wait().unwrap();
    }

    #[test]
    fn is_asked_to_take_over_only_with_where_to_connect() {
        let args = |args: &[&str]| asked(args.iter().map(ToString::to_string));
        assert_eq!(args(&["hako", "--updated"]), None);
        assert_eq!(args(&["hako", TAKES_ARG]), None);
        let path = args(&["hako", "--updated", TAKES_ARG, "/tmp/a"]);
        assert_eq!(path, Some("/tmp/a".into()));
    }
}
