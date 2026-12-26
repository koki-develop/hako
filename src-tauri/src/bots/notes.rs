//! What a Bot notes down by itself, in `knowledge/` in the folder it works in: a Markdown
//! file for each thing, also in folders. It searches, reads and writes them with the tools
//! of Claude Code, as `instructions.rs` tells it to. No Tauri types.

use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Component, Path};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use super::bot::write_whole;

/// The folder they are in, in the one that the Bot works in.
pub const FOLDER: &str = "knowledge";

/// What Claude Code has in the folder with what it remembers, besides a file for each
/// thing: a line for each of them.
const INDEX: &str = "MEMORY.md";

#[derive(Debug, PartialEq, Serialize)]
pub struct Note {
    /// Where its file is in the folder.
    pub file: String,
    /// In one line, what it says.
    pub about: String,
    /// What the Bot does when it needs it.
    pub when: Option<String>,
    /// Where it is from, which is an address or any other words.
    pub source: Option<String>,
    /// In Markdown.
    pub text: String,
    /// When the file was last written, in milliseconds since 1970.
    pub at: u64,
}

/// The newest first. The error of one that cannot be read is in the record, without its
/// name, which says what it is about.
pub fn all(folder: &Path) -> io::Result<Vec<Note>> {
    let mut notes = Vec::new();
    for file in files(folder)? {
        match read(folder, &file) {
            Ok(note) => notes.push(note),
            Err(error) => log::error!("failed to read a note of a Bot: {error}"),
        }
    }
    notes.sort_by(|one, other| (other.at, &one.file).cmp(&(one.at, &other.file)));
    Ok(notes)
}

/// Whether what is written to `path` by the Bot that works in `folder` is a note.
pub fn is_note(folder: &Path, path: &Path) -> bool {
    // It can write the path as it is from its folder.
    let path = folder.join(path);
    path.strip_prefix(folder.join(FOLDER)).is_ok_and(|path| {
        path.extension().is_some_and(|extension| extension == "md")
            && !path.components().any(|part| part == Component::ParentDir)
    })
}

/// Copies to `to` what Claude Code remembered in `from`, as it was. What is there already
/// stays, and so does what it is copied from. Fails when it cannot write there. One that
/// cannot be read is left out.
pub fn carry_over(from: &Path, to: &Path) -> io::Result<()> {
    for file in files(from)? {
        // Most disks of a Mac take `memory.md` for the same file.
        if !file.eq_ignore_ascii_case(INDEX) {
            copy(from, to, &file)?;
        }
    }
    Ok(())
}

fn copy(from: &Path, to: &Path, file: &str) -> io::Result<()> {
    let (from, to) = (from.join(file), to.join(file));
    if to.try_exists()? {
        return Ok(());
    }
    let read = fs::metadata(&from).and_then(|is| Ok((is.modified()?, fs::read(&from)?)));
    let (written, bytes) = match read {
        Ok(read) => read,
        Err(error) => {
            log::error!("failed to read what a Bot remembered: {error}");
            return Ok(());
        }
    };
    if Path::new(file).components().count() > 1
        && let Some(folder) = to.parent()
    {
        fs::create_dir_all(folder)?;
    }
    write_whole(&to, &bytes)?;
    File::options().write(true).open(&to)?.set_modified(written)
}

/// Where the Markdown files are in `folder` and in the folders in it. A link to a folder is
/// not followed: it can lead out of here, or back.
fn files(folder: &Path) -> io::Result<Vec<String>> {
    let mut files = Vec::new();
    let mut folders = vec![String::new()];
    while let Some(within) = folders.pop() {
        let entries = match fs::read_dir(folder.join(&within)) {
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            entries => entries?,
        };
        for entry in entries {
            let entry = entry?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let path = format!("{within}{name}");
            if entry.file_type()?.is_dir() {
                folders.push(path + "/");
            } else if name.ends_with(".md") && entry.path().is_file() {
                files.push(path);
            }
        }
    }
    Ok(files)
}

fn read(folder: &Path, file: &str) -> io::Result<Note> {
    let path = folder.join(file);
    let written = fs::metadata(&path)?.modified()?;
    let bytes = fs::read(&path)?;
    let all = String::from_utf8_lossy(&bytes);
    let (head, text) = parts(&all);
    let head = head.map(Head::read).unwrap_or_default();
    let name = file.rsplit('/').next().unwrap_or(file);
    let at = written.duration_since(UNIX_EPOCH).unwrap_or_default();
    Ok(Note {
        file: file.into(),
        about: in_a_line(head.description).unwrap_or_else(|| name.into()),
        when: in_a_line(head.when),
        source: in_a_line(head.source),
        text: text.trim().into(),
        at: at.as_millis().try_into().unwrap_or(u64::MAX),
    })
}

/// The YAML between the two lines that a file begins with, if it does, and what is below.
fn parts(all: &str) -> (Option<&str>, &str) {
    let is_end = |line: &str| line.trim_end() == "---";
    let mut lines = all.split_inclusive('\n');
    let Some(first) = lines.next().filter(|line| is_end(line)) else {
        return (None, all);
    };
    let mut end = first.len();
    for line in lines {
        if is_end(line) {
            return (Some(&all[first.len()..end]), &all[end + line.len()..]);
        }
        end += line.len();
    }
    (None, all)
}

#[derive(Default, Deserialize)]
struct Head {
    description: Option<String>,
    when: Option<String>,
    source: Option<String>,
}

impl Head {
    /// Claude does not always write YAML, such as for words that start with one in quotes.
    /// Then it is what the lines have.
    fn read(head: &str) -> Head {
        let of = |name: &str| {
            let mut lines = head.lines();
            let words = lines.find_map(|line| line.strip_prefix(name)?.strip_prefix(':'));
            words.map(String::from)
        };
        serde_saphyr::from_str(head).unwrap_or_else(|_| Head {
            description: of("description"),
            when: of("when"),
            source: of("source"),
        })
    }
}

fn in_a_line(words: Option<String>) -> Option<String> {
    let line = words?.split_whitespace().collect::<Vec<_>>().join(" ");
    (!line.is_empty()).then_some(line)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::*;
    use crate::testing::Folder;

    fn write(folder: &Path, file: &str, text: &str, days_ago: u64) {
        let path = folder.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        let at = SystemTime::now() - Duration::from_secs(days_ago * 86400);
        let file = File::options().write(true).open(path).unwrap();
        file.set_modified(at).unwrap();
    }

    fn seen(folder: &Path) -> Vec<(String, String, String)> {
        let all = all(folder).unwrap().into_iter();
        all.map(|note| (note.file, note.about, note.text)).collect()
    }

    /// As Claude Code 2.1.352 writes what it remembers, which puts most words in quotes when
    /// YAML needs that, and leaves a file as it is that it cannot read or that has no head.
    #[test]
    fn has_what_each_is_about_and_says_the_newest_first() {
        let folder = Folder::new();
        assert_eq!(seen(folder.path()), []);
        assert_eq!(all(&folder.join("none")).unwrap(), []);

        let head = |about: &str| {
            format!(
                "---\nname: a\ndescription: {about}\nmetadata: \n  node_type: memory\n  type: feedback\n  \
                 modified: 2026-12-24T01:02:03.004Z\n---\n\n本文。\n\n**Why:** 理由\n"
            )
        };
        let write = |file: &str, text: &str, days_ago| write(folder.path(), file, text, days_ago);
        write("plain.md", &head("actionlint は使わない"), 1);
        let quoted = r#""タグは: \"v1\"\n の形""#;
        write("quoted.md", &head(quoted), 0);
        write("empty.md", &head(r#""""#), 2);
        write("broken.md", &head(r#""v1" のタグを使う"#), 3);
        write("none.md", "見出しなし\n---\n", 4);
        write("open.md", "---\ndescription: a\n", 5);
        write("windows.md", "---\r\ndescription: b\r\n---\r\nc\r\n", 6);
        write("notes.txt", "a", 0);

        let text = "本文。\n\n**Why:** 理由";
        let expected = [
            ("quoted.md", r#"タグは: "v1" の形"#, text),
            ("plain.md", "actionlint は使わない", text),
            ("empty.md", "empty.md", text),
            ("broken.md", r#""v1" のタグを使う"#, text),
            ("none.md", "none.md", "見出しなし\n---"),
            ("open.md", "open.md", "---\ndescription: a"),
            ("windows.md", "b", "c"),
        ];
        let expected = expected.map(|(file, about, text)| (file.into(), about.into(), text.into()));
        assert_eq!(seen(folder.path()), expected);
    }

    #[test]
    fn finds_those_in_folders_and_follows_no_link_to_one() {
        let folder = Folder::new();
        let outside = Folder::new();
        write(outside.path(), "b.md", "b", 0);
        for (days_ago, file) in ["a.md", "x/a.md", "x/y/a.md", "x/CLAUDE.md", "MEMORY.md"]
            .into_iter()
            .enumerate()
        {
            write(folder.path(), file, file, days_ago as u64);
        }
        fs::create_dir(folder.join("x/folder.md")).unwrap();
        std::os::unix::fs::symlink(outside.path(), folder.join("link")).unwrap();
        // It would never end.
        std::os::unix::fs::symlink(folder.path(), folder.join("x/up")).unwrap();

        let files = [
            ("a.md", "a.md"),
            ("x/a.md", "a.md"),
            ("x/y/a.md", "a.md"),
            ("x/CLAUDE.md", "CLAUDE.md"),
            ("MEMORY.md", "MEMORY.md"),
        ];
        let expected = files.map(|(file, about)| (file.into(), about.into(), file.into()));
        assert_eq!(seen(folder.path()), expected);
    }

    #[test]
    fn has_when_it_is_of_use_and_where_it_is_from() {
        let folder = Folder::new();
        let of = |head: &str| {
            write(folder.path(), "a.md", &format!("---\n{head}\n---\na"), 0);
            let note = all(folder.path()).unwrap().remove(0);
            (note.about, note.when, note.source)
        };
        let some = |text: &str| Some(text.to_string());
        let from = "https://a.example/b?c=d#e";
        for (head, expected) in [
            (
                format!("description: 要点\nwhen: タグを\n  付けるとき\nsource: {from}"),
                ("要点".into(), some("タグを 付けるとき"), some(from)),
            ),
            (
                "description: a\nwhen:\nsource: \"\"".into(),
                ("a".into(), None, None),
            ),
            // Not YAML, and YAML of another kind than was asked for.
            (
                format!("description: \"v1\" にする\nwhen: 公開: 前\nsource: {from}"),
                ("\"v1\" にする".into(), some("公開: 前"), some(from)),
            ),
            (
                "description: a\nwhen: [b, c]".into(),
                ("a".into(), some("[b, c]"), None),
            ),
        ] {
            assert_eq!(of(&head), expected, "{head}");
        }
    }

    #[test]
    fn carries_over_what_is_not_there_yet_with_its_day() {
        let data = Folder::new();
        let (from, to) = (data.join("memory"), data.join("knowledge"));
        fs::create_dir(&to).unwrap();
        // Nothing was remembered.
        carry_over(&from, &to).unwrap();
        assert_eq!(seen(&to), []);

        for (file, text, days) in [("a.md", "1", 9), ("b.md", "2", 9), ("x/c.md", "3", 10)] {
            write(&from, file, text, days);
        }
        for file in ["MEMORY.md", "Memory.md", "a.txt"] {
            write(&from, file, "- [a](a.md)", 0);
        }
        std::os::unix::fs::symlink("nowhere", from.join("gone.md")).unwrap();
        write(&to, "b.md", "書いた", 3);
        carry_over(&from, &to).unwrap();
        let left = |file: &str| (file.to_string(), fs::read_to_string(to.join(file)).unwrap());
        assert_eq!(left("a.md").1, "1");
        assert_eq!(left("b.md").1, "書いた");
        assert_eq!(left("x/c.md").1, "3");
        let notes = all(&to).unwrap();
        let files: Vec<_> = notes.iter().map(|note| note.file.as_str()).collect();
        assert_eq!(files, ["b.md", "a.md", "x/c.md"]);
        let days = |note: &Note| {
            let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
            (now.as_millis() as u64 - note.at) / 86_400_000
        };
        assert_eq!(notes.iter().map(days).collect::<Vec<_>>(), [3, 9, 10]);
        // What it was copied from stays, and nothing half written is left.
        assert_eq!(fs::read_to_string(from.join("a.md")).unwrap(), "1");
        assert_eq!(fs::read_dir(&to).unwrap().count(), 3);
    }

    #[test]
    fn says_so_when_it_cannot_write_and_leaves_out_what_it_cannot_read() {
        let data = Folder::new();
        let (from, to) = (data.join("memory"), data.join("knowledge"));
        write(&from, "a.md", "1", 0);
        // There is no folder to write to.
        assert!(carry_over(&from, &to).is_err());
        assert!(!to.exists());

        fs::create_dir(&to).unwrap();
        // It was deleted since it was listed.
        assert!(copy(&from, &to, "none.md").is_ok());
        assert_eq!(fs::read_dir(&to).unwrap().count(), 0);
    }
}
