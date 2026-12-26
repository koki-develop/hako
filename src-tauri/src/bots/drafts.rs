//! What the user wrote to the Bots and no answer came to yet, so that it is still there
//! when Hako is opened again, however it ended: what is in the box to write in, what goes
//! back there, and what they said. In `drafts` of Hako's data folder there is a file for
//! each Bot, `<ID>.json`, while there is something to keep.
//!
//! What was said is written at once, and what is typed once that pauses, or Hako quits.
//! It is neither in `hako.db` nor in the record, which never hold what the user typed. No
//! Tauri types.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io;
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::bot::write_whole;
use super::said::{self, Part};
use super::talks::bot_of;
use super::waiting::Text;

/// For how long nothing is typed before it is written.
const PAUSE: Duration = Duration::from_secs(1);

/// What there is of the conversation with a Bot or a worker.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Written {
    /// What is in the box to write in.
    draft: Vec<Part>,
    /// What goes back there and the page did not take yet, in the order it came.
    returned: Vec<Vec<Part>>,
    /// What was said, until the answer to it ended.
    said: Vec<Text>,
}

/// By the names of the conversations of one Bot.
type OfBot = BTreeMap<String, Written>;

pub struct Drafts {
    all: Arc<Mutex<All>>,
    typed: Sender<()>,
}

struct All {
    folder: PathBuf,
    of: HashMap<String, OfBot>,
    /// The Bots of which something is not in the file yet.
    unwritten: HashSet<String>,
}

impl Drafts {
    /// Reads what the Hako before kept. What was to go back to the box is in it then.
    pub fn new(folder: PathBuf) -> Drafts {
        let mut of = read_all(&folder).unwrap_or_else(|error| {
            log::error!("failed to read what the user wrote to the Bots: {error}");
            HashMap::new()
        });
        of.values_mut()
            .flat_map(BTreeMap::values_mut)
            .for_each(Written::settle);
        let all = Arc::new(Mutex::new(All {
            folder,
            of,
            unwritten: HashSet::new(),
        }));
        let (typed, pauses) = channel();
        let writes = Arc::clone(&all);
        thread::spawn(move || write_in_pauses(&pauses, &writes));
        Drafts { all, typed }
    }

    /// What is in the box of each conversation.
    pub fn all(&self) -> HashMap<String, Vec<Part>> {
        let all = self.lock();
        let written = all.of.values().flatten();
        let written = written.filter(|(_, written)| !written.draft.is_empty());
        written
            .map(|(id, written)| (id.clone(), written.draft.clone()))
            .collect()
    }

    /// What was said in this conversation and no answer ended to, as far as is known.
    pub fn said(&self, id: &str) -> Vec<Text> {
        let all = self.lock();
        let written = all.of.get(bot_of(id)).and_then(|of| of.get(id));
        written.map_or(Vec::new(), |written| written.said.clone())
    }

    /// The IDs of all images in what is kept.
    pub fn pictures(&self) -> HashSet<String> {
        let all = self.lock();
        let parts = all.of.values().flat_map(BTreeMap::values).flat_map(|of| {
            let said = of.said.iter().map(|text| &text.parts);
            said.chain(&of.returned).flatten().chain(&of.draft)
        });
        parts
            .filter_map(|part| match part {
                Part::Image(image) => Some(image.id.clone()),
                _ => None,
            })
            .collect()
    }

    /// This is in the box now.
    pub fn write(&self, id: &str, draft: Vec<Part>) {
        self.lock().change(id, |written| written.draft = draft);
        // The thread ends only with this.
        let _ = self.typed.send(());
    }

    /// The user said this, and it is not in the box any more. The page can be gone by now,
    /// and not say so itself.
    pub fn sent(&self, id: &str, parts: &[Part]) {
        self.lock().change(id, |written| {
            if written.draft == parts {
                written.draft.clear();
            }
        });
    }

    /// Has these of the conversation from now on, and all of its Bot in the file at once.
    pub fn keep(&self, id: &str, said: Vec<Text>, returned: Vec<Vec<Part>>) {
        let mut all = self.lock();
        let is_other = all.change(id, |written| {
            let is_other = written.said != said || written.returned != returned;
            (written.said, written.returned) = (said, returned);
            is_other
        });
        if is_other {
            all.write(bot_of(id));
        }
    }

    /// What was said to the Bot and its workers goes back to the box, as nobody is to read
    /// it by itself any more.
    pub fn take_back(&self, bot: &str) {
        let mut all = self.lock();
        let Some(of) = all.of.get_mut(bot) else {
            return;
        };
        for written in of.values_mut() {
            let said = mem::take(&mut written.said).into_iter();
            let said: Vec<_> = said.map(|text| text.parts).collect();
            if !said.is_empty() {
                written.returned.push(said::joined(said));
                written.settle();
            }
        }
        all.write(bot);
    }

    /// Forgets all that was written to the Bot and its workers.
    pub fn remove(&self, bot: &str) -> io::Result<()> {
        let mut all = self.lock();
        remove(&all.file(bot))?;
        all.of.remove(bot);
        all.unwritten.remove(bot);
        Ok(())
    }

    /// Writes what was typed last, as Hako quits.
    pub fn write_all(&self) {
        self.lock().write_all();
    }

    fn lock(&self) -> MutexGuard<'_, All> {
        lock(&self.all)
    }
}

impl Written {
    /// Has in the box what goes back there, each above what is there, and what waits to be
    /// read only once.
    fn settle(&mut self) {
        if self.said.iter().any(|text| text.parts == self.draft) {
            self.draft.clear();
        }
        for parts in mem::take(&mut self.returned) {
            let draft = mem::take(&mut self.draft);
            self.draft = if draft.is_empty() {
                parts
            } else {
                said::joined(vec![parts, draft])
            };
        }
    }
}

impl All {
    fn change<T>(&mut self, id: &str, change: impl FnOnce(&mut Written) -> T) -> T {
        let bot = bot_of(id);
        let of = self.of.entry(bot.into()).or_default();
        let written = of.entry(id.into()).or_default();
        let before = written.clone();
        let changed = change(written);
        if *written != before {
            self.unwritten.insert(bot.into());
        }
        if *written == Written::default() {
            of.remove(id);
        }
        changed
    }

    fn write_all(&mut self) {
        for bot in self.unwritten.clone() {
            self.write(&bot);
        }
    }

    /// What cannot be written is tried again with the next change.
    fn write(&mut self, bot: &str) {
        let file = self.file(bot);
        let written = match self.of.get(bot).filter(|of| !of.is_empty()) {
            Some(of) => fs::create_dir_all(&self.folder)
                .and_then(|()| write_whole(&file, &serde_json::to_vec(of)?)),
            None => remove(&file),
        };
        match written {
            Ok(()) => drop(self.unwritten.remove(bot)),
            Err(error) => log::error!("failed to keep what the user wrote to a Bot: {error}"),
        }
    }

    fn file(&self, bot: &str) -> PathBuf {
        self.folder.join(format!("{bot}.json"))
    }
}

fn write_in_pauses(typed: &Receiver<()>, all: &Mutex<All>) {
    while typed.recv().is_ok() {
        while typed.recv_timeout(PAUSE).is_ok() {}
        lock(all).write_all();
    }
}

/// By the IDs of the Bots. One that cannot be read is left out, and its file as it is until
/// there is something else to keep.
fn read_all(folder: &Path) -> io::Result<HashMap<String, OfBot>> {
    let files = match fs::read_dir(folder) {
        Ok(files) => files,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(HashMap::new()),
        Err(error) => return Err(error),
    };
    let mut all = HashMap::new();
    for file in files {
        let path = file?.path();
        let Some(bot) = path.file_stem().filter(|_| {
            let extension = path.extension();
            extension.is_some_and(|extension| extension == "json")
        }) else {
            continue;
        };
        match read(&path) {
            Ok(of) => drop(all.insert(bot.to_string_lossy().into_owned(), of)),
            Err(error) => log::error!("failed to read {}: {error}", path.display()),
        }
    }
    Ok(all)
}

/// The error says where, and not what is there.
fn read(path: &Path) -> Result<OfBot, String> {
    let text = fs::read(path).map_err(|error| error.to_string())?;
    serde_json::from_slice(&text).map_err(|error| {
        let (line, column) = (error.line(), error.column());
        format!("{:?}, at line {line} and column {column}", error.classify())
    })
}

fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn lock(all: &Mutex<All>) -> MutexGuard<'_, All> {
    all.lock().unwrap_or_else(PoisonError::into_inner)
}
