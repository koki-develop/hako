//! Linux builds are for checking and testing the code, and have no windows.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use tauri::WebviewWindow;

use super::Failed;
use crate::hotkey::key::Hotkey;
use crate::switcher::flow::Repeat;
use crate::switcher::keys::{Heard, Key};
use crate::switcher::order::{App, Id, Known};
use crate::switcher::windows::{Seen, Window};

pub struct Takeable;
pub struct Tap;
pub struct Watching;

pub fn is_there() -> bool {
    false
}

pub fn in_front() -> Option<App> {
    None
}

pub fn path_of(_app: App) -> Option<PathBuf> {
    None
}

pub fn number_of(_window: &WebviewWindow) -> Option<Id> {
    None
}

pub fn seen() -> Vec<Seen> {
    Vec::new()
}

pub fn front_to_back() -> Vec<(Id, App)> {
    Vec::new()
}

pub fn bring(
    _window: &Window,
    _from: Option<App>,
    _goes_on: impl Fn() -> bool,
) -> Result<(), &'static str> {
    Ok(())
}

pub fn hear(_hotkey: Hotkey, _given: impl Fn(Key) + 'static) {}

pub fn stop_hearing() {}

pub fn repeat() -> Repeat {
    Repeat {
        after: Duration::from_millis(500),
        every: Duration::from_millis(80),
    }
}

pub fn ages() -> (f64, f64) {
    (0.0, 0.0)
}

pub fn sample(_key: u16, _since: std::time::Instant) {}

pub fn is_down(_key: u16) -> bool {
    false
}

pub fn takeable(_then: impl FnOnce(Result<Takeable, Failed>) + Send + 'static) {}

pub fn try_taking(_then: impl FnOnce(Result<(), Failed>) + Send + 'static) {}

pub fn are_being_taken() -> bool {
    false
}

impl Takeable {
    pub fn take(
        &self,
        _window: Id,
        _pixels: (usize, usize),
        _then: impl FnOnce(Result<Vec<u8>, Failed>) + Send + 'static,
    ) {
    }
}

impl Tap {
    pub fn open(_hotkey: Hotkey, _heard: impl Fn(Heard) + Send + 'static) -> Option<Tap> {
        None
    }
}

pub fn watch(
    _in_front: impl Fn(App) + 'static,
    _used: impl Fn(Id, App, Known, Instant) + Send + 'static,
) -> Option<Watching> {
    None
}
