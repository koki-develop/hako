//! What Hako keeps of each Bot, besides its conversations, which Claude Code
//! keeps itself. In `bots` of Hako's data folder there is, for each Bot:
//!
//! - `<ID>.json`: what is in [`Bot`]
//! - `<ID>/`: the folder it works in
//!
//! It is not in `hako.db`, which never holds what the user typed. No Tauri types.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bot {
    /// Lower case letters and digits, so that Claude Code has a memory of its own
    /// for each: it makes one name of two folders that differ in Japanese alone.
    /// In the order of the IDs, the Bots are as they were made.
    #[serde(skip)]
    pub id: String,
    pub name: String,
    /// Which of the marks it has.
    pub mark: usize,
    /// The IDs of its conversations in Claude Code, the last one being the one
    /// that goes on. `/clear` starts another.
    #[serde(default)]
    pub sessions: Vec<String>,
    /// Whether it said something that the user has not seen.
    #[serde(default)]
    pub unread: bool,
    /// What another part of Hako, or a newer Hako, has in the file.
    #[serde(flatten)]
    rest: Map<String, Value>,
}

/// The name of a Bot is part of what Claude Code is told, so it is short and on one
/// line: a text that is pasted there cannot pass for instructions.
const NAME_LENGTH: usize = 40;

/// `text` as the name of a Bot. It is counted in what the eye sees as one
/// character, and what is on no line, or changes the direction of a text, becomes
/// a space.
pub fn name(text: &str) -> String {
    let is_space = |char: char| {
        char.is_control()
            || matches!(char, '\u{2028}' | '\u{2029}')
            || matches!(char, '\u{61c}' | '\u{200e}' | '\u{200f}')
            || matches!(char, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    let line = text.replace(is_space, " ");
    let short: String = line.trim().graphemes(true).take(NAME_LENGTH).collect();
    short.trim_end().into()
}

/// The Bots in the folder `bots` of Hako's data folder.
pub struct Bots {
    folder: PathBuf,
}

impl Bots {
    pub fn new(data: &Path) -> Bots {
        Bots {
            folder: data.join("bots"),
        }
    }

    /// The folder that the Bot with this ID works in.
    pub fn folder(&self, id: &str) -> PathBuf {
        self.folder.join(id)
    }

    /// All Bots, or nothing when there never was one. One whose file cannot be
    /// read is left out, and its file as it is.
    pub fn all(&self) -> io::Result<Option<Vec<Bot>>> {
        let files = match fs::read_dir(&self.folder) {
            Ok(files) => files,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let mut bots = Vec::new();
        for file in files {
            let path = file?.path();
            if path.extension().is_none_or(|extension| extension != "json") {
                continue;
            }
            match read(&path) {
                Ok(bot) => bots.push(bot),
                Err(error) => log::error!("failed to read {}: {error}", path.display()),
            }
        }
        bots.sort_by(|one, other| one.id.cmp(&other.id));
        Ok(Some(bots))
    }

    /// Makes a Bot, and the folder it works in.
    pub fn make(&self, name: &str, mark: usize) -> io::Result<Bot> {
        let bot = Bot {
            id: new_id()?,
            name: self::name(name),
            mark,
            sessions: Vec::new(),
            unread: false,
            rest: Map::new(),
        };
        fs::create_dir_all(self.folder(&bot.id))?;
        self.write(&bot)?;
        Ok(bot)
    }

    /// Writes what is kept of `bot`. The file is always whole: the old one, or
    /// the new one.
    pub fn write(&self, bot: &Bot) -> io::Result<()> {
        let path = self.folder.join(format!("{}.json", bot.id));
        let new = path.with_extension("new");
        let mut file = File::create(&new)?;
        file.write_all(&serde_json::to_vec_pretty(bot)?)?;
        file.sync_all()?;
        fs::rename(new, path)
    }
}

/// The error says where, and not what is there, which can be the name of the Bot.
fn read(path: &Path) -> Result<Bot, String> {
    let text = fs::read(path).map_err(|error| error.to_string())?;
    let bot: Bot = serde_json::from_slice(&text).map_err(|error| {
        format!(
            "{:?}, at line {} and column {}",
            error.classify(),
            error.line(),
            error.column()
        )
    })?;
    let id = path.file_stem().unwrap_or_default().to_string_lossy();
    Ok(Bot {
        id: id.into_owned(),
        ..bot
    })
}

/// The time in milliseconds, and some digits at random for two made at once.
fn new_id() -> io::Result<String> {
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    // Eight digits do until 2059.
    let mut time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let mut digits = [b'0'; 8];
    for digit in digits.iter_mut().rev() {
        *digit = DIGITS[(time % 36) as usize];
        time /= 36;
    }
    let mut random = [0; 4];
    getrandom::fill(&mut random).map_err(io::Error::other)?;
    Ok(digits
        .into_iter()
        .chain(random.map(|byte| DIGITS[usize::from(byte) % 36]))
        .map(char::from)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    fn names(bots: &Bots) -> Vec<String> {
        let all = bots.all().unwrap().unwrap();
        all.into_iter().map(|bot| bot.name).collect()
    }

    #[test]
    fn tells_no_bot_yet_from_none_left() {
        let data = Folder::new();
        let bots = Bots::new(data.path());
        assert_eq!(bots.all().unwrap(), None);

        let bot = bots.make("Hako", 0).unwrap();
        assert!(bots.folder(&bot.id).is_dir());
        fs::remove_file(data.join(format!("bots/{}.json", bot.id))).unwrap();
        assert_eq!(bots.all().unwrap(), Some(vec![]));
    }

    #[test]
    fn has_the_bots_in_the_order_they_were_made_in() {
        let data = Folder::new();
        let bots = Bots::new(data.path());
        let made = ["ん", "あ", "あ"].map(|name| {
            std::thread::sleep(std::time::Duration::from_millis(2));
            bots.make(name, 1).unwrap()
        });
        assert_eq!(bots.all().unwrap().unwrap(), made);
        for bot in made {
            assert_eq!(bot.id.len(), 12);
            assert!(
                bot.id
                    .chars()
                    .all(|char| matches!(char, '0'..='9' | 'a'..='z'))
            );
        }
    }

    #[test]
    fn a_name_is_short_and_on_one_line() {
        for (text, shown) in [
            ("Hako", "Hako"),
            (" 山田　太郎\n", "山田　太郎"),
            ("a\nb\tc\u{2028}d", "a b c d"),
            ("a\u{202e}b\u{2067}c", "a b c"),
            (&"👨‍👩‍👧が".repeat(30), &"👨‍👩‍👧が".repeat(20)),
            (&"a".repeat(41), &"a".repeat(40)),
            (&format!("{} b", "a".repeat(39)), &"a".repeat(39)),
            ("\n", ""),
        ] {
            assert_eq!(name(text), shown);
        }
    }

    #[test]
    fn writes_back_what_it_does_not_know() {
        let data = Folder::new();
        let bots = Bots::new(data.path());
        fs::create_dir_all(data.join("bots")).unwrap();
        let file = data.join("bots/a1.json");
        fs::write(
            &file,
            r#"{"workers": [{"name": "w1"}], "name": "Hako", "mark": 2, "later": null}"#,
        )
        .unwrap();

        let mut bot = bots.all().unwrap().unwrap().remove(0);
        assert_eq!((bot.id.as_str(), bot.mark), ("a1", 2));
        assert_eq!((bot.sessions.len(), bot.unread), (0, false));
        bot.sessions.push("s1".into());
        bot.name = "ghasec".into();
        bots.write(&bot).unwrap();

        assert_eq!(bots.all().unwrap(), Some(vec![bot]));
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(&file).unwrap()).unwrap(),
            serde_json::json!({
                "name": "ghasec", "mark": 2, "sessions": ["s1"], "unread": false,
                "workers": [{"name": "w1"}], "later": null,
            })
        );
    }

    #[test]
    fn a_file_it_cannot_read_stays_as_it_is_and_the_others_are_there() {
        let data = Folder::new();
        let bots = Bots::new(data.path());
        bots.make("Hako", 0).unwrap();
        let broken = data.join("bots/a1.json");
        fs::write(&broken, r#"{"name": "ghas"#).unwrap();
        // What was on its way when the Mac went off.
        fs::write(data.join("bots/a2.new"), "{").unwrap();

        assert_eq!(names(&bots), ["Hako"]);
        assert_eq!(fs::read_to_string(broken).unwrap(), r#"{"name": "ghas"#);
        assert!(
            !read(&data.join("bots/a1.json"))
                .unwrap_err()
                .contains("ghas")
        );
    }
}
