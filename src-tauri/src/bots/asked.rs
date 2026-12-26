//! What became of what MCP servers asked, which Claude Code keeps nowhere. Hako does, so
//! that a conversation looks the same after it was opened again. For each Bot with its
//! workers there is `<ID>.asked.jsonl` beside its other file ([`super::bot`]), with a line
//! for each question, and it only ever gets longer. No Tauri types.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::conversation::form::Given;
use super::conversation::question::Wanted;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Asked {
    /// The Bot or worker whose tool it was, by the name that Hako Bots has for it.
    pub of: String,
    /// The one of its item.
    pub id: String,
    /// When it was over, as Claude Code writes the time of its lines.
    pub at: String,
    #[serde(flatten)]
    pub what: OfServer,
}

/// Something that an MCP server asked while a tool of it ran.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OfServer {
    pub server: String,
    /// In the words of the server.
    pub message: String,
    pub wanted: Wanted,
    pub became: Became,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum Became {
    /// The user filled this in.
    Answered(Vec<Given>),
    /// The user opened a page of this host, and was done there. The rest of its address can
    /// have something in it to sign in with.
    Opened(String),
    /// The user said yes or no to it.
    Accepted,
    Declined,
    /// The user went on without an answer.
    Skipped,
    /// Nobody waits for the answer any more. Claude Code does not say why.
    TakenBack,
    /// Hako does not know how to ask it.
    Unknown,
}

/// All that is kept in this file, the oldest first.
pub fn read(file: &Path) -> io::Result<Vec<Asked>> {
    let text = match fs::read(file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        read => read?,
    };
    // The last line is cut off when the Mac was as it was written, also in the middle of a
    // letter, and a newer Hako can have lines of another kind.
    let lines = text
        .split(|byte| *byte == b'\n')
        .map(serde_json::from_slice);
    Ok(lines.filter_map(Result::ok).collect())
}

pub fn keep(file: &Path, asked: &[Asked]) -> io::Result<()> {
    let mut lines = String::new();
    for asked in asked {
        // On a line of its own, whatever is before it.
        lines.push('\n');
        lines.push_str(&serde_json::to_string(asked)?);
    }
    lines.push('\n');
    let mut file = File::options().append(true).create(true).open(file)?;
    file.write_all(lines.as_bytes())
}

/// Now, as Claude Code writes it, so that one can be compared with the other as text.
pub fn now() -> String {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let second = UNIX_EPOCH + Duration::from_secs(since.as_secs());
    let second = plist::Date::from(second).to_xml_format();
    let second = second.trim_end_matches('Z');
    format!("{second}.{:03}Z", since.subsec_millis())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    #[test]
    fn reads_what_it_kept_and_goes_past_a_line_that_was_cut_off() {
        let folder = Folder::new();
        let file = folder.join("a.asked.jsonl");
        assert_eq!(read(&file).unwrap(), []);
        let asked = |id: &str, became| Asked {
            of: "a/w1".into(),
            id: id.into(),
            at: now(),
            what: OfServer {
                server: "deploy".into(),
                message: "どの環境？\n".into(),
                wanted: Wanted::Answer,
                became,
            },
        };
        let given = Given {
            label: "環境".into(),
            value: "staging".into(),
        };
        let first = [
            asked("1", Became::Answered(vec![given])),
            asked("2", Became::Declined),
        ];
        keep(&file, &first).unwrap();
        let mut text = fs::read(&file).unwrap();
        // In the middle of a letter.
        text.extend(&r#"{"of":"a","id":"環"#.as_bytes()[..17]);
        fs::write(&file, text).unwrap();
        let last = asked("3", Became::TakenBack);
        keep(&file, std::slice::from_ref(&last)).unwrap();
        assert_eq!(read(&file).unwrap(), [&first[..], &[last]].concat());
    }

    #[test]
    fn writes_the_time_as_claude_code_does() {
        let like = "2026-12-24T03:07:04.599Z";
        let now = now();
        let shape = |text: &str| text.replace(|char: char| char.is_ascii_digit(), "0");
        assert_eq!(shape(&now), shape(like), "{now}");
        assert!(now.as_str() > like, "{now}");
    }
}
