//! What a Bot remembers, which Claude Code keeps in a folder: a Markdown file for each
//! thing, and `MEMORY.md`, which has a line for each of them and is all that Claude
//! Code reads of it when it starts. No Tauri types.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::time::UNIX_EPOCH;

use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};

use super::bot::write_whole;

const INDEX: &str = "MEMORY.md";

#[derive(Debug, PartialEq, Serialize)]
pub struct Memory {
    /// The name of its file.
    pub file: String,
    /// In one line, what it is about.
    pub about: String,
    /// In Markdown.
    pub text: String,
    /// When the file was last written, in milliseconds since 1970. What it says of that
    /// itself is of the time it was made: Claude Code leaves it when it edits the file.
    pub at: u64,
}

/// The newest first. The error of one that cannot be read is in the record, without its
/// name, which says what it is about.
pub fn all(folder: &Path) -> io::Result<Vec<Memory>> {
    let mut memories = Vec::new();
    for file in files(folder)? {
        match read(folder, &file) {
            Ok(memory) => memories.push(memory),
            Err(error) => log::error!("failed to read what a Bot remembers: {error}"),
        }
    }
    memories.sort_by(|one, other| (other.at, &one.file).cmp(&(one.at, &other.file)));
    Ok(memories)
}

/// Deletes the one in this file, and the line that `MEMORY.md` has for it. It can be gone
/// already, as the Bot can delete it too.
pub fn forget(folder: &Path, file: &str) -> io::Result<()> {
    // Nothing goes when this cannot be read, as the line would stay.
    let index = folder.join(INDEX);
    let lines = match fs::read_to_string(&index) {
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        read => read?,
    };
    // Nothing else, wherever the name leads.
    if files(folder)?.iter().any(|is| is == file) {
        match fs::remove_file(folder.join(file)) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    let left: String = lines
        .split_inclusive('\n')
        .filter(|line| linked(line).as_deref() != Some(file))
        .collect();
    if left == lines {
        return Ok(());
    }
    write_whole(&index, left.as_bytes())
}

/// The names of the files that have something each.
fn files(folder: &Path) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(folder) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry?;
        let Ok(file) = entry.file_name().into_string() else {
            continue;
        };
        // Most disks of a Mac take `memory.md` for the same file.
        if file.ends_with(".md") && !file.eq_ignore_ascii_case(INDEX) && entry.path().is_file() {
            files.push(file);
        }
    }
    Ok(files)
}

fn read(folder: &Path, file: &str) -> io::Result<Memory> {
    let path = folder.join(file);
    let written = fs::metadata(&path)?.modified()?;
    let bytes = fs::read(&path)?;
    let all = String::from_utf8_lossy(&bytes);
    let (head, text) = parts(&all);
    let about = head.and_then(about).unwrap_or_else(|| file.into());
    let at = written.duration_since(UNIX_EPOCH).unwrap_or_default();
    Ok(Memory {
        file: file.into(),
        about,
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

fn about(head: &str) -> Option<String> {
    #[derive(Deserialize)]
    struct Head {
        description: Option<String>,
    }
    // Claude Code leaves what it cannot read as YAML the way that Claude wrote it, such as
    // words that start with one in quotes.
    let as_it_is = || {
        let mut lines = head.lines();
        lines.find_map(|line| line.strip_prefix("description:").map(String::from))
    };
    let words = match serde_saphyr::from_str::<Head>(head) {
        Ok(head) => head.description?,
        Err(_) => as_it_is()?,
    };
    let line = words.split_whitespace().collect::<Vec<_>>().join(" ");
    (!line.is_empty()).then_some(line)
}

/// The file that a line of `MEMORY.md` is for, which it links to first:
/// `- [Title](file.md) — hook`.
fn linked(line: &str) -> Option<String> {
    let (_, link) = line.split_once("](")?;
    let path = match link.strip_prefix('<') {
        Some(link) => link.split_once('>')?.0,
        None => link.split_once(')')?.0,
    };
    let path = percent_decode_str(path.trim()).decode_utf8_lossy();
    Some(path.trim_start_matches("./").into())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::*;
    use crate::testing::Folder;

    fn write(folder: &Folder, file: &str, text: &str, days_ago: u64) {
        let path = folder.join(file);
        fs::write(&path, text).unwrap();
        let at = SystemTime::now() - Duration::from_secs(days_ago * 86400);
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(at).unwrap();
    }

    fn seen(folder: &Folder) -> Vec<(String, String, String)> {
        let all = all(folder.path()).unwrap().into_iter();
        all.map(|memory| (memory.file, memory.about, memory.text))
            .collect()
    }

    /// As Claude Code 2.1.352 writes them, which puts most words in quotes when YAML needs
    /// that, and leaves a file as it is that it cannot read or that has no head.
    #[test]
    fn has_what_each_is_about_and_says_the_newest_first() {
        let folder = Folder::new();
        assert_eq!(seen(&folder), []);
        assert_eq!(all(&folder.join("none")).unwrap(), []);

        let head = |about: &str| {
            format!(
                "---\nname: a\ndescription: {about}\nmetadata: \n  node_type: memory\n  type: feedback\n  \
                 modified: 2026-12-24T01:02:03.004Z\n---\n\n本文。\n\n**Why:** 理由\n"
            )
        };
        write(&folder, "plain.md", &head("actionlint は使わない"), 1);
        let quoted = r#""タグは: \"v1\"\n の形""#;
        write(&folder, "quoted.md", &head(quoted), 0);
        write(&folder, "empty.md", &head(r#""""#), 2);
        write(&folder, "broken.md", &head(r#""v1" のタグを使う"#), 3);
        write(&folder, "none.md", "見出しなし\n---\n", 4);
        write(&folder, "open.md", "---\ndescription: a\n", 5);
        write(
            &folder,
            "windows.md",
            "---\r\ndescription: b\r\n---\r\nc\r\n",
            6,
        );
        for other in ["MEMORY.md", "Memory.md", "notes.txt"] {
            write(&folder, other, "- [a](plain.md)\n", 0);
        }
        fs::create_dir(folder.join("folder.md")).unwrap();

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
        assert_eq!(seen(&folder), expected);
    }

    #[test]
    fn forgets_one_and_its_line_and_nothing_else() {
        let folder = Folder::new();
        for file in ["a.md", "xa.md", "b c.md", "日本.md"] {
            write(&folder, file, "text", 0);
        }
        let lines = [
            "# 覚えていること\n",
            "- [A](a.md) — [X](xa.md) も\n",
            "- [X](xa.md) — a.md と [A](a.md) も\n",
            "- [B](<b c.md>)\n",
            "- [日本](./%E6%97%A5%E6%9C%AC.md) — 最後",
        ];
        write(&folder, INDEX, &lines.concat(), 0);
        let index = || fs::read_to_string(folder.join(INDEX)).unwrap();
        let there = || {
            let mut files = files(folder.path()).unwrap();
            files.sort();
            files
        };

        forget(folder.path(), "a.md").unwrap();
        assert_eq!(there(), ["b c.md", "xa.md", "日本.md"]);
        assert_eq!(index(), [lines[0], lines[2], lines[3], lines[4]].concat());
        // It is gone already.
        forget(folder.path(), "a.md").unwrap();
        forget(folder.path(), "日本.md").unwrap();
        // The Bot deleted the file, and not the line.
        fs::remove_file(folder.join("b c.md")).unwrap();
        forget(folder.path(), "b c.md").unwrap();
        assert_eq!(index(), [lines[0], lines[2]].concat());

        // Nothing is said of it.
        write(&folder, "new.md", "text", 0);
        forget(folder.path(), "new.md").unwrap();
        assert_eq!(index(), [lines[0], lines[2]].concat());
        assert_eq!(there(), ["xa.md"]);
        fs::write(folder.join(INDEX), b"\xff").unwrap();
        assert!(forget(folder.path(), "xa.md").is_err());
        assert_eq!(there(), ["xa.md"]);
        fs::remove_file(folder.join(INDEX)).unwrap();
        forget(folder.path(), "xa.md").unwrap();
        assert_eq!(there(), [""; 0]);
    }

    #[test]
    fn deletes_nothing_that_is_no_memory() {
        let outside = Folder::new();
        let folder = outside.join("memory");
        fs::create_dir(&folder).unwrap();
        for file in ["a.md", "memory/MEMORY.md", "memory/a.txt"] {
            fs::write(outside.join(file), "- [a](b.md)\n").unwrap();
        }
        let absolute = outside.join("a.md").display().to_string();
        for file in ["../a.md", "MEMORY.md", "a.txt", "", ".", &absolute] {
            forget(&folder, file).unwrap();
        }
        for file in ["a.md", "memory/MEMORY.md", "memory/a.txt"] {
            assert_eq!(
                fs::read_to_string(outside.join(file)).unwrap(),
                "- [a](b.md)\n"
            );
        }
    }
}
