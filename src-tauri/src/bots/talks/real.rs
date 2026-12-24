//! With the real Hako Bots and Claude Code, and a server in here in the place of
//! the model, so nobody has to be signed in and nothing is paid for. It is the
//! whole way that a text goes, but for the window. `HAKO_CLAUDE_CODE` is the path
//! of the one to try, and Hako Bots has to be built:
//!
//! ```sh
//! cargo build --package hako-runner
//! HAKO_CLAUDE_CODE="$(which claude)" cargo test bots::talks::real -- --ignored
//! ```

use std::fs::{self, Permissions};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use hako_runner::HakoBots;
use hako_runner::messages::Worker;
use serde_json::{Value, json};

use super::*;
use crate::bots::conversation::{Part, What as Shown};
use crate::testing::Folder;

const LIMIT: Duration = Duration::from_secs(60);

/// All that the model was asked.
type Questions = Arc<Mutex<Vec<String>>>;

/// Stands in for the server of Anthropic. The model says "fine" to everything, but
/// to `use <tool> <input>`, which it does.
fn serve() -> (String, Questions) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let questions = Questions::default();
    let all = questions.clone();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let questions = questions.clone();
            thread::spawn(move || answer(stream, &questions));
        }
    });
    (address, all)
}

fn answer(stream: TcpStream, questions: &Questions) -> Option<()> {
    let mut from = BufReader::new(stream.try_clone().ok()?);
    let mut to = stream;
    let mut first = String::new();
    from.read_line(&mut first).ok()?;
    let mut length = 0;
    loop {
        let mut header = String::new();
        from.read_line(&mut header).ok()?;
        if header.trim().is_empty() {
            break;
        }
        if let Some(value) = header.to_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().ok()?;
        }
    }
    let mut body = vec![0; length];
    from.read_exact(&mut body).ok()?;
    if !first.starts_with("POST /v1/messages?") {
        let none = "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
        return to.write_all(none.as_bytes()).ok();
    }
    let question: Value = serde_json::from_slice(&body).ok()?;
    // Since it last answered.
    let messages = question["messages"].as_array()?.iter().rev();
    let messages = messages.take_while(|message| message["role"] != "assistant");
    let said: Vec<&str> = messages.flat_map(texts).collect();
    let to_use = said.iter().find_map(|text| {
        let (tool, input) = text.lines().last()?.strip_prefix("use ")?.split_once(' ')?;
        let id = format!("toolu_{}", input.len());
        // The questions that Claude Code asks for itself have none. What was said
        // before the user stopped it comes along with what was said after.
        let asked = question["messages"].to_string().contains(&id);
        (question["tools"][0].is_object() && !asked).then(|| (id, tool.to_string(), input))
    });
    questions.lock().unwrap().push(question.to_string());
    let (block, delta, reason) = match to_use {
        Some((id, tool, input)) => (
            json!({"type": "tool_use", "id": id, "name": tool, "input": {}}),
            json!({"type": "input_json_delta", "partial_json": input}),
            "tool_use",
        ),
        None => (
            json!({"type": "text", "text": ""}),
            json!({"type": "text_delta", "text": "fine"}),
            "end_turn",
        ),
    };

    let mut text = String::from(
        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n",
    );
    for event in [
        json!({"type": "message_start", "message": {
            "id": "msg_1", "type": "message", "role": "assistant", "model": "claude", "content": [],
            "stop_reason": null, "stop_sequence": null,
            "usage": {"input_tokens": 1, "output_tokens": 1},
        }}),
        json!({"type": "content_block_start", "index": 0,
            "content_block": block}),
        json!({"type": "content_block_delta", "index": 0,
            "delta": delta}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "message_delta", "delta": {"stop_reason": reason, "stop_sequence": null},
            "usage": {"output_tokens": 1}}),
        json!({"type": "message_stop"}),
    ] {
        let name = event["type"].as_str()?;
        text.push_str(&format!("event: {name}\ndata: {event}\n\n"));
    }
    to.write_all(text.as_bytes()).ok()
}

fn texts(message: &Value) -> Vec<&str> {
    let blocks = message["content"].as_array().into_iter().flatten();
    let texts = blocks.filter_map(|block| block["text"].as_str());
    message["content"]
        .as_str()
        .into_iter()
        .chain(texts)
        .collect()
}

/// A Hako that was just started, and the items as a window has them that only
/// goes by what it is told.
struct Hako {
    talks: Talks,
    told: Receiver<Told>,
    bot: String,
    items: Vec<Item>,
}

fn hako(folder: &Folder, bot: &str, claude_code: &Path) -> Hako {
    let hako_bots = std::env::current_exe().unwrap();
    let hako_bots = hako_bots.parent().unwrap().with_file_name("hako-bots");
    assert!(hako_bots.is_file(), "{} is not built", hako_bots.display());
    // As the one in the data folder of Hako.
    let copy = folder.join("Hako Bots.app/Contents/MacOS/hako-bots");
    if !copy.exists() {
        fs::create_dir_all(copy.parent().unwrap()).unwrap();
        fs::write(folder.join("Hako Bots.app/Contents/Info.plist"), "").unwrap();
        fs::copy(&hako_bots, &copy).unwrap();
    }

    let claude_code = claude_code.to_path_buf();
    let means = Means {
        claude_code: Box::new(move || Ok(claude_code.clone())),
        path: Box::new(|| Ok(std::env::var("PATH").unwrap())),
        hako_bots: Box::new(move |hear| {
            let hako_bots = HakoBots::start(&hako_bots, &copy, hear).unwrap();
            Ok(Box::new(move |request| hako_bots.ask(request)))
        }),
        logs: folder.join("home/.claude/projects"),
        worktrees: folder.join("home/.hako/worktrees"),
    };
    let (tell, told) = channel();
    let tell = Mutex::new(tell);
    let tell: Tell = Box::new(move |_, what| {
        let _ = tell.lock().unwrap().send(what);
    });
    let mut hako = Hako {
        talks: Talks::with(Bots::new(folder.path()), means, tell),
        told,
        bot: bot.into(),
        items: Vec::new(),
    };
    hako.talks.open(bot).unwrap();
    hako.until_idle();
    hako
}

impl Hako {
    fn until_idle(&mut self) {
        let asks = self.until_idle_or_asks();
        assert!(asks.is_none(), "{asks:?}");
    }

    fn until_idle_or_asks(&mut self) -> Option<Question> {
        loop {
            match self.told.recv_timeout(LIMIT).unwrap() {
                Told::Row(_) | Told::Waiting(_) => {}
                Told::Opened { items, .. } => self.items = items,
                Told::Changed(changes) => changes.into_iter().for_each(|change| self.take(change)),
                Told::Now(State::Idle) => return None,
                Told::Now(State::Asks(question)) => return Some(question),
                Told::Now(State::Failed(why)) => panic!("{why:?}"),
                Told::Now(_) => {}
            }
        }
    }

    fn take(&mut self, change: Change) {
        let items = &mut self.items;
        match change {
            Change::Add { item, before: None } => items.push(item),
            Change::Replace(item) => {
                let at = items.iter().position(|is| is.id == item.id).unwrap();
                items[at] = item;
            }
            Change::Writes(_) | Change::Written => {}
            other => panic!("{other:?}"),
        }
    }

    fn say(&mut self, text: &str) {
        assert!(self.talks.say(&self.bot, text).unwrap());
        self.until_idle();
    }

    fn shown(&self) -> Vec<String> {
        let words = |item: &Item| match &item.what {
            Shown::Said { parts } => match &parts[..] {
                [Part::Text(text) | Part::Command(text)] => text.clone(),
                other => panic!("{other:?}"),
            },
            Shown::Answer { text, .. } => text.clone(),
            Shown::Cleared => "---".into(),
            Shown::Step { end: Some(end), .. } => format!("{:?}", end.outcome),
            Shown::Asked { reply, .. } => format!("{reply:?}"),
            other => panic!("{other:?}"),
        };
        self.items.iter().map(words).collect()
    }
}

/// The Bot, and a Claude Code of its own to run.
fn ready() -> (Folder, Questions, Bots, String, PathBuf) {
    let folder = Folder::new();
    let (address, questions) = serve();
    let claude_code = folder.join("claude");
    let program = std::env::var("HAKO_CLAUDE_CODE").expect("HAKO_CLAUDE_CODE is its path");
    fs::write(
        &claude_code,
        format!(
            "#!/bin/sh
            export HOME='{}/home' ANTHROPIC_BASE_URL='{address}' CLAUDE_CODE_OAUTH_TOKEN=none
            export CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1
            exec '{program}' \"$@\"",
            folder.path().display()
        ),
    )
    .unwrap();
    fs::set_permissions(&claude_code, Permissions::from_mode(0o755)).unwrap();
    fs::create_dir(folder.join("home")).unwrap();
    let bots = Bots::new(folder.path());
    let bot = bots.make("Hako", 0).unwrap().id;
    (folder, questions, bots, bot, claude_code)
}

#[test]
#[ignore = "needs Claude Code"]
fn goes_on_after_hako_quit_and_has_what_was_said_before_a_clear() {
    let (folder, questions, bots, bot, claude_code) = ready();

    let mut first = hako(&folder, &bot, &claude_code);
    for text in ["やあ", "/clear", "次"] {
        first.say(text);
    }
    let expected = ["やあ", "fine", "/clear", "---", "次", "fine"];
    assert_eq!(first.shown(), expected);
    let items = first.items.clone();
    drop(first.talks);
    // It is over once nobody has anything to tell any more.
    while first.told.recv_timeout(LIMIT).is_ok() {}

    let mut next = hako(&folder, &bot, &claude_code);
    assert_eq!(next.items, items);
    next.say("続き");
    let question = questions.lock().unwrap().last().unwrap().clone();
    assert!(question.contains("次") && !question.contains("やあ"));

    let sessions = bots.all().unwrap().unwrap().remove(0).sessions;
    assert_eq!(sessions.len(), 2);
    for session in sessions {
        let file = next.talks.log(&session).unwrap().unwrap();
        let time = file.metadata().unwrap().modified().unwrap();
        let ahead = time.duration_since(SystemTime::now()).unwrap();
        assert!(ahead > Duration::from_secs(360 * 86400), "{ahead:?}");
    }
}

#[test]
#[ignore = "needs Claude Code"]
fn waits_for_what_the_user_answers() {
    let (folder, questions, _, bot, claude_code) = ready();
    fs::create_dir_all(folder.join("home/.claude")).unwrap();
    let settings = json!({"permissions": {"ask": ["Bash(touch *)"]}}).to_string();
    fs::write(folder.join("home/.claude/settings.json"), settings).unwrap();
    let mut hako = hako(&folder, &bot, &claude_code);
    let asks = |hako: &mut Hako, name: &str| {
        let file = folder.join(name);
        let input = json!({"command": format!("touch {}", file.display()), "description": "作る"});
        assert!(hako.talks.say(&bot, &format!("use Bash {input}")).unwrap());
        let question = hako.until_idle_or_asks().unwrap();
        assert_eq!(question.about, About::Run);
        assert_eq!(question.description.as_deref(), Some("作る"));
        (file, question.id)
    };

    let (file, id) = asks(&mut hako, "yes");
    hako.talks.answer(&hako.bot, &id, &Answer::Yes);
    hako.until_idle();
    assert!(file.exists());

    let (file, id) = asks(&mut hako, "refused");
    hako.talks.answer(&hako.bot, &id, &Answer::No);
    hako.until_idle();
    assert!(!file.exists());

    let (file, _) = asks(&mut hako, "later");
    let asked = questions.lock().unwrap().len();
    hako.say("あとで");
    assert!(!file.exists());
    // It is told once, with what became of the command.
    let after = questions.lock().unwrap()[asked..].to_vec();
    assert!(after[0].contains("Follow it.") && after[0].contains("あとで"));

    let shown: Vec<_> = hako.shown();
    let shown: Vec<_> = shown
        .iter()
        .filter(|text| !text.starts_with("use "))
        .collect();
    assert_eq!(
        shown,
        ["Done", "fine", "Refused", "Refused", "あとで", "fine"]
    );

    let choose = |question: &str| {
        let options =
            json!([{ "label": "1", "description": "" }, { "label": "2", "description": "" }]);
        let one = json!({ "question": question, "header": "a", "multiSelect": false, "options": options });
        let two =
            json!({ "question": "b", "header": "b", "multiSelect": true, "options": options });
        format!("use AskUserQuestion {}", json!({ "questions": [one, two] }))
    };
    assert!(hako.talks.say(&bot, &choose("one?")).unwrap());
    let question = hako.until_idle_or_asks().unwrap();
    assert_eq!(question.about, About::Ask("one?".into()));
    let chosen = vec![vec!["2".into()], vec!["1".into(), "ほか".into()]];
    hako.talks
        .answer(&hako.bot, &question.id, &Answer::Chosen(chosen));
    hako.until_idle();
    assert!(hako.talks.say(&bot, &choose("another?")).unwrap());
    hako.until_idle_or_asks().unwrap();
    hako.say("先に");
    let shown: Vec<_> = hako.shown();
    let shown: Vec<_> = shown[9..]
        .iter()
        .filter(|text| !text.starts_with("use "))
        .collect();
    assert_eq!(
        shown,
        [
            r#"Some(Answers([["2"], ["1", "ほか"]]))"#,
            "fine",
            "Some(Skipped)",
            "先に",
            "fine"
        ]
    );
}

/// Which wakes it up once the worker is done.
#[test]
#[ignore = "needs Claude Code"]
fn has_a_worker_work_and_is_told_what_it_said() {
    let (folder, questions, bots, bot, claude_code) = ready();
    fs::create_dir(folder.join("a")).unwrap();
    let task = json!({"title": "題名", "folder": folder.join("a"), "prompt": "work"});
    let mut hako = hako(&folder, &bot, &claude_code);
    hako.say(&format!("use mcp__hako__start_worker {task}"));

    let since = Instant::now();
    let asked = |part: &str| {
        while since.elapsed() < LIMIT {
            let all = questions.lock().unwrap().clone();
            if let Some(question) = all.iter().find(|question| question.contains(part)) {
                return question.clone();
            }
            thread::sleep(Duration::from_millis(20));
        }
        panic!("nothing with {part}");
    };
    asked(r#"You are \"Hako\", a Bot in Hako"#);
    let worker = asked(r#"You work for \"Hako\", another"#);
    assert!(!worker.contains("start_worker"));
    asked(r#"<worker id=\"w1\""#);

    let is_done = |worker: &Worker| !worker.working && !worker.unread && worker.begun;
    while !bots.all().unwrap().unwrap()[0].workers.iter().any(is_done) {
        assert!(since.elapsed() < LIMIT);
        thread::sleep(Duration::from_millis(20));
    }
}
