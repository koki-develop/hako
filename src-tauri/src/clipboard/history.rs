//! TEMPORARY: a history in memory, in the place of the file of DEV-415 until it
//! is in main.
#![allow(dead_code)]

use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Text,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    pub kind: Kind,
    pub copied_at: i64,
    pub source_app: Option<String>,
    pub text: String,
}

pub struct History {
    clips: Mutex<Vec<(i64, Clip)>>,
}

impl History {
    pub fn new(clips: Vec<(i64, Clip)>) -> History {
        History {
            clips: Mutex::new(clips),
        }
    }

    pub fn list(&self, _now: i64) -> Result<Vec<(i64, Clip)>, String> {
        Ok(self.clips.lock().expect("not poisoned").clone())
    }

    pub fn delete(&self, id: i64) -> Result<(), String> {
        self.clips
            .lock()
            .expect("not poisoned")
            .retain(|(kept, _)| *kept != id);
        Ok(())
    }

    pub fn delete_all(&self) -> Result<(), String> {
        self.clips.lock().expect("not poisoned").clear();
        Ok(())
    }

    pub fn tidy(&self, _now: i64) -> Result<(), String> {
        Ok(())
    }
}
