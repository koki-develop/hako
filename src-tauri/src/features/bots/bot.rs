//! What Hako keeps of each Bot, besides its conversations, which Claude Code
//! keeps itself. In `bots` of Hako's data folder there is, for each Bot:
//!
//! - `<ID>.json`: what is in [`Bot`]
//! - `<ID>.asked.jsonl`: what became of what MCP servers asked ([`asked`])
//! - `<ID>/`: the folder it works in, with what the user has it do in `CLAUDE.md`, where the
//!   Bot writes too, and what it notes down in `knowledge/` (`notes.rs`)
//!
//! It is not in `hako.db`, which never holds what the user typed. No Tauri types.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use hako_runner::messages::{Choice, Worker};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use unicode_segmentation::UnicodeSegmentation;

use super::asked::{self, Asked};
use super::schedules::Schedule;
use super::talks::Wakeup;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bot {
    /// Lower case letters and digits, so that Claude Code has a folder of its own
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
    /// As Hako Bots last told of them.
    #[serde(default)]
    pub workers: Vec<Worker>,
    /// Whether the list shows the workers below it.
    #[serde(default)]
    pub expanded: bool,
    /// The model and the effort that the user chose.
    #[serde(default)]
    pub runs: Choice,
    /// What it asked the user and got no answer to before Claude Code ended, by the
    /// IDs of the items. Claude Code notes them down as if they were cut off.
    #[serde(default)]
    pub unanswered: Vec<String>,
    /// The conversations of it and its workers that are in the middle of something, by
    /// their names, and whether the user knows that they were cut off. As Hako can end at
    /// any time, one is in here from when it begins.
    #[serde(default)]
    pub unfinished: BTreeMap<String, bool>,
    /// Whether what Claude Code remembered for it is among its notes, where it was before a
    /// Bot had any. Only once, or what the Bot deletes would come back.
    #[serde(default)]
    pub carried_over: bool,
    /// What it does at set times. Hako has them here only for when it is opened again.
    #[serde(default)]
    pub schedules: Vec<Schedule>,
    /// When it goes on by itself, if it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wakeup: Option<Wakeup>,
    /// What another part of Hako, or a newer Hako, has in the file.
    #[serde(flatten)]
    rest: Map<String, Value>,
}

/// The name of a Bot is part of what Claude Code is told, so it is short and on one
/// line, and all of it can be seen: a text that is pasted there is none that Claude
/// could follow without the user knowing of it.
const NAME_LENGTH: usize = 40;

/// The most that one character of a name is made of. An emoji of a family with the
/// colors of their skin has 11.
const CHARACTER_LENGTH: usize = 16;

/// `text` as the name of a Bot, which is empty when there is nothing to see. The
/// length is counted in what the eye sees as one character.
pub fn name(text: &str) -> String {
    let mut line = String::new();
    for char in text.chars() {
        match char {
            // On no line, or they change the direction of the text.
            _ if char.is_control() => line.push(' '),
            '\u{2028}' | '\u{2029}' => line.push(' '),
            '\u{61c}' | '\u{200e}' | '\u{200f}' => line.push(' '),
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => line.push(' '),
            // Nobody sees them.
            '\u{ad}' | '\u{180e}' | '\u{200b}' | '\u{2060}'..='\u{2065}' | '\u{feff}' => {}
            '\u{115f}' | '\u{1160}' | '\u{3164}' | '\u{ffa0}' | '\u{e0000}'..='\u{e007f}' => {}
            // They say how the one before looks, so there is one at most.
            _ if is_variation(char) && line.chars().last().is_none_or(is_variation) => {}
            _ => line.push(char),
        }
    }
    let seen = |character: &&str| {
        let is_joiner = |char| matches!(char, '\u{200c}' | '\u{200d}') || is_variation(char);
        character.chars().count() <= CHARACTER_LENGTH && !character.chars().all(is_joiner)
    };
    let characters = line.trim().graphemes(true).filter(seen);
    let short: String = characters.take(NAME_LENGTH).collect();
    short.trim_end().into()
}

fn is_variation(char: char) -> bool {
    matches!(char, '\u{fe00}'..='\u{fe0f}' | '\u{e0100}'..='\u{e01ef}')
}

/// How many marks there are, which the page draws (`botMarks.tsx`). A higher number has the
/// picture of what is left when it is divided by this.
const MARKS: usize = 12;

/// The first of the marks that the fewest of the Bots with the marks `taken` have.
pub fn free_mark(taken: &[usize]) -> usize {
    let count = |mark: &usize| taken.iter().filter(|one| *one % MARKS == *mark).count();
    (0..MARKS).min_by_key(count).unwrap_or_default()
}

/// The Bots in the folder `bots` of Hako's data folder.
pub struct Bots {
    folder: PathBuf,
    /// One change at a time, so that none is lost.
    changes: Mutex<()>,
}

impl Bots {
    pub fn new(data: &Path) -> Bots {
        Bots {
            folder: data.join("bots"),
            changes: Mutex::default(),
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

    /// Makes a Bot, and the folder it works in. `task` is what the user has it do.
    pub fn make(&self, name: &str, mark: usize, task: &str) -> io::Result<Bot> {
        let _changes = self.changes();
        let bot = Bot {
            id: new_id()?,
            name: self::name(name),
            mark,
            sessions: Vec::new(),
            unread: false,
            workers: Vec::new(),
            expanded: false,
            runs: Choice::default(),
            unanswered: Vec::new(),
            unfinished: BTreeMap::new(),
            carried_over: true,
            schedules: Vec::new(),
            wakeup: None,
            rest: Map::new(),
        };
        fs::create_dir_all(self.folder(&bot.id))?;
        self.set_task(&bot.id, task)?;
        self.write(&bot)?;
        Ok(bot)
    }

    /// What the user has the Bot with this ID do, which can be empty.
    pub fn task(&self, id: &str) -> io::Result<String> {
        match fs::read_to_string(self.task_file(id)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            read => read,
        }
    }

    /// There is no file when there is nothing to do.
    fn set_task(&self, id: &str, task: &str) -> io::Result<()> {
        let file = self.task_file(id);
        if !task.trim().is_empty() {
            return write_whole(&file, task.as_bytes());
        }
        match fs::remove_file(file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            removed => removed,
        }
    }

    /// Claude Code reads it when it starts, and can write it too.
    fn task_file(&self, id: &str) -> PathBuf {
        self.folder(id).join("CLAUDE.md")
    }

    /// Changes something of the Bot with this ID, and nothing that changed since
    /// it was last read.
    pub fn change(&self, id: &str, change: impl FnOnce(&mut Bot)) -> io::Result<()> {
        let _changes = self.changes();
        let mut bot = read(&self.file(id)).map_err(io::Error::other)?;
        change(&mut bot);
        self.write(&bot)
    }

    /// Changes something of the Bot with this ID and what it is to do. Nobody else changes
    /// that from when `change` gets it until it is written.
    pub fn set_up<T>(
        &self,
        id: &str,
        change: impl FnOnce(&mut Bot, &mut String) -> T,
    ) -> io::Result<T> {
        let _changes = self.changes();
        let mut bot = read(&self.file(id)).map_err(io::Error::other)?;
        let mut task = self.task(id)?;
        let before = (bot.clone(), task.clone());
        let done = change(&mut bot, &mut task);
        if bot != before.0 {
            self.write(&bot)?;
        }
        if task != before.1 {
            self.set_task(id, &task)?;
        }
        Ok(done)
    }

    fn changes(&self) -> MutexGuard<'_, ()> {
        self.changes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What became of what MCP servers asked the Bot with this ID and its workers.
    pub fn asked(&self, id: &str) -> io::Result<Vec<Asked>> {
        asked::read(&self.asked_file(id))
    }

    pub fn keep_asked(&self, id: &str, asked: &[Asked]) -> io::Result<()> {
        asked::keep(&self.asked_file(id), asked)
    }

    fn asked_file(&self, id: &str) -> PathBuf {
        self.folder.join(format!("{id}.asked.jsonl"))
    }

    /// Forgets the Bot with this ID. Its folder stays.
    pub fn remove(&self, id: &str) -> io::Result<()> {
        let _changes = self.changes();
        match fs::remove_file(self.asked_file(id)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        fs::remove_file(self.file(id))
    }

    /// Whether there is one with this ID.
    pub fn has(&self, id: &str) -> bool {
        self.file(id).exists()
    }

    fn file(&self, id: &str) -> PathBuf {
        self.folder.join(format!("{id}.json"))
    }

    fn write(&self, bot: &Bot) -> io::Result<()> {
        write_whole(&self.file(&bot.id), &serde_json::to_vec_pretty(bot)?)
    }
}

/// The file is always whole: the old one, or the new one.
pub fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let new = path.with_extension("new");
    let mut file = File::create(&new)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(new, path)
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

        let bot = bots.make("Hako", 0, " \n").unwrap();
        assert_eq!(fs::read_dir(bots.folder(&bot.id)).unwrap().count(), 0);
        fs::write(data.join(format!("bots/{}.asked.jsonl", bot.id)), "").unwrap();
        bots.remove(&bot.id).unwrap();
        assert_eq!(bots.all().unwrap(), Some(vec![]));
        assert_eq!(fs::read_dir(data.join("bots")).unwrap().count(), 1);
        // It is not there again with what comes late.
        assert!(bots.change(&bot.id, |bot| bot.unread = true).is_err());
        assert_eq!(bots.all().unwrap(), Some(vec![]));
    }

    #[test]
    fn has_what_it_is_to_do_in_its_folder() {
        let data = Folder::new();
        let bots = Bots::new(data.path());
        let bot = bots.make("調べもの", 1, "ライブラリを比べる。\n").unwrap();
        let file = bots.folder(&bot.id).join("CLAUDE.md");
        assert_eq!(fs::read_to_string(&file).unwrap(), "ライブラリを比べる。\n");
        assert_eq!(bots.task(&bot.id).unwrap(), "ライブラリを比べる。\n");

        let set = |to: &str| {
            let change = |_: &mut Bot, task: &mut String| std::mem::replace(task, to.into());
            bots.set_up(&bot.id, change).unwrap()
        };
        assert_eq!(set("短く。"), "ライブラリを比べる。\n");
        assert_eq!(bots.task(&bot.id).unwrap(), "短く。");
        for _ in 0..2 {
            set(" \n");
            assert!(!file.exists());
            assert_eq!(bots.task(&bot.id).unwrap(), "");
        }
    }

    #[test]
    fn has_the_bots_in_the_order_they_were_made_in() {
        let data = Folder::new();
        let bots = Bots::new(data.path());
        let made = ["ん", "あ", "あ"].map(|name| {
            std::thread::sleep(std::time::Duration::from_millis(2));
            bots.make(name, 1, "").unwrap()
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
    fn has_as_many_marks_as_the_page() {
        let page = include_str!("../../../../src/shared/ui/botMarks.tsx");
        assert_eq!(page.matches("    name: \"").count(), MARKS);
    }

    #[test]
    fn gives_a_new_bot_the_first_mark_that_the_fewest_have() {
        let each: Vec<usize> = (0..MARKS).collect();
        for (taken, mark) in [
            (&[][..], 0),
            (&[0, 1, 2], 3),
            // The Bot that had it is gone.
            (&[0, 2, 3], 1),
            (&each, 0),
            (&[&each[..], &[0, 1, 3]].concat(), 2),
            // From before there were twelve.
            (&[12, 13], 2),
        ] {
            assert_eq!(free_mark(taken), mark, "{taken:?}");
        }
    }

    /// The user saves it while a Bot does.
    #[test]
    fn loses_nothing_that_is_changed_at_once() {
        let data = Folder::new();
        let bots = Bots::new(data.path());
        let id = bots.make("a", 0, "").unwrap().id;
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    let add = |bot: &mut Bot, task: &mut String| {
                        bot.name.push('b');
                        task.push('c');
                    };
                    bots.set_up(&id, add).unwrap();
                });
            }
        });
        assert_eq!(names(&bots), ["abbbbbbbb"]);
        assert_eq!(bots.task(&id).unwrap(), "cccccccc");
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
            ("❤️葛󠄀👩🏽‍❤️‍💋‍👨🏽", "❤️葛󠄀👩🏽‍❤️‍💋‍👨🏽"),
            // What cannot be seen.
            ("\u{200b}\u{feff}\u{3164}\u{200d}", ""),
            ("🏴\u{e0072}\u{e006d}", "🏴"),
            ("a\u{fe01}\u{fe02}\u{e0101}", "a\u{fe01}"),
            (&format!("b{}c", "\u{301}".repeat(100)), "c"),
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
            r#"{"others": [{"name": "w1"}], "name": "Hako", "mark": 2, "later": null}"#,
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
                "workers": [], "expanded": false, "runs": {"model": null, "effort": null}, "unanswered": [], "unfinished": {}, "carried_over": false, "schedules": [], "others": [{"name": "w1"}], "later": null,
            })
        );
    }

    #[test]
    fn a_file_it_cannot_read_stays_as_it_is_and_the_others_are_there() {
        let data = Folder::new();
        let bots = Bots::new(data.path());
        bots.make("Hako", 0, "").unwrap();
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
