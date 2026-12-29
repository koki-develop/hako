//! Making the icons and keeping them: the address the page asks for one at, the
//! look they are drawn in, and the pictures already made. Making one takes long
//! the first time macOS is asked for it, so one thread makes them all, one at a
//! time, and keeps them. No Tauri types.

use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

use crate::support::icon::Appearance;

/// The scheme of the addresses the page asks for icons at.
pub const SCHEME: &str = "icon";

/// The picture of an icon, as a PNG.
pub type Png = Arc<[u8]>;

/// What macOS has an icon for.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Subject {
    /// An app, or anything else with a path.
    File(PathBuf),
    /// A type of the system (`UTType`), by its identifier.
    Type(String),
}

impl Subject {
    fn text(&self) -> Cow<'_, str> {
        match self {
            Subject::File(path) => path.to_string_lossy(),
            Subject::Type(identifier) => identifier.into(),
        }
    }
}

/// When an app last changed in the two ways that tell its icon may have: its
/// folder, which macOS goes by to read the icon again, and its Info.plist,
/// which names the icon. A time that cannot be read is the start of 1970.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Changed {
    pub folder: SystemTime,
    pub info_plist: SystemTime,
}

impl Changed {
    /// For what does not change while Hako runs, as macOS restarts the Mac to
    /// change its own files.
    pub const NEVER: Changed = Changed {
        folder: SystemTime::UNIX_EPOCH,
        info_plist: SystemTime::UNIX_EPOCH,
    };

    /// When the app last changed. macOS reads its icon again when its folder
    /// changes, which setting or removing a custom icon does, and so do an update
    /// that replaces the app and the end of a copy that keeps the times of the
    /// original, as the Finder's does. An update that rewrites the Info.plist in
    /// place leaves the folder as it was.
    pub fn of(app: &Path) -> Changed {
        let modified = |path: &Path| {
            fs::metadata(path)
                .and_then(|metadata| metadata.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH)
        };
        Changed {
            folder: modified(app),
            info_plist: modified(&app.join("Contents/Info.plist")),
        }
    }
}

/// The look macOS draws the icons in: the appearance, and how many times
/// macOS said the icon style changed (System Settings, Appearance, "Icon &
/// widget style") since Hako started. The style itself is not read: macOS
/// draws in the one set, and the count tells that it may not be the one the
/// icons kept were drawn in. With the style set to Auto, macOS gives the icon
/// for the light or the dark the Mac is in when it is made.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Look {
    pub appearance: Appearance,
    pub style_changes: u64,
}

/// Numbers the looks a list is made in, for the addresses of its icons. Each new
/// look has a number of its own, so that going back to an earlier look does not
/// give the page an address it may have kept the earlier picture of.
#[derive(Default)]
pub struct Numbers(Option<(Look, u64)>);

impl Numbers {
    pub fn number(&mut self, look: Look) -> u64 {
        let number = match self.0 {
            Some((last, number)) if last == look => number,
            Some((_, number)) => number + 1,
            None => 0,
        };
        self.0 = Some((look, number));
        number
    }
}

/// The address of the icon of `subject`, which last changed as `changed` says, in
/// the look its list numbers `look`. The path is one part of it, with every
/// character an address gives a meaning to written as a code. The times and the
/// number are there for the page: it may keep the picture it got at an address,
/// and an app that changed, or a new look, has another address.
pub fn address(subject: &Subject, changed: Changed, look: u64) -> String {
    let text = subject.text();
    let text = utf8_percent_encode(&text, NON_ALPHANUMERIC);
    let nanos = |time: SystemTime| {
        time.duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos())
    };
    format!(
        "{SCHEME}://localhost/{text}?v={}.{}.{look}",
        nanos(changed.folder),
        nanos(changed.info_plist)
    )
}

/// What an address asks for the icon of, given the part of the address that
/// follows the host, up to the `?`. A path starts with a slash, and the
/// identifier of a type has none.
pub fn subject_in(address_path: &str) -> Option<Subject> {
    let text = percent_decode_str(address_path.strip_prefix('/')?);
    let text = text.decode_utf8().ok()?.into_owned();
    Some(if text.starts_with('/') {
        Subject::File(text.into())
    } else {
        Subject::Type(text)
    })
}

/// An icon a list has: of what, when that last changed, and the look of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub subject: Subject,
    pub changed: Changed,
    pub look: Look,
}

/// What was made of the icon of an app that last changed as `changed` says,
/// drawn in `look`: nothing, when macOS gave no picture.
struct Made {
    changed: Changed,
    look: Look,
    png: Option<Png>,
}

/// What was made so far.
#[derive(Default)]
struct Kept(Mutex<HashMap<Subject, Made>>);

impl Kept {
    /// What was made for what is wanted, if that was in its look and after it last
    /// changed.
    fn find(&self, wanted: &Wanted) -> Option<Option<Png>> {
        let kept = self.0.lock().expect("the icons kept are never poisoned");
        let made = kept
            .get(&wanted.subject)
            .filter(|made| made.changed == wanted.changed && made.look == wanted.look)?;
        Some(made.png.clone())
    }

    fn keep(&self, subject: Subject, made: Made) {
        self.0
            .lock()
            .expect("the icons kept are never poisoned")
            .insert(subject, made);
    }
}

/// What the thread that makes the icons is told.
enum Job {
    /// The page asks for an icon, and `reply` takes it.
    Asked {
        wanted: Wanted,
        reply: Box<dyn FnOnce(Option<Png>) + Send>,
    },
    /// These are what a kind of item lists now. Their icons are made while the
    /// page asks for nothing.
    Listed(&'static str, Vec<Wanted>),
}

/// How long making an icon takes before the record says so.
const SLOW: Duration = Duration::from_secs(1);

/// The icons made so far, and the thread that makes them.
pub struct Icons {
    kept: Arc<Kept>,
    jobs: Sender<Job>,
    /// The appearance last read, for when it cannot be.
    pub(super) appearance: Mutex<Appearance>,
    /// How many times macOS said the icon style changed.
    pub(super) style_changes: AtomicU64,
}

impl Icons {
    /// Icons that `render` makes, drawn in an appearance, on a thread that runs
    /// until these are dropped.
    pub fn new(render: impl Fn(&Subject, Appearance) -> Option<Vec<u8>> + Send + 'static) -> Icons {
        let kept = Arc::<Kept>::default();
        let (jobs, queue) = mpsc::channel();
        let maker = Maker {
            kept: Arc::clone(&kept),
            render,
        };
        thread::spawn(move || maker.run(&queue));
        Icons {
            kept,
            jobs,
            appearance: Mutex::default(),
            style_changes: AtomicU64::default(),
        }
    }

    /// Hands `reply` the icon: at once when it is made already, and from the
    /// thread that makes it otherwise.
    pub fn get(&self, wanted: Wanted, reply: impl FnOnce(Option<Png>) + Send + 'static) {
        if let Some(png) = self.kept.find(&wanted) {
            return reply(png);
        }
        self.tell(Job::Asked {
            wanted,
            reply: Box::new(reply),
        });
    }

    /// Makes the icons that are not made yet of what items of `kind` list, in the
    /// place of what that kind listed before, while nothing is asked for.
    pub fn make_ahead(&self, kind: &'static str, listed: Vec<Wanted>) {
        self.tell(Job::Listed(kind, listed));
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

impl<R: Fn(&Subject, Appearance) -> Option<Vec<u8>>> Maker<R> {
    /// Does what it is told until nobody is left to tell it.
    fn run(self, queue: &Receiver<Job>) {
        // What is still to be made ahead for each kind of item, by the kind that
        // listed first.
        let mut ahead: Vec<(&'static str, VecDeque<Wanted>)> = Vec::new();
        loop {
            // What the page asks for goes before what is made ahead, so the
            // thread waits to be told only when nothing is left to make.
            let job = if ahead.iter().all(|(_, left)| left.is_empty()) {
                queue.recv().map_err(|_| TryRecvError::Disconnected)
            } else {
                queue.try_recv()
            };
            match job {
                Ok(Job::Asked { wanted, reply }) => reply(self.make(wanted)),
                Ok(Job::Listed(kind, listed)) => {
                    match ahead.iter_mut().find(|(known, _)| *known == kind) {
                        Some((_, left)) => *left = listed.into(),
                        None => ahead.push((kind, listed.into())),
                    }
                }
                Err(TryRecvError::Empty) => {
                    if let Some(wanted) = ahead.iter_mut().find_map(|(_, left)| left.pop_front()) {
                        self.make(wanted);
                    }
                }
                Err(TryRecvError::Disconnected) => return,
            }
        }
    }

    /// The icon, made unless it was made in that look since its subject changed.
    fn make(&self, wanted: Wanted) -> Option<Png> {
        if let Some(png) = self.kept.find(&wanted) {
            return png;
        }
        let Wanted {
            subject,
            changed,
            look,
        } = wanted;
        let started = Instant::now();
        let png = (self.render)(&subject, look.appearance).map(Png::from);
        // macOS can take seconds to make the icons of a new style, and the
        // page waits for them.
        let took = started.elapsed();
        if took >= SLOW {
            log::info!(
                "made the icon of {} in {} ms",
                subject.text(),
                took.as_millis()
            );
        }
        self.kept.keep(
            subject,
            Made {
                changed,
                look,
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

    /// Icons whose picture is what they are of, and what they were made for, in
    /// order.
    fn recording_icons() -> (Icons, Receiver<Subject>) {
        let (made, log) = mpsc::channel();
        let icons = Icons::new(move |subject, _| {
            let _ = made.send(subject.clone());
            Some(subject.text().into_owned().into_bytes())
        });
        (icons, log)
    }

    /// The icon `icons` hands back in the look Hako starts in, waiting for it
    /// to be made.
    fn get(icons: &Icons, path: &str, changed: Changed) -> Option<Png> {
        get_in(icons, path, changed, Look::default())
    }

    /// The icon `icons` hands back in `look`, waiting for it to be made.
    fn get_in(icons: &Icons, path: &str, changed: Changed, look: Look) -> Option<Png> {
        let (reply, answer) = mpsc::channel();
        icons.get(wanted(path, changed, look), move |png| {
            let _ = reply.send(png);
        });
        answer.recv_timeout(WAIT).expect("an answer")
    }

    fn file(path: &str) -> Subject {
        Subject::File(path.into())
    }

    fn wanted(path: &str, changed: Changed, look: Look) -> Wanted {
        Wanted {
            subject: file(path),
            changed,
            look,
        }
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
    fn gives_each_look_another_address_that_still_names_the_app() {
        let app = file("/Applications/Visual Studio Code.app");

        let first = address(&app, at(1), 0);
        let second = address(&app, at(1), 1);

        assert_eq!(
            first,
            "icon://localhost/%2FApplications%2FVisual%20Studio%20Code%2Eapp?v=1000000000.1000000000.0"
        );
        assert_ne!(second, first);
        for address in [first, second] {
            let address: tauri::http::Uri = address.parse().unwrap();
            assert_eq!(subject_in(address.path()).as_ref(), Some(&app));
        }
    }

    #[test]
    fn gives_a_type_an_address_that_names_it() {
        let battery = Subject::Type("com.apple.graphic-icon.battery".to_owned());
        let address = address(&battery, Changed::NEVER, 2);
        assert!(address.ends_with("?v=0.0.2"), "{address}");
        let address: tauri::http::Uri = address.parse().unwrap();
        assert_eq!(subject_in(address.path()), Some(battery));
    }

    #[test]
    fn numbers_each_new_look_and_never_goes_back_to_an_earlier_number() {
        let light = Look::default();
        let dark = Look {
            appearance: Appearance::Dark,
            ..light
        };
        let restyled = Look {
            style_changes: 1,
            ..light
        };
        let mut numbers = Numbers::default();
        assert_eq!(
            [light, light, dark, light, restyled, restyled].map(|look| numbers.number(look)),
            [0, 0, 1, 2, 3, 3]
        );
    }

    #[test]
    fn makes_ahead_what_each_kind_lists() {
        let (icons, log) = recording_icons();
        let (go, gate) = mpsc::channel::<()>();
        // The thread is held until both kinds have listed.
        icons.get(
            wanted("/Applications/A.app", at(1), Look::default()),
            move |_| {
                let _ = gate.recv_timeout(WAIT);
            },
        );
        let listed = |path| vec![wanted(path, at(1), Look::default())];
        icons.make_ahead("app", listed("/Applications/Gone.app"));
        icons.make_ahead("setting", listed("/System/Sound.appex"));
        // What a kind lists takes the place of what it listed before alone.
        icons.make_ahead("app", listed("/Applications/B.app"));
        go.send(()).unwrap();

        let made: Vec<Subject> = (0..3)
            .map(|_| log.recv_timeout(WAIT).expect("an icon made"))
            .collect();
        assert_eq!(
            made,
            [
                file("/Applications/A.app"),
                file("/Applications/B.app"),
                file("/System/Sound.appex")
            ]
        );
    }

    #[test]
    fn makes_the_icon_again_in_another_look_drawn_in_its_appearance() {
        let (drawn, log) = mpsc::channel();
        let icons = Icons::new(move |_, appearance| {
            let _ = drawn.send(appearance);
            Some(format!("{appearance:?}").into_bytes())
        });
        let light = Look::default();
        let restyled = Look {
            style_changes: 1,
            ..light
        };
        let dark = Look {
            appearance: Appearance::Dark,
            ..restyled
        };

        let first = get_in(&icons, "/Applications/Notes.app", at(1), light);
        let again = get_in(&icons, "/Applications/Notes.app", at(1), light);
        let after_style = get_in(&icons, "/Applications/Notes.app", at(1), restyled);
        let in_dark = get_in(&icons, "/Applications/Notes.app", at(1), dark);

        assert_eq!(again, first);
        assert_eq!(after_style.as_deref(), Some(&b"Light"[..]));
        assert_eq!(in_dark.as_deref(), Some(&b"Dark"[..]));
        assert_eq!(
            log.try_iter().collect::<Vec<_>>(),
            [Appearance::Light, Appearance::Light, Appearance::Dark]
        );
    }

    #[test]
    fn makes_ahead_in_the_look_listed() {
        let (drawn, log) = mpsc::channel();
        let icons = Icons::new(move |subject, appearance| {
            let _ = drawn.send((subject.clone(), appearance));
            Some(Vec::new())
        });
        let dark = Look {
            appearance: Appearance::Dark,
            style_changes: 0,
        };

        icons.make_ahead("app", vec![wanted("/Applications/Notes.app", at(1), dark)]);

        assert_eq!(
            log.recv_timeout(WAIT),
            Ok((file("/Applications/Notes.app"), Appearance::Dark))
        );
        // Asked for in that look, it is not made again.
        assert!(get_in(&icons, "/Applications/Notes.app", at(1), dark).is_some());
        assert_eq!(log.try_iter().count(), 0);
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
            [file("/Applications/Slack.app")]
        );
    }

    #[test]
    fn asks_once_for_an_icon_that_could_not_be_made() {
        let asked = Arc::new(AtomicU8::new(0));
        let count = Arc::clone(&asked);
        let icons = Icons::new(move |_, _| {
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
        let icons = Icons::new(move |_, _| Some(vec![count.fetch_add(1, Ordering::Relaxed)]));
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
        let icons = Icons::new(move |subject, _| {
            let _ = made.send(subject.clone());
            // Each icon waits to be let through, so that the test decides
            // what is waiting when one is done.
            let _ = gate.lock().unwrap().recv_timeout(WAIT);
            Some(Vec::new())
        });

        icons.make_ahead(
            "app",
            vec![
                wanted("/Applications/A.app", at(1), Look::default()),
                wanted("/Applications/B.app", at(1), Look::default()),
            ],
        );
        // A is being made. The page asks for C while B still waits its turn.
        assert_eq!(log.recv_timeout(WAIT), Ok(file("/Applications/A.app")));
        let (reply, answer) = mpsc::channel();
        icons.get(
            wanted("/Applications/C.app", at(1), Look::default()),
            move |png| {
                let _ = reply.send(png);
            },
        );
        for _ in 0..3 {
            go.send(()).unwrap();
        }

        assert!(answer.recv_timeout(WAIT).expect("an answer").is_some());
        assert_eq!(log.recv_timeout(WAIT), Ok(file("/Applications/C.app")));
        assert_eq!(log.recv_timeout(WAIT), Ok(file("/Applications/B.app")));
    }
}
