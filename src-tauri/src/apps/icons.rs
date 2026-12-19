//! The icons of the apps: the address the page asks for one at, and the
//! pictures already made. No Tauri types.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// The scheme of the addresses the page asks for icons at.
pub const SCHEME: &str = "icon";

/// The picture of an icon, as a PNG.
pub type Png = Arc<[u8]>;

/// The address of the icon of the app at `path`, which last changed at
/// `modified`.
pub fn address(_path: &Path, _modified: SystemTime) -> String {
    String::new()
}

/// The path of the app an address asks about, given the path of the address.
pub fn path_in(_address: &str) -> Option<String> {
    None
}

/// The icons made so far, and the thread that makes them.
pub struct Icons;

impl Icons {
    /// Icons that `render` makes from the path of an app.
    pub fn new(_render: impl Fn(&Path) -> Option<Vec<u8>> + Send + 'static) -> Icons {
        Icons
    }

    /// Hands `reply` the icon of the app at `path`, which last changed at
    /// `modified`.
    pub fn get(
        &self,
        _path: &Path,
        _modified: SystemTime,
        reply: impl FnOnce(Option<Png>) + Send + 'static,
    ) {
        reply(None);
    }

    /// Makes the icons of `apps` that are not made yet.
    pub fn make_ahead(&self, _apps: Vec<(PathBuf, SystemTime)>) {}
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
    fn get(icons: &Icons, path: &str, modified: SystemTime) -> Option<Png> {
        let (reply, answer) = mpsc::channel();
        icons.get(Path::new(path), modified, move |png| {
            let _ = reply.send(png);
        });
        answer.recv_timeout(WAIT).expect("an answer")
    }

    fn at(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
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
    fn makes_the_icon_again_after_the_app_changed() {
        // A different picture each time one is made.
        let made = Arc::new(AtomicU8::new(0));
        let count = Arc::clone(&made);
        let icons = Icons::new(move |_| Some(vec![count.fetch_add(1, Ordering::Relaxed)]));

        let before = get(&icons, "/Applications/Slack.app", at(1));
        let after = get(&icons, "/Applications/Slack.app", at(2));
        let again = get(&icons, "/Applications/Slack.app", at(2));

        assert!(before.is_some());
        assert_ne!(after, before);
        assert_eq!(again, after);
        assert_eq!(made.load(Ordering::Relaxed), 2);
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
