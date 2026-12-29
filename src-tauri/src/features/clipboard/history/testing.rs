//! What the tests of the history share.

use std::fs;
use std::path::Path;

use super::{Clip, Digest, History, Kind};
use crate::features::clipboard::message::Content;
use crate::features::clipboard::message::testing::content;
use crate::support::store::Failure;

/// Some time in December 2026.
pub const NOW: i64 = 1_797_000_000_000;

/// What was copied before is too old.
pub const SINCE: i64 = NOW - 2_592_000_000;

pub fn text(copied_at: i64, text: &str) -> (Clip, Vec<Content>) {
    (
        Clip {
            kind: Kind::Text,
            copied_at,
            source_app: Some("com.apple.TextEdit".to_owned()),
            text: text.to_owned(),
        },
        vec![content(0, "public.utf8-plain-text", text)],
    )
}

pub fn keep(history: &History, clip: &Clip, contents: &[Content]) -> i64 {
    try_to_keep(history, clip, contents).unwrap()
}

pub fn try_to_keep(history: &History, clip: &Clip, contents: &[Content]) -> Result<i64, Failure> {
    history.keep(clip, contents, Digest::of(clip.kind, contents), true)
}

pub fn add(history: &History, copied_at: i64, content: &str) -> i64 {
    let (clip, contents) = text(copied_at, content);
    keep(history, &clip, &contents)
}

pub fn texts(history: &History, since: i64) -> Vec<String> {
    history
        .list(since)
        .unwrap()
        .into_iter()
        .map(|(_, clip)| clip.text)
        .collect()
}

pub fn plain() -> Content {
    content(0, "public.utf8-plain-text", b"Hako")
}

pub fn html(data: &str) -> Content {
    content(0, "public.html", data)
}

/// Whether `what` is in a file as it is.
pub fn holds(path: &Path, what: impl AsRef<[u8]>) -> bool {
    let what = what.as_ref();
    fs::read(path)
        .unwrap()
        .windows(what.len())
        .any(|bytes| bytes == what)
}

/// The names of what is in `folder`, which may not be there.
pub fn names_in(folder: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}
