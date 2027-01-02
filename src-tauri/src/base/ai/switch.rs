//! Whether the AI features are on, and Claude Code, which is there for them only then. No
//! Tauri types.

#[cfg(feature = "claude-code")]
use std::cell::Cell;
#[cfg(feature = "claude-code")]
use std::path::{Path, PathBuf};
#[cfg(feature = "claude-code")]
use std::sync::Arc;
use std::sync::{PoisonError, RwLock};

#[cfg(feature = "claude-code")]
use super::sign_in;

pub struct Switch {
    is_on: Box<dyn Fn() -> bool + Send + Sync>,
    /// Held to read while Claude Code is started, and to write while they are turned on or
    /// off. So what is started was so before they were turned off, for them to stop it.
    turning: RwLock<()>,
}

impl Switch {
    /// `is_on` looks where that is kept.
    pub fn new(is_on: impl Fn() -> bool + Send + Sync + 'static) -> Switch {
        Switch {
            is_on: Box::new(is_on),
            turning: RwLock::default(),
        }
    }

    pub fn is_on(&self) -> bool {
        (self.is_on)()
    }

    /// Has `write` turn them on or off, while nothing is started.
    pub fn turn<T>(&self, write: impl FnOnce() -> T) -> T {
        let _turning = self.turning.write().unwrap_or_else(PoisonError::into_inner);
        write()
    }

    /// Has `get` get Claude Code. It is given what says whether it is to go on.
    #[cfg(feature = "claude-code")]
    pub fn get(
        self: &Arc<Switch>,
        get: impl FnOnce(&dyn Fn() -> bool) -> Result<PathBuf, String>,
    ) -> Result<Got, No> {
        let was_off = Cell::new(false);
        let goes_on = || {
            let is_on = self.is_on();
            was_off.set(was_off.get() || !is_on);
            is_on
        };
        if !goes_on() {
            return Err(No::Off);
        }
        match get(&goes_on) {
            Ok(path) => Ok(Got {
                path,
                switch: Arc::clone(self),
            }),
            // That is why, whatever it says.
            Err(_) if was_off.get() => Err(No::Off),
            Err(error) => Err(No::Failed(error)),
        }
    }
}

/// Why there is no Claude Code, or why it was not started.
#[cfg(feature = "claude-code")]
#[derive(Debug, PartialEq, Eq)]
pub enum No {
    /// The AI features are off.
    Off,
    Failed(String),
}

/// A Claude Code that is there. They can be turned off after that, so where it is comes
/// only with what starts it.
#[cfg(feature = "claude-code")]
#[derive(Clone)]
pub struct Got {
    path: PathBuf,
    switch: Arc<Switch>,
}

#[cfg(feature = "claude-code")]
impl Got {
    /// Has `start` start it, unless they are off. What it started has to stop with the
    /// feature ([`super::Feature::stop`]), which is not asked to before this is done.
    pub fn start<T>(&self, start: impl FnOnce(&Path) -> Result<T, String>) -> Result<T, No> {
        let turning = &self.switch.turning;
        let _turning = turning.read().unwrap_or_else(PoisonError::into_inner);
        if !self.switch.is_on() {
            return Err(No::Off);
        }
        start(&self.path).map_err(No::Failed)
    }

    /// Opens the page to sign in to Claude. It is given up when the first is dropped. The
    /// second one waits for the user, and says whether they are signed in.
    #[expect(clippy::type_complexity, reason = "it is said here what each is")]
    pub fn sign_in(&self) -> Result<(Box<dyn Send>, Box<dyn FnOnce() -> bool>), No> {
        let (going, child) = self.start(sign_in::start)?;
        Ok((Box::new(going), Box::new(|| sign_in::is_signed_in(child))))
    }

    /// One at `path` that is always on.
    #[cfg(test)]
    pub fn at(path: impl Into<PathBuf>) -> Got {
        Got {
            path: path.into(),
            switch: Arc::new(Switch::new(|| true)),
        }
    }
}

#[cfg(all(test, feature = "claude-code"))]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    use std::sync::mpsc::channel;
    use std::thread;
    use std::time::Duration;

    use super::*;

    fn switch(on: bool) -> (Arc<AtomicBool>, Arc<Switch>) {
        let is_on = Arc::new(AtomicBool::new(on));
        let read = Arc::clone(&is_on);
        (is_on, Arc::new(Switch::new(move || read.load(Relaxed))))
    }

    #[test]
    fn gets_nothing_while_they_are_off() {
        let (_, switch) = switch(false);
        let got = switch.get(|_| panic!("it is looked for"));
        assert_eq!(got.err(), Some(No::Off));
    }

    #[test]
    fn says_that_they_are_off_and_not_that_it_failed() {
        let (is_on, switch) = switch(true);
        let got = switch.get(|goes_on| {
            assert!(goes_on());
            is_on.store(false, Relaxed);
            assert!(!goes_on());
            // On again right away.
            is_on.store(true, Relaxed);
            Err("it is not all there".into())
        });
        assert_eq!(got.err(), Some(No::Off));
        let got = switch.get(|_| Err("no".into()));
        assert_eq!(got.err(), Some(No::Failed("no".into())));
    }

    #[test]
    fn starts_nothing_once_they_are_off() {
        let (is_on, switch) = switch(true);
        let got = switch.get(|_| Ok("/claude".into())).ok().unwrap();
        let path = got.start(|path| Ok(path.to_owned()));
        assert_eq!(path, Ok("/claude".into()));
        switch.turn(|| is_on.store(false, Relaxed));
        assert_eq!(got.start::<()>(|_| panic!("it starts")), Err(No::Off));
        assert_eq!(got.sign_in().err(), Some(No::Off));
    }

    #[test]
    fn are_not_off_before_what_starts_has_started() {
        let (is_on, switch) = switch(true);
        let got = switch.get(|_| Ok("/claude".into())).ok().unwrap();
        let (tell, told) = channel();
        let turned = got.start(|_| {
            let turning = thread::spawn(move || {
                switch.turn(|| is_on.store(false, Relaxed));
                tell.send(()).unwrap();
            });
            let is_early = told.recv_timeout(Duration::from_millis(200)).is_ok();
            assert!(!is_early);
            Ok(turning)
        });
        turned.unwrap().join().unwrap();
        told.recv().unwrap();
    }
}
