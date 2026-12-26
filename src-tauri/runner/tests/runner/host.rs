//! Stands in for Hako, and has Hako Bots in a process of its own as Hako has it.

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use hako_runner::messages::{
    Ask, Choice, Ended, Event, Message, NotStarted, Numbered, Request, Session, Start, What,
};
use hako_runner::{HakoBots, Over, Paused, Said};

/// Longer than anything here takes, on a slow Mac too.
pub const LIMIT: Duration = Duration::from_secs(30);

pub const ID: &str = "6f0c3a0e-3f57-4d2f-8f0e-0f1f3f0c9a11";

/// The one that is in Hako.app.
pub const INSIDE: &str = env!("CARGO_BIN_EXE_hako-bots");

/// A folder for one test, which goes with it.
pub struct Folder(PathBuf);

impl Folder {
    pub fn new() -> Folder {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!(
            "hako-runner-test-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Folder(folder.canonicalize().unwrap())
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Puts Hako Bots in the app `app` in here, and gives its executable.
    pub fn copy(&self, app: &str) -> PathBuf {
        let folder = self.0.join(app).join("Contents/MacOS");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("../Info.plist"), "").unwrap();
        let copy = folder.join("hako-bots");
        one_at_a_time(|| std::fs::copy(INSIDE, &copy)).unwrap();
        copy
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// For whatever starts a process or writes an executable. One that starts
/// meanwhile has open what this one has:
///
/// - On macOS, Rust makes a pipe and then keeps it from other processes. One that
///   starts in between has it open for as long as it runs, and what waits for the
///   pipe to close waits for that one.
/// - Linux starts no executable that is open for writing, and one that starts
///   while it is written has it open for a moment longer.
pub fn one_at_a_time<T>(start: impl FnOnce() -> T) -> T {
    static STARTING: Mutex<()> = Mutex::new(());
    let _starting = STARTING.lock().unwrap_or_else(PoisonError::into_inner);
    start()
}

pub fn write_executable(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    one_at_a_time(|| std::fs::write(path, text)).unwrap();
    std::fs::set_permissions(path, Permissions::from_mode(0o755)).unwrap();
}

/// Hako with one conversation.
pub struct Host {
    bot: Option<HakoBots>,
    said: Receiver<Said>,
    folder: Folder,
}

impl Host {
    pub fn new() -> Host {
        let folder = Folder::new();
        let copy = folder.copy("Hako Bots.app");
        Host::of(folder, &copy)
    }

    /// With the Hako Bots that becomes `copy`.
    pub fn of(folder: Folder, copy: &Path) -> Host {
        let (tell, said) = channel();
        let bot = one_at_a_time(|| {
            HakoBots::start(Path::new(INSIDE), copy, move |what| {
                let _ = tell.send(what);
            })
        })
        .unwrap();
        Host {
            bot: Some(bot),
            said,
            folder,
        }
    }

    pub fn folder(&self) -> &Path {
        self.folder.path()
    }

    pub fn write(&self, name: &str, text: &str) {
        let path = self.folder().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    pub fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.folder().join(name)).unwrap_or_default()
    }

    pub fn ask(&self, ask: Ask) {
        self.ask_in("bot", ask);
    }

    pub fn ask_in(&self, conversation: &str, ask: Ask) {
        self.bot.as_ref().unwrap().ask(Request {
            conversation: conversation.into(),
            ask,
        });
    }

    /// Lets go of Hako Bots, as Hako does when it quits.
    pub fn close(&mut self) {
        self.bot = None;
    }

    /// Has Hako pause it, and `then` have it once more.
    pub fn hand_on(&mut self, patience: Duration, then: impl FnOnce(Paused) -> HakoBots) -> bool {
        let paused = self.bot.take().unwrap().pause(1, patience);
        let is_paused = paused.is_ok();
        self.bot = Some(paused.map_or_else(|goes_on| goes_on, then));
        is_paused
    }

    /// Lets the next Hako have it: whoever had it before is gone.
    pub fn is_taken(&mut self) {
        let (tell, said) = channel();
        let next = move |paused: Paused| {
            let pipes = paused.pipes().map(|pipe| pipe.try_clone().unwrap().into());
            drop(paused);
            let [stdin, stdout] = pipes;
            HakoBots::taken(stdin, stdout, move |what| {
                let _ = tell.send(what);
            })
        };
        assert!(self.hand_on(LIMIT, next));
        // What came until then is of the one before.
        self.said = said;
    }

    /// How Hako Bots ends, after whatever else it says.
    pub fn over(&self) -> Over {
        loop {
            if let Said::Over(over) = self.said() {
                return over;
            }
        }
    }

    pub fn said(&self) -> Said {
        self.said
            .recv_timeout(LIMIT)
            .expect("Hako Bots says something")
    }

    /// What the file `name` has in it, once it is there.
    pub fn written(&self, name: &str) -> String {
        let since = std::time::Instant::now();
        loop {
            let text = self.read(name);
            if text.ends_with('\n') {
                return text;
            }
            assert!(since.elapsed() < LIMIT, "{name} was not written");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The fake one, which does what `script` says (`fake-claude.sh`).
    pub fn fake(&self, script: &str) -> Start {
        self.write("claude.sh", script);
        Start {
            program: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/runner/fake-claude.sh"),
            folder: self.folder().to_path_buf(),
            path: "/usr/bin:/bin".into(),
            session: Session::New(ID.into()),
            runs: Choice::default(),
            arguments: Vec::new(),
            workers: None,
            keep: None,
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

    /// What Hako Bots says next, of whichever conversation.
    pub fn message(&self) -> Message {
        match self.said() {
            Said::Message(message) => message,
            Said::Over(over) => panic!("{over}"),
        }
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
                Event::Output { .. } | Event::Started | Event::Runs { .. } => {}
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
        self.close();
        // Its Claude Code uses the folder until then.
        while let Ok(said) = self.said.recv_timeout(LIMIT) {
            if matches!(said, Said::Over(_)) {
                break;
            }
        }
    }
}
