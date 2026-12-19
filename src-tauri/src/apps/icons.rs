//! The icons of the apps: the address the page asks for one at, and the
//! pictures already made. Making one takes long the first time macOS is asked
//! for it, so one thread makes them all, one at a time, and keeps them. No
//! Tauri types.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::SystemTime;

use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

/// The scheme of the addresses the page asks for icons at.
pub const SCHEME: &str = "icon";

/// The picture of an icon, as a PNG.
pub type Png = Arc<[u8]>;

/// When an app last changed in the two ways that tell its icon may have: its
/// folder, which macOS goes by to read the icon again, and its Info.plist,
/// which names the icon. A time that cannot be read is the start of 1970.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Changed {
    pub folder: SystemTime,
    pub info_plist: SystemTime,
}

/// The address of the icon of the app at `path`, which last changed as
/// `changed` says. The path is one part of it, with every character an address
/// gives a meaning to written as a code. The times are there for the page: it
/// may keep the picture it got at an address, and an app that changed has
/// another address.
pub fn address(path: &Path, changed: Changed) -> String {
    let path = path.to_string_lossy();
    let path = utf8_percent_encode(&path, NON_ALPHANUMERIC);
    let nanos = |time: SystemTime| {
        time.duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos())
    };
    format!(
        "{SCHEME}://localhost/{path}?v={}.{}",
        nanos(changed.folder),
        nanos(changed.info_plist)
    )
}

/// The path of the app an address asks about, given the part of the address
/// that follows the host, up to the `?`.
pub fn path_in(address_path: &str) -> Option<String> {
    let path = percent_decode_str(address_path.strip_prefix('/')?);
    Some(path.decode_utf8().ok()?.into_owned())
}

/// What was made of the icon of an app that last changed as `changed` says:
/// nothing, when macOS gave no picture.
struct Made {
    changed: Changed,
    png: Option<Png>,
}

/// What was made so far, by the path of the app.
#[derive(Default)]
struct Kept(Mutex<HashMap<PathBuf, Made>>);

impl Kept {
    /// What was made for the app at `path`, if that was after it last
    /// changed, as `changed` says.
    fn find(&self, path: &Path, changed: Changed) -> Option<Option<Png>> {
        let kept = self.0.lock().expect("the icons kept are never poisoned");
        let made = kept.get(path).filter(|made| made.changed == changed)?;
        Some(made.png.clone())
    }

    fn keep(&self, path: PathBuf, made: Made) {
        self.0
            .lock()
            .expect("the icons kept are never poisoned")
            .insert(path, made);
    }
}

/// What the thread that makes the icons is told.
enum Job {
    /// The page asks for the icon of an app, and `reply` takes it.
    Asked {
        path: PathBuf,
        changed: Changed,
        reply: Box<dyn FnOnce(Option<Png>) + Send>,
    },
    /// These are the apps there are now. Their icons are made while the page
    /// asks for nothing.
    Listed(Vec<(PathBuf, Changed)>),
}

/// The icons made so far, and the thread that makes them.
pub struct Icons {
    kept: Arc<Kept>,
    jobs: Sender<Job>,
}

impl Icons {
    /// Icons that `render` makes from the path of an app, on a thread that
    /// runs until these are dropped.
    pub fn new(render: impl Fn(&Path) -> Option<Vec<u8>> + Send + 'static) -> Icons {
        let kept = Arc::<Kept>::default();
        let (jobs, queue) = mpsc::channel();
        let maker = Maker {
            kept: Arc::clone(&kept),
            render,
        };
        thread::spawn(move || maker.run(&queue));
        Icons { kept, jobs }
    }

    /// Hands `reply` the icon of the app at `path`, which last changed as
    /// `changed` says: at once when it is made already, and from the thread that
    /// makes it otherwise.
    pub fn get(
        &self,
        path: &Path,
        changed: Changed,
        reply: impl FnOnce(Option<Png>) + Send + 'static,
    ) {
        if let Some(png) = self.kept.find(path, changed) {
            return reply(png);
        }
        self.tell(Job::Asked {
            path: path.to_owned(),
            changed,
            reply: Box::new(reply),
        });
    }

    /// Makes the icons of `apps` that are not made yet, each given with how
    /// it last changed, while nothing is asked for.
    pub fn make_ahead(&self, apps: Vec<(PathBuf, Changed)>) {
        self.tell(Job::Listed(apps));
    }

    fn tell(&self, job: Job) {
        self.jobs
            .send(job)
            .expect("the thread that makes the icons runs as long as they are kept");
    }
}

/// The thread's side of [`Icons`].
struct Maker<R> {
    kept: Arc<Kept>,
    render: R,
}

impl<R: Fn(&Path) -> Option<Vec<u8>>> Maker<R> {
    /// Does what it is told until nobody is left to tell it.
    fn run(self, queue: &Receiver<Job>) {
        // The apps whose icons are still to be made ahead.
        let mut ahead = VecDeque::new();
        loop {
            // What the page asks for goes before what is made ahead, so the
            // thread waits to be told only when nothing is left to make.
            let job = if ahead.is_empty() {
                queue.recv().map_err(|_| TryRecvError::Disconnected)
            } else {
                queue.try_recv()
            };
            match job {
                Ok(Job::Asked {
                    path,
                    changed,
                    reply,
                }) => reply(self.make(path, changed)),
                Ok(Job::Listed(apps)) => ahead = apps.into(),
                Err(TryRecvError::Empty) => {
                    if let Some((path, changed)) = ahead.pop_front() {
                        self.make(path, changed);
                    }
                }
                Err(TryRecvError::Disconnected) => return,
            }
        }
    }

    /// The icon of the app, made unless it was made since the app changed.
    fn make(&self, path: PathBuf, changed: Changed) -> Option<Png> {
        if let Some(png) = self.kept.find(&path, changed) {
            return png;
        }
        let png = (self.render)(&path).map(Png::from);
        self.kept.keep(
            path,
            Made {
                changed,
                png: png.clone(),
            },
        );
        png
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU8, Ordering};
    use std::sync::mpsc::{self, Receiver};
    use std::time::Duration;

    use super::*;

    const WAIT: Duration = Duration::from_secs(10);

    /// Icons whose picture is the path of the app, and the paths they were
    /// made for, in order.
    fn recording_icons() -> (Icons, Receiver<PathBuf>) {
        let (made, log) = mpsc::channel();
        let icons = Icons::new(move |path| {
            let _ = made.send(path.to_owned());
            Some(path.to_string_lossy().into_owned().into_bytes())
        });
        (icons, log)
    }

    /// The icon `icons` hands back, waiting for it to be made.
    fn get(icons: &Icons, path: &str, changed: Changed) -> Option<Png> {
        let (reply, answer) = mpsc::channel();
        icons.get(Path::new(path), changed, move |png| {
            let _ = reply.send(png);
        });
        answer.recv_timeout(WAIT).expect("an answer")
    }

    /// An app whose folder and Info.plist both last changed `seconds` after
    /// 1970.
    fn at(seconds: u64) -> Changed {
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
        Changed {
            folder: time,
            info_plist: time,
        }
    }

    #[test]
    fn makes_the_icon_of_an_app_once() {
        let (icons, log) = recording_icons();

        let first = get(&icons, "/Applications/Slack.app", at(1));
        let second = get(&icons, "/Applications/Slack.app", at(1));

        assert_eq!(first.as_deref(), Some(&b"/Applications/Slack.app"[..]));
        assert_eq!(second, first);
        assert_eq!(
            log.try_iter().collect::<Vec<_>>(),
            [PathBuf::from("/Applications/Slack.app")]
        );
    }

    #[test]
    fn asks_once_for_an_icon_that_could_not_be_made() {
        let asked = Arc::new(AtomicU8::new(0));
        let count = Arc::clone(&asked);
        let icons = Icons::new(move |_| {
            count.fetch_add(1, Ordering::Relaxed);
            None
        });

        let first = get(&icons, "/Applications/Slack.app", at(1));
        let second = get(&icons, "/Applications/Slack.app", at(1));

        assert_eq!((first, second), (None, None));
        assert_eq!(asked.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn makes_the_icon_again_when_the_folder_or_the_info_plist_changed() {
        // A different picture each time one is made.
        let made = Arc::new(AtomicU8::new(0));
        let count = Arc::clone(&made);
        let icons = Icons::new(move |_| Some(vec![count.fetch_add(1, Ordering::Relaxed)]));
        let first = at(1);
        let folder_changed = Changed {
            folder: at(2).folder,
            ..first
        };
        let info_plist_changed = Changed {
            info_plist: at(3).info_plist,
            ..folder_changed
        };

        let before = get(&icons, "/Applications/Slack.app", first);
        let after_folder = get(&icons, "/Applications/Slack.app", folder_changed);
        let after_info_plist = get(&icons, "/Applications/Slack.app", info_plist_changed);
        let again = get(&icons, "/Applications/Slack.app", info_plist_changed);

        assert!(before.is_some());
        assert_ne!(after_folder, before);
        assert_ne!(after_info_plist, after_folder);
        assert_eq!(again, after_info_plist);
        assert_eq!(made.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn makes_what_is_asked_for_before_what_is_made_ahead() {
        let (made, log) = mpsc::channel();
        let (go, gate) = mpsc::channel::<()>();
        let gate = Mutex::new(gate);
        let icons = Icons::new(move |path| {
            let _ = made.send(path.to_owned());
            // Each icon waits to be let through, so that the test decides
            // what is waiting when one is done.
            let _ = gate.lock().unwrap().recv_timeout(WAIT);
            Some(Vec::new())
        });

        icons.make_ahead(vec![
            ("/Applications/A.app".into(), at(1)),
            ("/Applications/B.app".into(), at(1)),
        ]);
        // A is being made. The page asks for C while B still waits its turn.
        assert_eq!(
            log.recv_timeout(WAIT),
            Ok(PathBuf::from("/Applications/A.app"))
        );
        let (reply, answer) = mpsc::channel();
        icons.get(Path::new("/Applications/C.app"), at(1), move |png| {
            let _ = reply.send(png);
        });
        for _ in 0..3 {
            go.send(()).unwrap();
        }

        assert!(answer.recv_timeout(WAIT).expect("an answer").is_some());
        assert_eq!(
            log.recv_timeout(WAIT),
            Ok(PathBuf::from("/Applications/C.app"))
        );
        assert_eq!(
            log.recv_timeout(WAIT),
            Ok(PathBuf::from("/Applications/B.app"))
        );
    }
}
