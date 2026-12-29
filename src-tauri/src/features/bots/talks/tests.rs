//! The tests of the talks, with what stands in for the window and for Hako Bots.

use std::fs;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::SystemTime;

use hako_runner::messages::{Ended, Worker};

use std::thread;

use hako_runner::Over;
use hako_runner::app::Why;
use hako_runner::claude::{self};
use hako_runner::keep::KEEPS_ALL;
use hako_runner::messages::{
    Event, INITIALIZED, Message, NotStarted, Numbered, Session, Start, What,
};
use serde_json::json;

use super::super::asked::Became;
use super::super::attach::Found;
use super::super::conversation::question::Answer;
use super::super::said::{self, Part};
use super::*;
use crate::features::bots::conversation::{Outcome, What as Shown};
use crate::testing::Folder;

mod asking;
mod bots;
mod hooks;
mod listing;
mod running;
mod saying;
mod unfinished;
mod workers;

const LIMIT: Duration = Duration::from_secs(30);

/// Stands in for the window and for Hako Bots.
struct Outside {
    talks: Talks,
    bots: Bots,
    bot: Bot,
    told: Receiver<Told>,
    notified: Receiver<notices::Told>,
    asked: Receiver<Request>,
    /// Where to say whether the user signed in, for each time they are to.
    sign_ins: Receiver<Sender<bool>>,
    /// Where each Hako Bots says something, the last one last.
    hears: Receiver<Hear>,
    logs: PathBuf,
    folder: Folder,
}

impl Talks {
    pub(super) fn returned(&self) -> HashMap<String, Vec<Returned>> {
        self.written().1
    }
}

struct GivenUp(Sender<bool>);

impl Drop for GivenUp {
    fn drop(&mut self) {
        let _ = self.0.send(false);
    }
}

fn outside(sessions: &[&str], claude_code: Result<PathBuf, String>) -> Outside {
    outside_that(sessions, move |_| {
        claude_code.clone().map(Got::at).map_err(No::Failed)
    })
}

fn outside_that(
    sessions: &[&str],
    claude_code: impl Fn(&dyn Fn(u64, u64)) -> Result<Got, No> + Send + Sync + 'static,
) -> Outside {
    let folder = Folder::new();
    let bots = Bots::new(folder.path());
    let bot = bots.make("Hako", 0, "").unwrap();
    let sessions = sessions.iter().copied().map(String::from).collect();
    bots.change(&bot.id, |bot| bot.sessions = sessions).unwrap();
    fs::create_dir_all(folder.join("logs/-a")).unwrap();
    opened(folder, bot, claude_code)
}

/// Hako is opened with what there is in the folder.
fn opened(
    folder: Folder,
    bot: Bot,
    claude_code: impl Fn(&dyn Fn(u64, u64)) -> Result<Got, No> + Send + Sync + 'static,
) -> Outside {
    let bots = Bots::new(folder.path());
    let logs = folder.join("logs");
    let (ask, asked) = channel();
    let (to_sign_in, sign_ins) = channel();
    let to_sign_in = Mutex::new(to_sign_in);
    let (add, hears): (Sender<Hear>, _) = channel();
    let add = Mutex::new(add);
    let means = Means {
        claude_code: Box::new(claude_code),
        path: Box::new(|| Ok("/opt/tools:/bin".into())),
        hako_bots: Box::new(move |hear| {
            add.lock().unwrap().send(hear).unwrap();
            let ask = ask.clone();
            Ok(Asks::Test(Box::new(move |request: Request| {
                let _ = ask.send(request);
            })))
        }),
        trash: Box::new({
            let trash = folder.join("trash");
            move |folder| fs::rename(folder, &trash).map_err(|error| error.to_string())
        }),
        sign_in: Box::new(move |_| {
            let (done, wait) = channel();
            to_sign_in.lock().unwrap().send(done.clone()).unwrap();
            let going = Box::new(GivenUp(done));
            Ok((going, Box::new(move || wait.recv().unwrap())))
        }),
        home: folder.path().to_path_buf(),
        logs: logs.clone(),
        worktrees: folder.join("worktrees"),
    };
    let (tell, told) = channel();
    let tell = Mutex::new(tell);
    let (notify, notified) = channel();
    let notify = Mutex::new(notify);
    let talks = Talks::with(
        folder.path(),
        means,
        Box::new(move |_, what| {
            let _ = tell.lock().unwrap().send(what);
        }),
        Box::new(move |told| {
            let _ = notify.lock().unwrap().send(told);
        }),
    );
    Outside {
        talks,
        bots,
        bot,
        told,
        notified,
        asked,
        sign_ins,
        hears,
        logs,
        folder,
    }
}

/// One that is at work.
fn worker(number: u64, title: &str) -> Worker {
    Worker {
        number,
        title: title.into(),
        prompt: String::new(),
        folder: PathBuf::new(),
        works_in: PathBuf::new(),
        sessions: Vec::new(),
        worked: 0,
        begun: true,
        working: true,
        cut_off: false,
        unread: false,
        stopped: false,
        chosen: Choice::default(),
        ran_with: Choice::default(),
    }
}

#[test]
fn keeps_the_conversations_that_nobody_went_on_with() {
    let bot = ready(&["old", "new", "none"]);
    let other = bot.bots.make("ghasec", 1, "").unwrap();
    let sessions = vec!["other".into()];
    let change = |bot: &mut Bot| bot.sessions = sessions;
    bot.bots.change(&other.id, change).unwrap();
    let file = |session: &str| bot.logs.join(format!("-a/{session}.jsonl"));
    let before = SystemTime::now() - Duration::from_secs(29 * 86400);
    for session in ["old", "new", "other", "of the user"] {
        let file = fs::File::create(file(session)).unwrap();
        file.set_modified(before).unwrap();
    }
    bot.talks.keep_all().unwrap();

    let time = |session| file(session).metadata().unwrap().modified().unwrap();
    let later = SystemTime::now() + Duration::from_secs(360 * 86400);
    assert!(
        ["old", "new", "other"]
            .map(time)
            .iter()
            .all(|time| *time > later)
    );
    assert_eq!(time("of the user"), before);
}

#[test]
fn makes_a_bot_and_gives_it_another_name() {
    let hako = ready(&[]);
    assert_eq!(hako.talks.make(" \n", 1, "a").unwrap(), None);
    let made = hako.talks.make("ghasec ", 1, "調べる").unwrap().unwrap();
    assert_eq!((made.name.as_str(), made.mark), ("ghasec", 1));
    // Two that are made within a millisecond can be in either order.
    let row = || {
        let mut rows = hako.talks.rows().unwrap();
        rows.retain(|row| row.id == made.id);
        rows.remove(0)
    };
    assert_eq!(row(), made);

    hako.rename(&made.id, "調べもの");
    assert_eq!(hako.row().name, "調べもの");
    hako.talks.open(&made.id).unwrap();
    for (name, is) in [("a\nb", "a b"), (" ", "a b")] {
        hako.rename(&made.id, name);
        while hako.row().name != is {}
        assert_eq!(row().name, is);
    }
}

#[test]
fn changes_only_what_the_user_changed_about_a_bot() {
    let hako = ready(&[]);
    let id = &hako.bot.id;
    let setup = |task: &str| Setup {
        task: task.into(),
        notes: vec![],
    };
    assert_eq!(hako.talks.setup(id).unwrap(), setup(""));
    let set_up = |changes| {
        let row = hako.talks.set_up(id, changes).unwrap();
        assert_eq!(hako.row(), row);
        (row.name, row.mark)
    };
    let task = |task: &str| Changes {
        task: Some(task.into()),
        ..Changes::default()
    };
    assert_eq!(set_up(task("a\n")), ("Hako".into(), 0));
    assert_eq!(hako.talks.setup(id).unwrap(), setup("a\n"));

    hako.open();
    let changes = Changes {
        name: Some(" 箱 ".into()),
        mark: Some(3),
        task: None,
    };
    assert_eq!(set_up(changes), ("箱".into(), 3));
    assert_eq!(hako.talks.setup(id).unwrap(), setup("a\n"));
    // Nothing to see in the name.
    let changes = Changes {
        name: Some("\u{200b}".into()),
        mark: None,
        task: Some(String::new()),
    };
    assert_eq!(set_up(changes), ("箱".into(), 3));
    let bot = &hako.bots.all().unwrap().unwrap()[0];
    assert_eq!((bot.name.as_str(), bot.mark), ("箱", 3));
    assert_eq!(hako.talks.setup(id).unwrap(), setup(""));

    for id in ["none", "../bots"] {
        let is = |error: io::Error| error.kind() == io::ErrorKind::NotFound;
        assert!(hako.talks.setup(id).is_err_and(is));
        assert!(hako.talks.set_up(id, task("a")).is_err_and(is));
    }
}

#[test]
fn deletes_a_bot_once_it_and_its_workers_stopped() {
    const ID: &str = "6a1f0c52-3c0f-4c51-9d0a-0f1d2c3b4a50";
    const OWN: &str = "7b2f0c52-3c0f-4c51-9d0a-0f1d2c3b4a51";
    let hako = ready(&[OWN]);
    hako.log(OWN, "");
    hako.log(ID, "");
    hako.open();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    hako.start();
    let first = Worker {
        sessions: vec![ID.into()],
        ..worker(1, "一つ目")
    };
    hako.happens(&hear, Event::Workers(vec![first.clone()]));
    while hako.row().workers.is_empty() {}

    let (talks, id) = (hako.talks.clone(), hako.bot.id.clone());
    let deleting = thread::spawn(move || talks.delete(&id));
    while hako.told() != Told::Gone {}
    assert_eq!(hako.asked(), Ask::Stop);
    assert!(hako.talks.rows().unwrap().is_empty());
    assert!(hako.talks.is_any_busy() && !hako.say("a"));
    for id in [hako.bot.id.clone(), worker_of(&hako)] {
        assert!(hako.talks.open(&id).is_err());
    }
    let changes = Changes {
        task: Some("a".into()),
        ..Changes::default()
    };
    assert!(hako.talks.set_up(&hako.bot.id, changes).is_err());
    assert_eq!(hako.bots.task(&hako.bot.id).unwrap(), "");
    // It started one just before.
    hako.happens(&hear, Event::Workers(vec![first, worker(2, "二つ目")]));
    hako.happens(&hear, ENDED);
    let mut stopped = [(); 2].map(|()| {
        let request = hako.asked.recv_timeout(LIMIT).unwrap();
        assert_eq!(request.ask, Ask::Stop);
        request.conversation
    });
    stopped.sort();
    let workers = [1, 2].map(|number| format!("{}/w{number}", hako.bot.id));
    assert_eq!(stopped, workers);
    hako.happens_in(&workers[0], &hear, ENDED);
    assert!(!hako.folder.join("trash").exists());
    hear(Said::Message(Message {
        conversation: workers[1].clone(),
        what: What::NotRunning,
    }));

    deleting.join().unwrap().unwrap();
    let id = &hako.bot.id;
    assert!(hako.folder.join("trash").is_dir() && !hako.bots.folder(id).exists());
    assert_eq!(hako.bots.all().unwrap(), Some(vec![]));
    assert!(hako.talks.log(ID).unwrap().is_none());
    assert!(!hako.talks.is_any_busy());
    assert!(hako.talks.open(id).is_err());
}

#[test]
fn deletes_nothing_else_with_a_bot_that_nobody_talked_to() {
    let hako = ready(&[]);
    let logs = hako.folder.join("logs");
    assert_eq!(hako.talks.kept_of(&hako.bot.id).parent().unwrap(), logs);
    for folder in ["-Users-a", "-Users-a-memory"] {
        fs::create_dir_all(logs.join(folder)).unwrap();
    }
    hako.log("of-the-user", "");
    let left = || fs::read_dir(&logs).unwrap().count();
    let before = left();
    hako.talks.delete(&hako.bot.id).unwrap();
    assert_eq!((left(), hako.bots.all().unwrap()), (before, Some(vec![])));
    assert!(hako.talks.log("of-the-user").unwrap().is_some());
}

#[test]
fn a_bot_that_cannot_be_deleted_is_there_again() {
    const ID: &str = "6a1f0c52-3c0f-4c51-9d0a-0f1d2c3b4a50";
    let hako = ready(&[ID]);
    hako.log(ID, &answer("1", "a"));
    // Nothing can be moved over a folder with something in it.
    let trash = hako.folder.join("trash");
    fs::create_dir_all(trash.join("a")).unwrap();
    assert!(hako.talks.delete(&hako.bot.id).is_err());
    assert_eq!(hako.told(), Told::Gone);
    assert_eq!(hako.row().says, "a");
    assert_eq!(hako.talks.rows().unwrap().len(), 1);
    hako.open();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    hako.start();

    fs::remove_dir_all(trash).unwrap();
    let (talks, id) = (hako.talks.clone(), hako.bot.id.clone());
    let deleting = thread::spawn(move || talks.delete(&id));
    while hako.asked() != Ask::Stop {}
    // Hako Bots ends, and nothing runs any more.
    hear(Said::Over(hako_runner::Over::UnknownMessage));
    deleting.join().unwrap().unwrap();
    assert_eq!(hako.talks.rows().unwrap(), []);
    assert!(hako.talks.log(ID).unwrap().is_none());
}

#[test]
fn makes_nothing_for_a_user_without_bots() {
    let bot = ready(&[]);
    let bots = bot.folder.join("bots");
    fs::remove_dir_all(&bots).unwrap();
    bot.talks.keep_all().unwrap();
    assert!(!bots.exists());
}

fn ready(sessions: &[&str]) -> Outside {
    outside(sessions, Ok("/claude".into()))
}

impl Outside {
    fn open(&self) {
        self.talks.open(&self.bot.id).unwrap();
    }

    fn say(&self, text: &str) -> bool {
        self.talks.say(&self.bot.id, &[text.into()], false).unwrap()
    }

    /// The texts of the notices that are there after all of these.
    fn notices(&self) -> Vec<String> {
        let mut there: Vec<Notice> = Vec::new();
        for told in self.notified.try_iter() {
            let is_over = |id: &String| match &told {
                notices::Told::New(notice) => notice.id == *id,
                notices::Told::Over(ids) => ids.contains(id),
            };
            there.retain(|notice| !is_over(&notice.id));
            if let notices::Told::New(notice) = told {
                assert_eq!(notice.title, self.bot.name);
                assert_eq!(notices::bot_of(&notice.id), Some(self.bot.id.as_str()));
                there.push(notice);
            }
        }
        there.into_iter().map(|notice| notice.body).collect()
    }

    /// The names of all that there is to offer after a `/`.
    fn offers(&self) -> Vec<String> {
        let commands = self.talks.commands(&self.bot.id);
        let names = commands.find("", true).into_iter();
        names.map(|offer| offer.name.clone()).collect()
    }

    fn rename(&self, id: &str, name: &str) {
        let name = Some(name.into());
        let changes = Changes {
            name,
            ..Changes::default()
        };
        self.talks.set_up(id, changes).unwrap();
    }

    /// In the place of an answer to what the Bot asks.
    fn reply(&self, text: &str) -> bool {
        self.talks.say(&self.bot.id, &[text.into()], true).unwrap()
    }

    /// The next one besides what is of the list alone.
    fn told(&self) -> Told {
        loop {
            match self.told.recv_timeout(LIMIT).unwrap() {
                Told::Row(_) | Told::Answered => {}
                told => return told,
            }
        }
    }

    /// The next one of the list.
    fn row(&self) -> Row {
        loop {
            if let Told::Row(row) = self.told.recv_timeout(LIMIT).unwrap() {
                return row;
            }
        }
    }

    fn asks(&self) -> Ask {
        let request = self.asked.recv_timeout(LIMIT).unwrap();
        assert_eq!(request.conversation, self.bot.id);
        request.ask
    }

    /// The next one besides [`Ask::Forget`].
    fn asked(&self) -> Ask {
        loop {
            match self.asks() {
                Ask::Forget { .. } => {}
                ask => return ask,
            }
        }
    }

    fn start(&self) -> Start {
        match self.asked() {
            Ask::Start(start) => start,
            other => panic!("{other:?}"),
        }
    }

    /// Besides [`Ask::Forget`].
    fn asks_nothing(&self) {
        while let Ok(request) = self.asked.recv_timeout(Duration::from_millis(50)) {
            assert!(matches!(request.ask, Ask::Forget { .. }), "{request:?}");
        }
    }

    /// It is to run again, and has ended for that.
    fn make_way(&self, hear: &Hear, conversation: &str) {
        loop {
            let asked = self.asked.recv_timeout(LIMIT).unwrap();
            if !matches!(asked.ask, Ask::Forget { .. }) {
                assert_eq!(asked, request(conversation, Ask::StopOne));
                break;
            }
        }
        self.asks_nothing();
        self.happens_in(conversation, hear, ENDED);
    }

    /// What was said, by its ID, with the text.
    fn sent(&self) -> (String, String) {
        let Ask::Send { line } = self.asked() else {
            panic!();
        };
        let line: serde_json::Value = serde_json::from_str(&line).unwrap();
        let text = |value: &serde_json::Value| value.as_str().unwrap().to_string();
        (text(&line["uuid"]), text(&line["message"]["content"]))
    }

    fn happens(&self, hear: &Hear, event: Event) {
        self.happens_in(&self.bot.id, hear, event);
    }

    fn happens_in(&self, conversation: &str, hear: &Hear, event: Event) {
        hear(Said::Message(Message {
            conversation: conversation.into(),
            what: What::Happened(Numbered { number: 1, event }),
        }));
    }

    fn line(&self, hear: &Hear, line: &str) {
        self.happens(hear, Event::Output { line: line.into() });
    }

    fn state(&self, hear: &Hear, state: &str, session: &str) {
        self.line(
            hear,
            &format!(r#"{{"type":"system","subtype":"session_state_changed","state":"{state}","session_id":"{session}"}}"#),
        );
    }

    fn sessions(&self) -> Vec<String> {
        self.bots.all().unwrap().unwrap().remove(0).sessions
    }

    fn log(&self, session: &str, lines: &str) {
        fs::write(self.logs.join(format!("-a/{session}.jsonl")), lines).unwrap();
    }
}

fn answer(id: &str, text: &str) -> String {
    format!(
        r#"{{"type":"assistant","uuid":"{id}","timestamp":"2026-12-24T00:00:00Z","message":{{"content":[{{"type":"text","text":"{text}"}}]}}}}"#
    )
}

fn texts(items: &[Item]) -> Vec<&str> {
    items
        .iter()
        .map(|item| match &item.what {
            Shown::Said { parts } => match &parts[0] {
                Part::Text(text) | Part::Command(text) => text.as_str(),
                other => panic!("{other:?}"),
            },
            Shown::Answer { text, .. } => text,
            other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
fn loses_no_conversation_when_it_cannot_look_for_it() {
    let hako = ready(&["a"]);
    hako.log("a", &(answer("a", "a") + "\n"));
    hako.open();
    hako.start();
    let hear = hako.hears.recv().unwrap();
    hear(Said::Over(hako_runner::Over::UnknownMessage));

    let away = hako.folder.join("away");
    fs::rename(&hako.logs, &away).unwrap();
    fs::write(&hako.logs, "").unwrap();
    // It did nothing, so there is nothing to say.
    while hako.told() != Told::Now(State::Idle) {}
    hako.say("やあ");
    while !matches!(hako.told(), Told::Now(State::Failed(_))) {}
    fs::remove_file(&hako.logs).unwrap();
    fs::rename(&away, &hako.logs).unwrap();
    hako.say("やあ");
    assert_eq!(hako.start().session, Session::Resume("a".into()));
}

const RUN: &str = "このコマンドの実行を許可しますか？";
/// The notice of it.
const ASKS: &str = "コマンドの実行の許可を求めています";

const ENDED: Event = Event::Ended(Ended {
    asked: false,
    cut_off: false,
    background: false,
    status: String::new(),
    error: String::new(),
});

/// It was at work.
fn cut_off() -> Event {
    Event::Ended(Ended {
        asked: false,
        cut_off: true,
        background: false,
        status: "signal: 9 (SIGKILL)".into(),
        error: String::new(),
    })
}

fn broke_off() -> State {
    State::Failed(Trouble::broke_off("signal: 9 (SIGKILL)".into()))
}

fn began(id: &str) -> String {
    format!(r#"{{"type":"command_lifecycle","command_uuid":"{id}","state":"started"}}"#)
}

/// The Bot reads the first one, and the others are in the queue. Gives the IDs.
fn busy(hako: &Outside, texts: &[&str]) -> (Hear, Vec<String>) {
    hako.open();
    hako.start();
    let hear = hako.hears.recv().unwrap();
    let ids = texts.iter().map(|text| {
        assert!(hako.say(text));
        let (id, said) = hako.sent();
        assert_eq!(said, *text);
        id
    });
    let ids: Vec<_> = ids.collect();
    hako.state(&hear, "running", "s");
    hako.line(&hear, &began(&ids[0]));
    while hako.told.try_recv().is_ok() {}
    (hear, ids)
}

fn in_queue(told: &Told) -> Vec<String> {
    let Told::Queue(queue) = told else {
        panic!("{told:?}");
    };
    queue.iter().map(|text| said::text(&text.parts)).collect()
}

impl Outside {
    /// What Claude Code is asked for, with the ID of that.
    fn control(&self) -> (String, serde_json::Value) {
        let Ask::Send { line } = self.asked() else {
            panic!();
        };
        let mut line: serde_json::Value = serde_json::from_str(&line).unwrap();
        let id = line["request_id"].as_str().unwrap().into();
        (id, line["request"].take())
    }

    fn answers(&self, hear: &Hear, request: &str, answer: &serde_json::Value) {
        let line = json!({"type": "control_response", "response": {
            "subtype": "success", "request_id": request, "response": answer,
        }});
        self.line(hear, &line.to_string());
    }

    fn queue(&self) -> Vec<String> {
        let all = self.talks.lock();
        let queue = all.talks[&self.bot.id].waiting.queue();
        queue.iter().map(|text| said::text(&text.parts)).collect()
    }
}

#[test]
fn a_window_that_comes_later_knows_since_when_the_conversation_is_made_shorter() {
    let hako = ready(&[]);
    let (hear, _) = busy(&hako, &["やあ"]);
    let line = r#"{"type":"system","subtype":"status","status":"compacting","written_at":"t"}"#;
    hako.line(&hear, line);
    let since = Some("t".to_string());
    assert_eq!(
        hako.told(),
        Told::Changed(vec![Change::Compacts(since.clone())])
    );
    hako.open();
    assert!(matches!(hako.told(), Told::Opened { compacting, .. } if compacting == since));

    // Claude Code is gone in the middle of it.
    hako.happens(&hear, ENDED);
    assert_eq!(hako.told(), Told::Changed(vec![Change::Compacts(None)]));
}

#[test]
fn has_what_there_is_to_offer_also_after_claude_code_ended() {
    let hako = ready(&[]);
    assert!(hako.offers().is_empty());
    let (hear, _) = busy(&hako, &["やあ"]);
    let command = |name: &str| json!({"name": name, "description": "x", "argumentHint": ""});
    hako.answers(&hear, INITIALIZED, &json!({"commands": [command("a")]}));
    assert_eq!(hako.told(), Told::Commands);
    assert_eq!(hako.offers(), ["a"]);

    let changed = json!({
        "type": "system",
        "subtype": "commands_changed",
        "commands": [command("a"), command("b")],
    });
    hako.line(&hear, &changed.to_string());
    assert_eq!(hako.told(), Told::Commands);
    hako.happens(&hear, ENDED);
    assert_eq!(hako.offers(), ["a", "b"]);
}

/// What Claude Code says to someone who is not signed in.
const SIGNED_OUT: &str = r#"{"type":"assistant","uuid":"e","message":{"role":"assistant","model":"<synthetic>","content":[{"type":"text","text":"a"}]},"is_api_error_message":true,"error":"authentication_failed","api_error":"no_credential"}"#;

#[test]
fn has_notes_in_the_place_of_what_claude_code_remembers() {
    let hako = ready(&[]);
    hako.open();
    let start = hako.start();
    assert_eq!(start.arguments[0], "--settings");
    let settings: serde_json::Value = serde_json::from_str(&start.arguments[1]).unwrap();
    let expected = json!({
        "env": {"CLAUDE_CODE_DISABLE_AUTO_MEMORY": "1"},
        KEEPS_ALL.0: KEEPS_ALL.1,
    });
    assert_eq!(settings, expected);
    // So that its first search finds a folder.
    assert!(hako.bots.folder(&hako.bot.id).join("knowledge").is_dir());

    // A repository is not only for the workers of Hako.
    let of_workers = start.workers.unwrap().arguments.concat();
    assert!(!of_workers.contains("AUTO_MEMORY") && !of_workers.contains("knowledge"));
}

#[test]
fn has_what_was_remembered_among_its_notes_once() {
    let hako = ready(&[]);
    let id = &hako.bot.id;
    let folder = hako.bots.folder(id);
    let carried_over = |is: Option<bool>| {
        if let Some(is) = is {
            let change = |bot: &mut Bot| bot.carried_over = is;
            hako.bots.change(id, change).unwrap();
        }
        hako.bots.all().unwrap().unwrap()[0].carried_over
    };
    // There was never anything to carry over for a new one.
    assert!(carried_over(None));
    carried_over(Some(false));
    let memory = hako.talks.kept_of(id).join("memory");
    fs::create_dir_all(&memory).unwrap();
    for file in ["MEMORY.md", "a.md", "b.md"] {
        fs::write(memory.join(file), file).unwrap();
    }
    let files = || {
        let notes = hako.talks.setup(id).unwrap().notes.into_iter();
        let mut files: Vec<_> = notes.map(|note| note.file).collect();
        files.sort();
        files
    };

    // It cannot write there, and works all the same.
    fs::write(folder.join("knowledge"), "").unwrap();
    assert!(hako.talks.setup(id).is_err());
    hako.open();
    hako.start();
    assert!(!carried_over(None));

    fs::remove_file(folder.join("knowledge")).unwrap();
    assert_eq!(files(), ["a.md", "b.md"]);
    assert!(carried_over(None));
    // The Bot deleted one since.
    fs::remove_file(folder.join("knowledge/a.md")).unwrap();
    assert_eq!(files(), ["b.md"]);
    fs::remove_dir_all(folder.join("knowledge")).unwrap();
    assert!(files().is_empty());
    assert!(folder.join("knowledge").is_dir());
}

/// The error is the one that says so.
#[test]
fn a_folder_that_is_gone_is_not_there_again_for_the_notes() {
    let hako = ready(&[]);
    let folder = hako.bots.folder(&hako.bot.id);
    fs::remove_dir(&folder).unwrap();
    hako.open();
    hako.start();
    assert!(!folder.exists());
}

/// Has all of them end, and waits until Hako Bots is to.
fn end_all(hako: &Outside) -> thread::JoinHandle<()> {
    let talks = hako.talks.clone();
    let ending = thread::spawn(move || talks.end_all());
    while !hako.talks.lock().is_ending {
        assert!(!ending.is_finished());
        thread::yield_now();
    }
    ending
}

/// Hako Bots ended, as nobody could ask it for anything any more.
fn closed() -> Said {
    Said::Over(Over::Itself(hako_runner::app::Why::Closed))
}

#[test]
fn says_so_when_the_conversation_cannot_be_read_and_tries_again() {
    let hako = ready(&["a"]);
    hako.log("a", &(answer("a", "a") + "\n"));
    let away = hako.folder.join("away");
    fs::rename(&hako.logs, &away).unwrap();
    fs::write(&hako.logs, "").unwrap();
    hako.open();
    assert!(matches!(
        hako.told(),
        Told::Opened { state: State::Failed(why), .. } if why.goes_on.is_some()
    ));
    assert!(!hako.say("やあ"));

    fs::remove_file(&hako.logs).unwrap();
    fs::rename(&away, &hako.logs).unwrap();
    hako.talks.go_on(&hako.bot.id).unwrap();
    assert!(matches!(hako.told(), Told::Opened { items, .. } if items.len() == 1));
    hako.start();
}

#[test]
fn has_one_bot_at_first() {
    let folder = Folder::new();
    let talks = Talks::new(
        folder.path(),
        folder.path(),
        |_| panic!("it is not for work"),
        |_, told| panic!("{told:?}"),
        |told| panic!("{told:?}"),
    );
    let rows = talks.rows().unwrap();
    assert_eq!((rows.len(), rows[0].name.as_str()), (1, "Hako"));
    assert_eq!(talks.rows().unwrap(), rows);
}

fn worker_of(hako: &Outside) -> String {
    format!("{}/w1", hako.bot.id)
}

/// The window comes to the front for a moment.
const SEEN: fn(&Outside, &Hear) = |hako, _| {
    hako.talks.in_front(true);
    hako.talks.in_front(false);
};

fn trouble(error: &str) -> String {
    let content = json!([{"type": "text", "text": "API Error"}]);
    json!({
        "type": "assistant", "uuid": "9", "is_api_error_message": true, "error": error,
        "message": {"model": "<synthetic>", "content": content},
    })
    .to_string()
}

fn asks_to_run(id: &str, command: &str) -> String {
    format!(
        r#"{{"type":"control_request","request_id":"{id}","request":{{"subtype":"can_use_tool","tool_name":"Bash","input":{{"command":"{command}"}}}}}}"#
    )
}

#[test]
fn makes_uuids_of_the_random_kind() {
    let (one, other) = (new_uuid().unwrap(), new_uuid().unwrap());
    assert_ne!(one, other);
    let kinds: Vec<_> = one.split('-').map(str::len).collect();
    assert_eq!(kinds, [8, 4, 4, 4, 12]);
    assert_eq!(one.as_bytes()[14], b'4');
    assert!(b"89ab".contains(&one.as_bytes()[19]));
}

#[test]
fn there_has_to_be_such_a_bot() {
    let folder = Folder::new();
    let talks = Talks::new(
        folder.path(),
        folder.path(),
        |_| panic!("it is not for work"),
        |_, told| panic!("{told:?}"),
        |told| panic!("{told:?}"),
    );
    assert!(talks.open("none").is_err());
    assert!(!talks.say("none", &["やあ".into()], false).unwrap());
    assert_eq!(talks.output("none", "1"), None);
}
