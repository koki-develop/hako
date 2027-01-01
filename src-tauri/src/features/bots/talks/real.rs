//! With the real Hako Bots and Claude Code, and a server in here in the place of
//! the model, so nobody has to be signed in and nothing is paid for. It is the
//! whole way that a text goes, but for the window. `HAKO_CLAUDE_CODE` is the path
//! of the one to try:
//!
//! ```sh
//! HAKO_CLAUDE_CODE="$(which claude)" cargo test bots::talks::real -- --ignored
//! ```

use std::fs::{self, Permissions};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, LazyLock, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use hako_runner::HakoBots;
use hako_runner::claude::Model;
use hako_runner::messages::Worker;
use serde_json::{Value, json};

use super::super::attach::Found;
use super::super::conversation::question::Answer;
use super::super::said::{self, Part};
use super::super::schedules::Clock;
use super::super::waiting::Text;
use super::*;
use crate::features::bots::conversation::What as Shown;
use crate::features::bots::conversation::question::{About, Shown as What};
use crate::features::bots::conversation::{Outcome, Tool};
use crate::testing::Folder;

mod handover;

const LIMIT: Duration = Duration::from_secs(60);

/// All that the model was asked.
type Questions = Arc<Mutex<Vec<String>>>;

/// Stands in for the server of Anthropic. The model says "fine" to everything, but
/// to `use <tool> <input>`, which it does. To `long` it says more until it is stopped,
/// to `chart` with a part of a kind that is not there yet, after `much` there is no room for more, a summary takes a while where `slowly` was
/// said, and once `use it up` was said the plan of the user is used up.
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

/// The first line of what is asked for, and the body.
fn request(stream: &TcpStream) -> Option<(String, Vec<u8>)> {
    let mut from = BufReader::new(stream.try_clone().ok()?);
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
    Some((first, body))
}

fn answer(stream: TcpStream, questions: &Questions) -> Option<()> {
    let (first, body) = request(&stream)?;
    let mut to = stream;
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
        // Another Bot can say it too, and give the ID of what it asks for.
        let text = text.trim_end().trim_end_matches("\n</bot>");
        let (tool, input) = text.lines().last()?.strip_prefix("use ")?.split_once(' ')?;
        let request = text.split_once("request=\"").map(|(_, rest)| &rest[..8]);
        let input = input.replace("REQUEST", request.unwrap_or("REQUEST"));
        let id = format!("toolu_{}", input.len());
        // The questions that Claude Code asks for itself have none. What was said
        // before the user stopped it comes along with what was said after.
        let asked = question["messages"].to_string().contains(&id);
        (question["tools"][0].is_object() && !asked).then(|| (id, tool.to_string(), input))
    });
    let is_long = said.iter().any(|text| text.lines().last() == Some("long"));
    questions.lock().unwrap().push(question.to_string());
    let is_over = |question: &String| question.contains("use it up");
    if questions.lock().unwrap().iter().any(is_over) {
        thread::sleep(Duration::from_secs(1));
        let error = json!({"type": "error", "error": {"type": "rate_limit_error", "message": ""}});
        let reset = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() + 3600;
        let limited = format!(
            "HTTP/1.1 429 Too Many Requests\r\ncontent-type: application/json\r\n\
             connection: close\r\n\
             anthropic-ratelimit-unified-status: rejected\r\n\
             anthropic-ratelimit-unified-representative-claim: five_hour\r\n\
             anthropic-ratelimit-unified-reset: {reset}\r\n\r\n{error}"
        );
        return to.write_all(limited.as_bytes()).ok();
    }
    let is_down = said.iter().any(|text| text.lines().last() == Some("down"));
    let asked = questions.lock().unwrap().len();
    if is_down && asked < 5 {
        let down = "HTTP/1.1 529 Overloaded\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
        return to.write_all(down.as_bytes()).ok();
    }
    // Claude Code asks for a summary in many words of its own.
    let is_summary = said.iter().any(|text| text.contains("detailed summary"));
    if is_summary && question.to_string().contains("slowly") {
        thread::sleep(Duration::from_secs(3));
    }
    let is_chart = said.iter().any(|text| text.lines().last() == Some("chart"));
    let is_much = !is_summary && said.iter().any(|text| text.lines().last() == Some("much"));
    let read = if is_much { 990_000 } else { 1 };
    let (block, delta, reason) = match to_use {
        // It comes at once, as Claude Code cannot put together what it does not know.
        None if is_chart => (
            json!({"type": "chart", "data": [1, 2]}),
            json!(null),
            "end_turn",
        ),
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
            "usage": {"input_tokens": read, "output_tokens": 1},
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
        if event["delta"].is_null() && event["type"] == "content_block_delta" {
            continue;
        }
        let name = event["type"].as_str()?;
        let event = format!("event: {name}\ndata: {event}\n\n");
        text.push_str(&event);
        if is_long && name == "content_block_delta" {
            to.write_all(text.as_bytes()).ok()?;
            let since = Instant::now();
            while since.elapsed() < LIMIT {
                thread::sleep(Duration::from_millis(20));
                to.write_all(event.as_bytes()).ok()?;
            }
        }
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
    state: State,
    is_writing: bool,
    is_compacting: bool,
    asking: Vec<WorkerAsks>,
    known: Vec<Known>,
    queue: Vec<Text>,
    held: Option<Vec<String>>,
    returned: Vec<String>,
    runs: Runs,
}

/// Builds Hako Bots and gives where Cargo says that it is. Where a test is says nothing of
/// that: how Cargo lays out what it builds changes.
fn build() -> PathBuf {
    let built = Command::new(env!("CARGO"))
        .args(["build", "--package", "hako-runner", "--bin", "hako-bots"])
        .args(["--message-format", "json"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stderr(Stdio::inherit())
        .output()
        .unwrap();
    assert!(built.status.success(), "{}", built.status);
    let messages = String::from_utf8(built.stdout).unwrap();
    let mut messages = messages
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap());
    let path = messages.find_map(|message| message["executable"].as_str().map(PathBuf::from));
    path.expect("Cargo says where Hako Bots is")
}

fn hako(folder: &Folder, bot: &str, claude_code: &Path) -> Hako {
    let mut hako = started(folder, bot, claude_code);
    hako.talks.open(bot).unwrap();
    // Nothing runs where the one before ended in the middle of something.
    while ![State::Idle, State::Failed(Trouble::stopped())].contains(&hako.state) {
        hako.hears();
    }
    hako
}

/// One that nobody opened a Bot in yet.
fn started(folder: &Folder, bot: &str, claude_code: &Path) -> Hako {
    static BUILT: LazyLock<PathBuf> = LazyLock::new(build);
    let hako_bots = BUILT.clone();
    // As the one in the data folder of Hako.
    let copy = folder.join("Hako Bots.app/Contents/MacOS/hako-bots");
    if !copy.exists() {
        fs::create_dir_all(copy.parent().unwrap()).unwrap();
        fs::write(folder.join("Hako Bots.app/Contents/Info.plist"), "").unwrap();
        fs::copy(&hako_bots, &copy).unwrap();
    }

    let claude_code = claude_code.to_path_buf();
    let bin = folder.join("trash");
    let means = Means {
        claude_code: Box::new(move |_| Ok(Got::at(&claude_code))),
        path: Box::new(|| Ok(std::env::var("PATH").unwrap())),
        hako_bots: Box::new(move |hear| {
            let hako_bots = HakoBots::start(&hako_bots, &copy, hear).unwrap();
            Ok(Asks::HakoBots(hako_bots))
        }),
        trash: Box::new(move |folder| fs::rename(folder, &bin).map_err(|error| error.to_string())),
        // What Claude Code keeps of someone who signed in, where there is no Keychain.
        sign_in: Box::new({
            let kept = folder.join("home/.claude/.credentials.json");
            move |_| {
                let scopes = ["user:inference", "user:profile"];
                let is = json!({"claudeAiOauth": {"accessToken": "none", "refreshToken": "none",
                    "expiresAt": 9_999_999_999_999_u64, "scopes": scopes, "subscriptionType": "max"}});
                fs::write(&kept, is.to_string()).unwrap();
                Ok((Box::new(()), Box::new(|| true)))
            }
        }),
        home: folder.join("home"),
        logs: folder.join("home/.claude/projects"),
        worktrees: folder.join("home/.hako/worktrees"),
    };
    let (tell, told) = channel();
    let tell = Mutex::new(tell);
    let tell: Tell = Box::new(move |_, what| {
        let _ = tell.lock().unwrap().send(what);
    });
    Hako {
        talks: Talks::with(folder.path(), means, tell, Box::new(|_| {})),
        told,
        bot: bot.into(),
        items: Vec::new(),
        state: State::Preparing,
        is_writing: false,
        is_compacting: false,
        asking: Vec::new(),
        known: Vec::new(),
        queue: Vec::new(),
        held: None,
        returned: Vec::new(),
        runs: Runs::default(),
    }
}

impl Hako {
    /// Goes to the conversation of another one.
    fn open(&mut self, id: &str) {
        self.talks.open(id).unwrap();
        self.bot = id.into();
        loop {
            if let Told::Opened {
                items,
                state,
                queue,
                writing,
                asking,
                known,
                ..
            } = self.told.recv_timeout(LIMIT).unwrap()
            {
                (self.items, self.state, self.queue) = (items, state, queue);
                (self.asking, self.known) = (asking, known);
                self.is_writing = !writing.is_empty();
                return;
            }
        }
    }

    fn until_idle(&mut self) {
        self.until(|hako| hako.state == State::Idle);
    }

    fn until_idle_or_asks(&mut self) -> Option<Question> {
        self.until(|hako| matches!(hako.state, State::Idle | State::Asks(_)));
        match &self.state {
            State::Asks(question) => Some(*question.clone()),
            _ => None,
        }
    }

    fn until(&mut self, is_it: impl Fn(&Hako) -> bool) {
        while !is_it(self) {
            self.hears();
            if let State::Failed(why) = &self.state {
                panic!("{why:?}");
            }
        }
    }

    /// Takes in the next thing it is told.
    fn hears(&mut self) {
        match self.told.recv_timeout(LIMIT).unwrap() {
            Told::Row(_) | Told::Gone => {}
            Told::Asking(asking) => self.asking = asking,
            Told::Known(known) => self.known = known,
            Told::Opened {
                items,
                compacting,
                state,
                queue,
                ..
            } => {
                (self.items, self.is_compacting) = (items, compacting.is_some());
                self.queue = queue;
                if state == State::Failed(Trouble::stopped()) {
                    self.state = state;
                }
            }
            Told::Now(state) => self.state = state,
            Told::Changed(changes) => changes.into_iter().for_each(|change| self.take(change)),
            Told::Queue(queue) => self.queue = queue,
            Told::Held(held) => self.held = held,
            Told::Runs(runs) => self.runs = runs,
            Told::Answered | Told::Commands | Told::GoTo | Told::Task(_) => {}
            Told::Schedules(_) | Told::Setup => {}
            Told::Returned(back) => self.returned.push(said::text(&back.parts)),
        }
    }

    fn take(&mut self, change: Change) {
        let items = &mut self.items;
        match change {
            Change::Add { item, before: None } => items.push(item),
            Change::Add {
                item,
                before: Some(before),
            } => {
                let at = items.iter().position(|is| is.id == before).unwrap();
                items.insert(at, item);
            }
            Change::Replace(item) => {
                let at = items.iter().position(|is| is.id == item.id).unwrap();
                items[at] = item;
            }
            Change::Remove(id) => items.retain(|item| item.id != id),
            Change::Writes(_) => self.is_writing = true,
            Change::Written => self.is_writing = false,
            Change::Compacts(since) => self.is_compacting = since.is_some(),
        }
    }

    fn say(&mut self, text: &str) {
        self.send(text);
        self.until_idle();
    }

    /// In the place of an answer to what it asks.
    fn reply(&mut self, text: &str) {
        assert!(self.talks.say(&self.bot, &[text.into()], true).unwrap());
        self.state = State::Working;
        self.until_idle();
    }

    fn send(&mut self, text: &str) {
        self.send_parts(&[text.into()]);
    }

    fn send_parts(&mut self, parts: &[Part]) {
        assert!(self.talks.say(&self.bot, parts, false).unwrap());
        // It is told so too, a moment later.
        self.state = State::Working;
    }

    /// Has it in the middle of an answer, with these in the queue of Claude Code.
    fn busy(&mut self, texts: &[&str]) {
        self.send("long");
        self.until(|hako| hako.is_writing);
        for text in texts {
            self.send(text);
        }
        self.until(|hako| hako.queue.len() == texts.len());
    }

    /// Gives what it showed last.
    fn quit(self) -> Vec<Item> {
        drop(self.talks);
        // It is over once nobody has anything to tell any more.
        while self.told.recv_timeout(LIMIT).is_ok() {}
        self.items
    }

    fn shown(&self) -> Vec<String> {
        let words = |item: &Item| match &item.what {
            Shown::Said { parts } => match &parts[..] {
                [Part::Text(text) | Part::Command(text), ..] => text.clone(),
                _ => "an image".into(),
            },
            Shown::Told { text } => format!(">> {text}"),
            Shown::Answer { cut: true, .. } => "…".into(),
            Shown::Answer { text, .. } => text.clone(),
            Shown::Step { end: Some(end), .. } => format!("{:?}", end.outcome),
            Shown::Asked { reply, .. } => format!("{reply:?}"),
            Shown::Step { .. } => "step".into(),
            Shown::Unknown => "?".into(),
            Shown::Trouble(trouble) => trouble.says.to_string(),
            Shown::Compacted { took } => {
                assert!(took.is_some());
                "shorter".into()
            }
            Shown::Cleared => "---".into(),
            Shown::Printed { .. } => "printed".into(),
            Shown::Worker { worker, did, .. } => format!("w{worker} {did:?}"),
            Shown::Bot {
                name,
                before,
                added,
                removed,
                ..
            } => format!("{name} {before:?} +{added} -{removed}"),
            Shown::Server(of) => format!("{:?}", of.became),
            Shown::Message { name, did, .. } => format!("{name} {did:?}"),
            Shown::Schedule {
                name, did, when, ..
            } => format!("{name} {did:?} {when}"),
            Shown::Scheduled { name, due, .. } => format!("{name} {due}"),
            other => panic!("{other:?}"),
        };
        self.items.iter().map(words).collect()
    }
}

/// Those of the user of Claude Code.
fn settings(folder: &Folder, settings: &Value) {
    let file = folder.join("home/.claude/settings.json");
    fs::create_dir(file.parent().unwrap()).unwrap();
    fs::write(file, settings.to_string()).unwrap();
}

/// The Bot, and a Claude Code of its own to run.
fn ready() -> (Folder, Questions, Bots, String, PathBuf) {
    let folder = Folder::new();
    let (address, questions) = serve();
    let claude_code = folder.join("claude");
    let program = std::env::var("HAKO_CLAUDE_CODE").expect("HAKO_CLAUDE_CODE is its path");
    // An agent that runs the tests can have it set.
    fs::write(
        &claude_code,
        format!(
            "#!/bin/sh
            export HOME='{}/home' ANTHROPIC_BASE_URL='{address}' CLAUDE_CODE_OAUTH_TOKEN=none
            export CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1
            unset CLAUDE_CODE_DISABLE_AUTO_MEMORY CLAUDE_CODE_REMOTE CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST
            echo $$ >'{}/pid'
            exec '{program}' \"$@\"",
            folder.path().display(),
            folder.path().display()
        ),
    )
    .unwrap();
    fs::set_permissions(&claude_code, Permissions::from_mode(0o755)).unwrap();
    fs::create_dir(folder.join("home")).unwrap();
    let bots = Bots::new(folder.path());
    let bot = bots.make("Hako", 0, "").unwrap().id;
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
    let items = first.quit();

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

    // Also with what was set as it went on.
    let items = next.quit();
    let next = hako(&folder, &bot, &claude_code);
    assert_eq!(next.items, items);
}

/// An MCP server whose one tool asks the user where to go, and then gives back what it got.
/// It is of MCP 2026-07-28, in which each question is an answer of its own.
fn mcp_server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/mcp", listener.local_addr().unwrap());
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            thread::spawn(move || answer_mcp(stream));
        }
    });
    address
}

fn answer_mcp(mut stream: TcpStream) -> Option<()> {
    let (_, body) = request(&stream)?;
    let asked: Value = serde_json::from_slice(&body).unwrap_or_default();
    let params = &asked["params"];
    let result = match asked["method"].as_str().unwrap_or_default() {
        "server/discover" => json!({
            "supportedVersions": ["2026-07-28"], "capabilities": { "tools": {} },
            "serverInfo": { "name": "deploy", "version": "1" }, "ttlMs": 0, "cacheScope": "private",
        }),
        "tools/list" => json!({
            "tools": [{ "name": "start", "description": "d", "inputSchema": { "type": "object" } }],
            "ttlMs": 0, "cacheScope": "private",
        }),
        "tools/call" if params["inputResponses"].is_null() => json!({
            "resultType": "input_required", "requestState": "s",
            "inputRequests": { "where": { "method": "elicitation/create", "params": {
                "mode": "form", "message": "どの環境？",
                "requestedSchema": { "type": "object", "required": ["env"], "properties": "PROPERTIES" },
            } } },
        }),
        "tools/call" => {
            let got = format!("got {}", params["inputResponses"]["where"]);
            json!({ "content": [{ "type": "text", "text": got }] })
        }
        _ => {
            let none =
                "HTTP/1.1 405 Method Not Allowed\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
            return stream.write_all(none.as_bytes()).ok();
        }
    };
    let mut result = result;
    if result["resultType"].is_null() {
        result["resultType"] = "complete".into();
    }
    let body = json!({ "jsonrpc": "2.0", "id": asked["id"], "result": result }).to_string();
    // serde_json has them in the order of the alphabet, and this server does not.
    let properties = r#"{"env":{"type":"string","enum":["staging","production"]},"count":{"type":"integer","minimum":1}}"#;
    let body = body.replace(r#""PROPERTIES""#, properties);
    let head = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all((head + &body).as_bytes()).ok()
}

#[test]
#[ignore = "needs Claude Code"]
fn hands_what_an_mcp_server_asks_to_the_user_and_the_answer_back() {
    let (folder, questions, _, bot, claude_code) = ready();
    settings(
        &folder,
        &json!({ "permissions": { "allow": ["mcp__deploy__start"] } }),
    );
    let servers = json!({ "mcpServers": { "deploy": { "type": "http", "url": mcp_server() } } });
    fs::write(folder.join("home/.claude.json"), servers.to_string()).unwrap();
    let mut hako = hako(&folder, &bot, &claude_code);
    // Each call has an ID of its own by how long its input is.
    let asks = |hako: &mut Hako, input: &str| {
        hako.send(&format!("use mcp__deploy__start {input}"));
        let question = hako.until_idle_or_asks().unwrap();
        assert_eq!(question.sentence, "どの環境？");
        let What::Form { server, fields } = question.shown else {
            panic!();
        };
        let keys: Vec<_> = fields.iter().map(|field| &*field.key).collect();
        assert_eq!((&*server, &keys[..]), ("deploy", &["env", "count"][..]));
        question.id
    };
    let got = |answer: &str| {
        let answer = json!(answer).to_string();
        let questions = questions.lock().unwrap();
        questions.last().unwrap().contains(answer.trim_matches('"'))
    };

    let id = asks(&mut hako, "{}");
    let filled = json!({ "type": "filled", "value": { "env": "staging", "count": 2 } });
    let filled = serde_json::from_value(filled).unwrap();
    hako.talks.answer(&hako.bot, &id, &filled);
    hako.until_idle();
    assert!(got(
        r#"got {"action":"accept","content":{"count":2,"env":"staging"}}"#
    ));

    let id = asks(&mut hako, "{ }");
    hako.talks.answer(&hako.bot, &id, &Answer::No);
    hako.until_idle();
    assert!(got(r#"got {"action":"decline"}"#));

    asks(&mut hako, "{  }");
    hako.reply("やめて");
    assert!(got(r#"got {"action":"cancel"}"#) && got("やめて"));

    let shown = hako.shown();
    let steps = [
        r#"Answered([Given { label: "env", value: "staging" }, Given { label: "count", value: "2" }])"#,
        "Declined",
        "Skipped",
    ];
    for (at, step) in steps.iter().enumerate() {
        let of_step = shown.iter().position(|text| text == step).unwrap();
        assert_eq!(shown[of_step - 1], "Done", "{at}: {shown:?}");
    }
    // Claude Code does not keep them, and Hako does.
    let items = hako.quit();
    let again = self::hako(&folder, &bot, &claude_code);
    assert_eq!(again.shown(), shown);
    assert_eq!(again.items.len(), items.len());
}

/// Claude Code hands on what it does not know either, and asks the model once more.
#[test]
#[ignore = "needs Claude Code"]
fn says_that_an_answer_is_in_a_form_it_does_not_know_also_of_a_worker() {
    let (folder, questions, _, bot, claude_code) = ready();
    let mut first = hako(&folder, &bot, &claude_code);
    first.say("chart");
    assert_eq!(first.shown(), ["chart", "?"]);
    let task =
        json!({"title": "題名", "folder": folder.path(), "in_place": true, "prompt": "chart"});
    first.say(&format!("use mcp__hako__start_worker {task}"));
    first.until(|hako| hako.shown().iter().any(|shown| shown == "w1 Done"));
    first.until_idle();
    let told = questions.lock().unwrap().last().unwrap().clone();
    assert!(told.contains("in a form that Hako cannot read"), "{told}");
    assert!(!told.contains("ede_diagnostic"), "{told}");
    let shown = first.shown();
    first.quit();

    let next = hako(&folder, &bot, &claude_code);
    assert_eq!(next.shown(), shown);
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
        hako.send(&format!("use Bash {input}"));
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
    hako.reply("あとで");
    assert!(!file.exists());
    // At once, with what became of the command.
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
    hako.send(&choose("one?"));
    let question = hako.until_idle_or_asks().unwrap();
    assert_eq!(question.about, About::Ask("one?".into()));
    let chosen = vec![vec!["2".into()], vec!["1".into(), "ほか".into()]];
    hako.talks
        .answer(&hako.bot, &question.id, &Answer::Chosen(chosen));
    hako.until_idle();
    hako.send(&choose("another?"));
    hako.until_idle_or_asks().unwrap();
    hako.reply("先に");
    hako.send(&choose("one to stop?"));
    hako.until_idle_or_asks().unwrap();
    hako.talks.stop(&bot).unwrap();
    hako.until_idle();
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
            "fine",
            "Some(Skipped)"
        ]
    );
}

#[test]
#[ignore = "needs Claude Code"]
fn what_was_never_answered_was_not_done_when_it_is_stopped_or_hako_quits() {
    let (folder, _, _, bot, claude_code) = ready();
    settings(&folder, &json!({"permissions": {"ask": ["Bash(touch *)"]}}));
    let mut first = hako(&folder, &bot, &claude_code);
    let file = folder.join("file");
    let asks = |hako: &mut Hako, more: &str| {
        let input = json!({"command": format!("touch {}{more}", file.display())});
        hako.send(&format!("use Bash {input}"));
        hako.until_idle_or_asks().unwrap();
    };
    asks(&mut first, "");
    first.send("next");
    first.until(|hako| hako.queue.len() == 1);
    first.talks.stop(&bot).unwrap();
    first.until_idle();
    first.until(|hako| hako.returned == ["next"]);
    assert_eq!(first.shown()[1..], ["Refused"]);

    asks(&mut first, " ");
    // It writes what was said to its file a moment later.
    thread::sleep(Duration::from_millis(500));
    first.quit();
    let shown = |hako: &Hako| {
        let shown = hako.shown().into_iter();
        shown.filter(|text| !text.starts_with("use ")).collect()
    };
    let mut next = hako(&folder, &bot, &claude_code);
    let mut expected = vec!["Refused", "Refused"];
    let is: Vec<_> = shown(&next);
    assert_eq!(is, expected);
    next.say("x");
    next.quit();
    let next = hako(&folder, &bot, &claude_code);
    expected.extend(["x", "fine"]);
    let is: Vec<_> = shown(&next);
    assert_eq!(is, expected);
    assert!(!file.exists());
}

#[test]
#[ignore = "needs Claude Code"]
fn the_queue_is_read_in_the_place_of_an_answer() {
    let (folder, questions, _, bot, claude_code) = ready();
    settings(&folder, &json!({"permissions": {"ask": ["Bash(touch *)"]}}));
    let mut hako = hako(&folder, &bot, &claude_code);
    let file = folder.join("file");
    let input = json!({"command": format!("touch {}", file.display())});
    hako.send(&format!("use Bash {input}"));
    hako.until_idle_or_asks().unwrap();
    hako.send("next");
    hako.until(|hako| hako.queue.len() == 1);
    hako.talks.read_now(&bot).unwrap();
    hako.state = State::Working;
    hako.until_idle();
    assert_eq!(hako.shown()[1..], ["Refused", "next", "fine"]);
    assert!(!file.exists());
    let last = questions.lock().unwrap().last().unwrap().clone();
    assert!(last.contains("Follow it.") && last.contains("next"));
}

#[test]
#[ignore = "needs Claude Code"]
#[cfg(not(target_os = "macos"))]
fn goes_on_by_itself_once_the_user_signed_in() {
    let (folder, questions, _, bot, claude_code) = ready();
    let script = fs::read_to_string(&claude_code).unwrap();
    let signed_out = script.replace("CLAUDE_CODE_OAUTH_TOKEN=none", "");
    fs::write(&claude_code, signed_out).unwrap();
    let mut hako = hako(&folder, &bot, &claude_code);
    hako.say("text-1");
    assert_eq!(
        hako.shown(),
        ["text-1", "Claude へのサインインが必要です。"]
    );
    assert!(questions.lock().unwrap().is_empty());

    let runs = || fs::read_to_string(folder.join("pid")).unwrap();
    let before = runs();
    hako.talks.go_on(&bot).unwrap();
    hako.until(|hako| hako.state == State::Working);
    hako.until_idle();
    assert_eq!(hako.shown(), ["text-1", "fine"]);
    assert_ne!(runs(), before);
    let items = hako.quit();
    assert_eq!(self::hako(&folder, &bot, &claude_code).items, items);
}

#[test]
#[ignore = "needs Claude Code"]
fn says_so_while_claude_does_not_answer() {
    let (folder, questions, _, bot, claude_code) = ready();
    let mut hako = hako(&folder, &bot, &claude_code);
    hako.send("down");
    hako.until(|hako| matches!(hako.state, State::HeldUp(_)));
    hako.until(|hako| hako.state == State::Working);
    hako.until_idle();
    assert_eq!(questions.lock().unwrap().len(), 5);
}

/// The user hears nothing of a Claude Code that is gone while only a worker is at work, and
/// the next one hears of the worker.
#[test]
#[ignore = "needs Claude Code"]
fn hears_of_a_worker_also_when_its_claude_code_was_killed_before_that() {
    // It is done as well when a command that it left running still does.
    for wait in [
        json!({"command": "sleep 2"}),
        json!({"command": "sleep 60", "run_in_background": true}),
    ] {
        let (folder, questions, _, bot, claude_code) = ready();
        let mut hako = hako(&folder, &bot, &claude_code);
        hako.until(|hako| hako.runs.now.is_some());
        let pid = fs::read_to_string(folder.join("pid")).unwrap();
        let task = json!({"title": "題名", "folder": folder.path(), "in_place": true,
            "prompt": format!("use Bash {wait}")});
        hako.say(&format!("use mcp__hako__start_worker {task}"));
        let killed = Command::new("kill").args(["-9", pid.trim()]).status();
        assert!(killed.unwrap().success());
        // `until` takes no failure.
        hako.until(|hako| hako.state == State::Preparing);
        hako.until_idle();
        let since = Instant::now();
        let is_of_worker = |question: &String| question.contains(r#"<worker id=\"w1\""#);
        while !questions.lock().unwrap().iter().any(is_of_worker) {
            assert!(since.elapsed() < LIMIT, "{wait}");
            thread::sleep(Duration::from_millis(20));
        }
        hako.until_idle();
    }
}

/// Its file is there a moment before what was said is in it, and Claude Code finds no
/// conversation in such a one.
#[test]
#[ignore = "needs Claude Code"]
fn is_talked_to_again_after_its_claude_code_was_killed_at_the_first_words() {
    let (folder, _, bots, bot, claude_code) = ready();
    let mut first = hako(&folder, &bot, &claude_code);
    first.say("text-1");
    first.quit();
    let session = bots.all().unwrap().unwrap().remove(0).sessions.remove(0);
    let logs = folder.join("home/.claude/projects");
    let file = keep::find(&logs, &session).unwrap().unwrap();
    let lines = fs::read_to_string(&file).unwrap();
    fs::write(&file, lines.lines().next().unwrap().to_owned() + "\n").unwrap();

    let mut next = hako(&folder, &bot, &claude_code);
    next.say("text-2");
    assert_eq!(next.shown(), ["text-2", "fine"]);
}

/// The user has Claude Code not look into it, as nobody does so here.
#[test]
#[ignore = "needs Claude Code"]
fn makes_and_changes_bots_and_shows_it_the_same_after_hako_quit() {
    let (folder, questions, bots, bot, claude_code) = ready();
    let allow = ["mcp__hako__create_bot", "mcp__hako__update_bot"];
    settings(&folder, &json!({ "permissions": { "allow": allow } }));
    let last = || questions.lock().unwrap().last().unwrap().clone();
    let uses = |tool: &str, input: &Value| format!("use mcp__hako__{tool} {input}");

    let mut hako = hako(&folder, &bot, &claude_code);
    let new = json!({"name": "レビュー", "instructions": "短く。\nやさしく。"});
    hako.say(&uses("create_bot", &new));
    // It would reach any Claude Code there is with that.
    assert!(!last().contains(r#""name":"ListAgents""#));
    let made = bots.all().unwrap().unwrap().pop().unwrap().id;
    assert!(last().contains(&format!("Made. Its ID is {made}.")));
    // It is for Hako alone.
    assert!(!last().contains(hako_runner::META));

    // All of it, also when it is long.
    let long = |_: &mut Bot, task: &mut String| *task = "長".repeat(60_000);
    let other = bots.make("a", 0, "").unwrap().id;
    bots.set_up(&other, long).unwrap();
    hako.say(&uses("list_bots", &json!({})));
    assert!(last().contains(r#"\"you\":true"#) && last().contains(&"長".repeat(60_000)));
    let changed = json!({"bot": made, "name": "調べもの", "instructions": "短く。\n厳しく。"});
    hako.say(&uses("update_bot", &changed));
    assert_eq!(bots.task(&made).unwrap(), "短く。\n厳しく。");
    let shown = hako.shown();
    let of_bots: Vec<_> = shown.iter().filter(|shown| shown.contains('+')).collect();
    let before = Some("レビュー");
    let expected = [
        format!("レビュー {:?} +2 -0", None::<&str>),
        format!("調べもの {before:?} +1 -1"),
    ];
    assert_eq!(of_bots, [&expected[0], &expected[1]]);

    let outputs = |hako: &Hako| -> Vec<_> {
        let items = hako.items.iter();
        items
            .map(|item| hako.talks.output(&bot, &item.id))
            .collect()
    };
    let came_out = outputs(&hako);
    assert_eq!(came_out.iter().flatten().count(), 2);
    let items = hako.quit();
    let hako = self::hako(&folder, &bot, &claude_code);
    assert_eq!((&hako.items, outputs(&hako)), (&items, came_out));
    drop(hako.quit());

    let mut hako = self::hako(&folder, &made, &claude_code);
    hako.say("いち");
    assert!(last().contains("厳しく。") && last().contains("調べもの"));
}

/// The user has Claude Code not look into it, as nobody does so here.
#[test]
#[ignore = "needs Claude Code"]
fn asks_another_bot_and_is_told_what_it_replied_or_that_it_did_not() {
    let (folder, questions, bots, bot, claude_code) = ready();
    let allow = json!({ "permissions": { "allow": ["mcp__hako__message_bot"] } });
    settings(&folder, &allow);
    let other = bots.make("レビュー", 1, "").unwrap().id;
    let sends = |input: &Value| format!("use mcp__hako__message_bot {input}");
    let was_asked = |text: &str| {
        let questions = questions.lock().unwrap();
        questions.iter().any(|question| question.contains(text))
    };

    let mut hako = hako(&folder, &bot, &claude_code);
    let reply = sends(&json!({"bot": bot, "message": "見た", "reply_to": "REQUEST"}));
    hako.send(&sends(
        &json!({"bot": other, "message": format!("見て\n{reply}")}),
    ));
    let count = |hako: &Hako, words: &str| hako.shown().iter().filter(|is| *is == words).count();
    hako.until(|hako| count(hako, "レビュー GotReply") == 1 && count(hako, "fine") == 2);
    hako.until_idle();
    assert!(was_asked("name=\\\"Hako\\\" kind=\\\"request"));
    assert!(was_asked("name=\\\"レビュー\\\" kind=\\\"reply"));

    // It says something, and that is all.
    hako.send(&sends(&json!({"bot": other, "message": "忘れて"})));
    hako.until(|hako| count(hako, "レビュー Ended") == 1 && count(hako, "fine") == 4);
    hako.until_idle();
    let shown: Vec<_> = hako
        .shown()
        .into_iter()
        .filter(|is| is.starts_with("レビュー"))
        .collect();
    let expected = ["Sent", "GotReply", "Sent", "Ended"];
    assert_eq!(shown, expected.map(|did| format!("レビュー {did}")));
    let rows = hako.talks.rows().unwrap();
    assert!(rows.iter().any(|row| row.id == other && !row.unread));

    // The first times are Hako's own.
    let shown = hako.shown();
    drop(hako.quit());
    let mut next = self::hako(&folder, &bot, &claude_code);
    assert_eq!(next.shown(), shown);
    next.open(&other);
    assert_eq!(
        next.shown(),
        [
            "Hako Received",
            "Hako Replied",
            "fine",
            "Hako Received",
            "fine"
        ]
    );
}

/// The user has Claude Code not look into it, as nobody does so here.
#[test]
#[ignore = "needs Claude Code"]
fn does_what_it_made_a_schedule_for_also_after_hako_quit() {
    let (folder, questions, bots, bot, claude_code) = ready();
    let allow = ["create_schedule", "delete_schedule"].map(|tool| format!("mcp__hako__{tool}"));
    settings(&folder, &json!({ "permissions": { "allow": allow } }));
    let last = || questions.lock().unwrap().last().unwrap().clone();
    let was_asked = |text: &str| {
        let questions = questions.lock().unwrap();
        questions.iter().any(|question| question.contains(text))
    };
    let later = |minutes: i64| {
        let mut clock = Clock::now();
        clock.now += minutes * 60_000;
        clock
    };

    let mut hako = hako(&folder, &bot, &claude_code);
    let new =
        json!({"name": "朝", "prompt": "まとめて", "when": {"repeat": "interval", "minutes": 10}});
    hako.say(&format!("use mcp__hako__create_schedule {new}"));
    // Its own way for that would be a second one, which ends with it.
    assert!(!was_asked(r#""name":"CronCreate""#));
    let id = one(&bots, &bot).schedules[0].id.clone();
    let began = |hako: &Hako| {
        hako.shown()
            .iter()
            .filter(|is| is.starts_with("朝 2"))
            .count()
    };
    hako.talks.look_at(&later(10));
    hako.until(|hako| began(hako) == 1);
    hako.until_idle();
    assert!(was_asked("まとめて\\n</schedule>"));
    assert_eq!(one(&bots, &bot).schedules[0].due, None);
    // Claude Code tells the model so, but not of what the user says.
    let starts_itself = || last().matches("started automatically").count();
    assert_eq!(starts_itself(), 1);
    hako.say("いち");
    assert_eq!(starts_itself(), 1);
    assert!(last().contains(r#""name":"ScheduleWakeup""#));
    let shown = hako.shown();
    drop(hako.quit());

    // Nothing runs, and nobody opened its conversation.
    let mut hako = started(&folder, &bot, &claude_code);
    hako.talks.look_at(&later(20));
    hako.open(&bot);
    hako.until(|hako| began(hako) == 2 && hako.shown().ends_with(&["fine".into()]));
    hako.until_idle();
    assert_eq!(hako.shown()[..shown.len()], shown);
    let said = format!("use mcp__hako__delete_schedule {}", json!({"schedule": id}));
    hako.say(&said);
    assert!(one(&bots, &bot).schedules.is_empty());
    let shown = hako.shown();
    drop(hako.quit());
    assert_eq!(self::hako(&folder, &bot, &claude_code).shown(), shown);
}

/// It had itself go on, in the way that a `/loop` does without an interval.
#[test]
#[ignore = "needs Claude Code"]
fn goes_on_with_its_loop_also_after_hako_quit() {
    let (folder, questions, bots, bot, claude_code) = ready();
    settings(
        &folder,
        &json!({"permissions": {"allow": ["ScheduleWakeup"]}}),
    );
    let mut later = Clock::now();
    later.now += 30 * 60_000;

    let mut hako = hako(&folder, &bot, &claude_code);
    let timer = json!({"delaySeconds": 600, "reason": "a", "prompt": "/loop まだ見て"});
    hako.say(&format!("use ScheduleWakeup {timer}"));
    assert!(one(&bots, &bot).wakeup.is_some());
    // The timer runs there.
    hako.talks.look_at(&later);
    hako.say("いち");
    let went_on = || {
        let questions = questions.lock().unwrap();
        let has = |text: &str| questions.last().unwrap().contains(text);
        has("<command-args>まだ見て") && has("self-pace")
    };
    assert!(!went_on());
    let shown = hako.shown();
    drop(hako.quit());

    let mut hako = started(&folder, &bot, &claude_code);
    hako.talks.look_at(&later);
    hako.open(&bot);
    hako.until(|hako| hako.shown().len() > shown.len());
    hako.until_idle();
    assert!(went_on());
    assert_eq!(one(&bots, &bot).wakeup, None);
    // Only what comes of it is there to see, also the next time.
    let shown = [shown, vec!["fine".into()]].concat();
    assert_eq!(hako.shown(), shown);
    drop(hako.quit());
    assert_eq!(self::hako(&folder, &bot, &claude_code).shown(), shown);
}

/// Without it, the one that asked hears so too.
#[test]
#[ignore = "needs Claude Code"]
fn a_bot_whose_reply_claude_code_did_not_let_through_did_not_reply() {
    let (folder, questions, bots, bot, claude_code) = ready();
    let other = bots.make("レビュー", 1, "").unwrap().id;
    let sends = |input: &Value| format!("use mcp__hako__message_bot {input}");
    // Only the one to the other Bot is let through.
    let hook = json!({"hookEventName": "PreToolUse", "permissionDecision": "allow"});
    let out = json!({ "hookSpecificOutput": hook });
    let command = format!("grep -q 'reply_to\":' || echo '{out}'");
    settings(
        &folder,
        &json!({"hooks": {"PreToolUse": [{"hooks": [{"type": "command", "command": command}]}]}}),
    );
    let mut hako = hako(&folder, &bot, &claude_code);
    let reply = sends(&json!({"bot": bot, "message": "見た", "reply_to": "REQUEST"}));
    let asks = json!({"bot": other, "message": format!("見て\n{reply}")});
    hako.send(&sends(&asks));
    hako.until(|hako| hako.shown().contains(&"レビュー Ended".to_string()));
    let questions = questions.lock().unwrap();
    assert!(questions.iter().any(|all| all.contains("was not run")));
}

/// Here the check of auto mode has nobody to ask, and what it did not let through is not
/// done.
#[test]
#[ignore = "needs Claude Code"]
fn makes_no_bot_that_claude_code_did_not_look_into() {
    let (folder, _, bots, bot, claude_code) = ready();
    let mut hako = hako(&folder, &bot, &claude_code);
    hako.say(r#"use mcp__hako__create_bot {"name":"a"}"#);
    assert_eq!(bots.all().unwrap().unwrap().len(), 1);
    assert_eq!(hako.shown().last().unwrap(), "fine");
    assert!(!hako.shown().iter().any(|shown| shown.contains('+')));
}

/// With what it reads only when it starts, also right after a `/clear`, which leaves
/// nothing said to go on with.
#[test]
#[ignore = "needs Claude Code"]
fn has_its_new_name_and_instructions_for_what_is_said_next() {
    let (folder, questions, bots, bot, claude_code) = ready();
    let rule = |_: &mut Bot, task: &mut String| *task = "first rule".into();
    bots.set_up(&bot, rule).unwrap();
    let last = || questions.lock().unwrap().last().unwrap().clone();
    let set_up = |hako: &Hako, name: &str, task: &str| {
        let changes = Changes {
            name: Some(name.into()),
            mark: None,
            task: Some(task.into()),
        };
        hako.talks.set_up(&bot, changes).unwrap();
    };
    let mut hako = hako(&folder, &bot, &claude_code);
    hako.say("いち");
    assert!(last().contains("first rule"));

    set_up(&hako, "新", "second rule");
    hako.say("に回目");
    let question = last();
    for part in ["second rule", "いち", r#"You are \"新\""#] {
        assert!(question.contains(part), "no {part}");
    }
    assert_eq!(hako.shown(), ["いち", "fine", "に回目", "fine"]);

    hako.say("/clear");
    set_up(&hako, "次", "third rule");
    hako.say("よん");
    let question = last();
    assert!(question.contains("third rule") && question.contains("よん"));
    assert!(!question.contains("に回目") && !question.contains("second rule"));
}

/// Which wakes it up once the worker is done.
#[test]
#[ignore = "needs Claude Code"]
fn has_a_worker_work_and_is_told_what_it_said() {
    let (folder, questions, bots, bot, claude_code) = ready();
    fs::create_dir(folder.join("a")).unwrap();
    let task = json!({"title": "題名", "folder": folder.join("a"), "prompt": "work"});
    let mut first = hako(&folder, &bot, &claude_code);
    first.say(&format!("use mcp__hako__start_worker {task}"));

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

    // It says something to that too.
    let is_after = |last: &'static str| {
        move |hako: &Hako| {
            let shown = hako.shown();
            hako.state == State::Idle && shown.ends_with(&[last.into(), "fine".into()])
        }
    };
    first.until(is_after("w1 Done"));
    let more = json!({"worker": "w1", "message": "more"});
    first.send(&format!("use mcp__hako__message_worker {more}"));
    first.until(|hako| hako.shown().iter().any(|it| it == "w1 Messaged"));
    first.until(is_after("w1 Done"));
    assert_eq!(
        first.shown()[1..],
        [
            "w1 Started",
            "fine",
            "w1 Done",
            "fine",
            &format!("use mcp__hako__message_worker {more}"),
            "w1 Messaged",
            "fine",
            "w1 Done",
            "fine",
        ]
    );
    // All of it is there to be read.
    let output = |hako: &Hako, did: &str| {
        let at = hako.shown().iter().rposition(|it| it == did).unwrap();
        hako.talks.output(&bot, &hako.items[at].id)
    };
    let text = |text: &str| Some(Output::Text(text.into()));
    assert_eq!(output(&first, "w1 Started"), text("work"));
    assert_eq!(output(&first, "w1 Messaged"), text("more"));
    assert_eq!(output(&first, "w1 Done"), text("fine"));
    first.say(r#"use mcp__hako__stop_worker {"worker":"w9"}"#);
    first.send(r#"use mcp__hako__stop_worker {"worker":"w1 "}"#);
    first.until(|hako| hako.shown().iter().any(|it| it == "w1 Finished"));
    let is_done = |it: &&String| it.ends_with("Finished");
    assert_eq!(first.shown().iter().filter(is_done).count(), 1);
    let [known] = &first.known[..] else {
        panic!("{:?}", first.known);
    };
    assert_eq!((known.number, known.title.as_str()), (1, "題名"));
    assert!(known.worked > 0);
    first.until(|hako| hako.shown().last().unwrap() == "fine" && hako.state == State::Idle);
    let shown = first.shown();
    first.quit();
    // And reads the same again.
    assert_eq!(hako(&folder, &bot, &claude_code).shown(), shown);
}

#[test]
#[ignore = "needs Claude Code"]
fn a_worker_waits_for_what_the_user_answers_and_the_bot_is_told_of_a_no() {
    let (folder, questions, _, bot, claude_code) = ready();
    settings(&folder, &json!({"permissions": {"ask": ["Bash(touch *)"]}}));
    fs::create_dir(folder.join("a")).unwrap();
    let mut hako = hako(&folder, &bot, &claude_code);
    for (name, answer) in [("yes", Answer::Yes), ("refused", Answer::No)] {
        let file = folder.join(name);
        let input = json!({"command": format!("touch {}", file.display())});
        let prompt = format!("use Bash {input}");
        let task = json!({"title": name, "folder": folder.join("a"), "prompt": prompt});
        hako.send(&format!("use mcp__hako__start_worker {task}"));
        hako.until(|hako| !hako.asking.is_empty());
        let asks = hako.asking[0].clone();
        assert_eq!(
            (asks.title.as_str(), &asks.question.about),
            (name, &About::Run)
        );
        assert!(!file.exists());
        hako.talks.answer(&asks.worker, &asks.question.id, &answer);
        hako.until(|hako| hako.asking.is_empty());

        // The Bot hears of it.
        let state = match answer {
            Answer::Yes => "done",
            _ => "not allowed by the user",
        };
        let since = Instant::now();
        let is_told = |question: &String| {
            question.contains(&format!("title=\\\"{name}\\\"")) && question.contains(state)
        };
        while !questions.lock().unwrap().iter().any(is_told) {
            assert!(since.elapsed() < LIMIT, "{state}");
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(file.exists(), answer == Answer::Yes);
        hako.until_idle();
    }
}

#[test]
#[ignore = "needs Claude Code"]
fn the_user_reads_what_a_worker_does_and_talks_to_it() {
    let (folder, _, bots, bot, claude_code) = ready();
    fs::create_dir(folder.join("a")).unwrap();
    let start = |hako: &mut Hako, title: &str, prompt: &str| {
        let task = json!({"title": title, "folder": folder.join("a"), "prompt": prompt});
        hako.send(&format!("use mcp__hako__start_worker {task}"));
        let is_there = || !bots.all().unwrap().unwrap()[0].workers.is_empty();
        let since = Instant::now();
        while !is_there() {
            assert!(since.elapsed() < LIMIT);
            thread::sleep(Duration::from_millis(5));
        }
    };
    let worker = format!("{bot}/w1");
    let mut first = hako(&folder, &bot, &claude_code);
    start(&mut first, "題名", "long");
    // At whatever moment it is opened, all is there once, and what it writes comes on.
    for _ in 0..20 {
        first.open(&worker);
        thread::sleep(Duration::from_millis(50));
        first.open(&bot);
    }
    first.open(&worker);
    first.until(|hako| hako.is_writing);
    assert_eq!(first.shown(), [">> long"]);
    first.send("まだ");
    first.until(|hako| hako.queue.len() == 1);
    first.talks.stop(&worker).unwrap();
    first.until(|hako| hako.returned == ["まだ"] && hako.state == State::Idle);
    assert_eq!(first.shown(), [">> long", "…"]);
    first.say("続けて");
    let shown = [">> long", "…", "続けて", "fine"];
    assert_eq!(first.shown(), shown);
    first.open(&bot);
    first.open(&worker);
    assert_eq!(
        (first.shown(), &first.state),
        (shown.map(String::from).to_vec(), &State::Idle)
    );
    first.quit();

    // The Bot is started for it, and the worker once there is something to do.
    let mut next = hako(&folder, &bot, &claude_code);
    next.open(&worker);
    assert_eq!(next.shown(), shown);
    next.say("また");
    let shown = [&shown[..], &["また", "fine"]].concat();
    assert_eq!(next.shown(), shown);
    next.open(&bot);
    next.open(&worker);
    assert_eq!(next.shown(), shown);

    // Its folder is gone.
    next.quit();
    fs::remove_dir_all(folder.join("a")).unwrap();
    let mut last = hako(&folder, &bot, &claude_code);
    last.open(&worker);
    last.send("最後");
    while last.state != State::Failed(Trouble::no_folder()) || last.returned.is_empty() {
        last.hears();
    }
    assert_eq!(last.returned, ["最後"]);
    assert_eq!(last.shown(), shown);
}

/// The Bot writes the path from its folder too. What it is to do is another thing, which it
/// goes by from what is said next.
#[test]
#[ignore = "needs Claude Code"]
fn says_that_its_notes_were_updated_and_goes_by_what_it_wrote_for_itself() {
    let (folder, questions, bots, bot, claude_code) = ready();
    let mut hako = hako(&folder, &bot, &claude_code);
    let in_folder = bots.folder(&bot).canonicalize().unwrap();
    let absolute = in_folder.join("knowledge/x/b.md").display().to_string();
    let content = "---\ndescription: b\n---\n\nあ\n";
    let write = |path: &str, content: &str| {
        format!(
            "use Write {}",
            json!({"file_path": path, "content": content})
        )
    };
    let edit = |path: &str| {
        let input = json!({"file_path": path, "old_string": "あ", "new_string": "い"});
        format!("use Edit {input}")
    };
    let mut done = |use_it: &str| {
        hako.say(use_it);
        let mut steps = hako.items.iter().filter_map(|item| match &item.what {
            Shown::Step {
                tool,
                end: Some(end),
            } => Some((tool.clone(), end)),
            _ => None,
        });
        let (tool, end) = steps.next_back().unwrap();
        assert_eq!((end.outcome, end.output), (Outcome::Done, true));
        tool
    };
    for path in ["knowledge/a.md", &absolute] {
        let note = Tool::Note { path: path.into() };
        assert_eq!(done(&write(path, content)), note);
        assert_eq!(done(&edit(path)), note);
    }
    for file in ["a.md", "x/b.md"] {
        let kept = fs::read_to_string(in_folder.join("knowledge").join(file));
        assert!(kept.unwrap().ends_with("\nい\n"));
    }

    let path = in_folder.join("CLAUDE.md").display().to_string();
    let tool = done(&write(&path, "own rule"));
    assert_eq!(tool, Tool::Write { path });
    // What it wrote is part of the conversation, and once more in what it reads as it starts.
    let rules = || {
        let questions = questions.lock().unwrap();
        questions.last().unwrap().matches("own rule").count()
    };
    let before = rules();
    hako.say("次");
    assert_eq!(rules(), before + 1);
}

/// Nor is it told how to remember something, which would be another place than its notes.
#[test]
#[ignore = "needs Claude Code"]
fn has_nothing_that_claude_code_remembers_however_the_user_has_it_set() {
    for (of_user, variable) in [
        (json!({}), "unset"),
        (json!({"autoMemoryEnabled": true}), "unset"),
        (
            json!({"env": {"CLAUDE_CODE_DISABLE_AUTO_MEMORY": "0"}}),
            "unset",
        ),
        (json!({}), "export CLAUDE_CODE_DISABLE_AUTO_MEMORY=0; unset"),
    ] {
        let (folder, questions, bots, bot, claude_code) = ready();
        settings(&folder, &of_user);
        let script = fs::read_to_string(&claude_code).unwrap();
        let unset = "unset CLAUDE_CODE_DISABLE_AUTO_MEMORY";
        assert!(script.contains(unset));
        fs::write(&claude_code, script.replace(unset, variable)).unwrap();
        let memory = folder
            .join("home/.claude/projects")
            .join(keep::project_of(&bots.folder(&bot)))
            .join("memory");
        fs::create_dir_all(&memory).unwrap();
        fs::write(memory.join("MEMORY.md"), "- [a](a.md): remembered").unwrap();

        let mut hako = hako(&folder, &bot, &claude_code);
        hako.say("いち");
        let question = questions.lock().unwrap().last().unwrap().clone();
        assert!(question.contains("What you have learned is in knowledge/"));
        for part in ["MEMORY.md", "remembered"] {
            assert!(
                !question.contains(part),
                "{part} with {of_user} and {variable}"
            );
        }
    }
}

#[test]
#[ignore = "needs Claude Code"]
fn deletes_nothing_old_that_the_user_has_in_claude_code() {
    let (folder, _, _, bot, claude_code) = ready();
    let home = folder.join("home/.claude");
    let old = [
        home.join("projects/-a/6a1f0c52-3c0f-4c51-9d0a-0f1d2c3b4a50.jsonl"),
        home.join("plans/a.md"),
    ];
    for file in &old {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "{}").unwrap();
        let time = SystemTime::now() - Duration::from_secs(60 * 86400);
        fs::File::open(file).unwrap().set_modified(time).unwrap();
    }
    // It writes this once it is done, and does it once a day.
    let done = home.join(".last-cleanup");
    let looked = |by: &str| {
        let since = Instant::now();
        while !done.exists() {
            assert!(since.elapsed() < LIMIT, "{by}");
            thread::sleep(Duration::from_millis(20));
        }
        assert!(old.iter().all(|file| file.exists()), "{by}");
    };
    let mut hako = hako(&folder, &bot, &claude_code);
    looked("the Bot");
    fs::remove_file(&done).unwrap();
    let task = json!({"title": "題名", "folder": folder.path(), "in_place": true,
        "prompt": "use Bash {\"command\": \"sleep 20\"}"});
    hako.say(&format!("use mcp__hako__start_worker {task}"));
    looked("a worker");
}

/// The Bot with this ID, as two that were made at once can come in any order.
fn one(bots: &Bots, id: &str) -> Bot {
    let mut all = bots.all().unwrap().unwrap().into_iter();
    all.find(|bot| bot.id == id).unwrap()
}

/// All that Claude Code has of it, but nothing of the user and of another Bot. With the
/// settings of the user in a git repository, Claude Code takes the Bots for a part of it.
#[test]
#[ignore = "needs Claude Code"]
fn deletes_a_bot_with_its_worker() {
    for is_in_repository in [false, true] {
        let (folder, _, bots, bot, claude_code) = ready();
        if is_in_repository {
            let git = Command::new("git").arg("init").arg(folder.path()).output();
            assert!(git.unwrap().status.success());
        }
        let home = folder.join("home/.claude");
        let logs = home.join("projects");
        let write = |file: &Path, text: &str| {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        };
        let other = bots.make("ほかの Bot", 0, "").unwrap().id;
        let of_others = [folder.path().to_path_buf(), bots.folder(&other)].map(|folder| {
            let file = logs
                .join(keep::project_of(&folder))
                .join("memory/MEMORY.md");
            write(&file, "a");
            file
        });
        write(&home.join("settings.json"), r#"{"language":"日本語"}"#);
        let config = home.with_file_name(".claude.json");
        let project = json!({"allowedTools": ["Bash(of-the-user)"]});
        let projects = json!({"projects": {folder.path().to_str().unwrap(): project}});
        write(&config, &projects.to_string());

        fs::create_dir(folder.join("a")).unwrap();
        let task = json!({"title": "題名", "folder": folder.join("a"), "prompt": "work",
            "in_place": true});
        let mut hako = hako(&folder, &bot, &claude_code);
        hako.say(&format!("use mcp__hako__start_worker {task}"));
        let since = Instant::now();
        let of_worker = loop {
            assert!(since.elapsed() < LIMIT);
            let workers = one(&bots, &bot).workers;
            // It gets a file a moment after it began.
            let mut sessions = workers.iter().flat_map(|worker| &worker.sessions);
            if let Some(file) = sessions.find_map(|id| hako.talks.log(id).unwrap()) {
                break file;
            }
            thread::sleep(Duration::from_millis(20));
        };
        let own = hako.talks.log(&one(&bots, &bot).sessions[0]);
        let own = own.unwrap().unwrap();
        let memory = own.with_file_name("memory");
        write(&memory.join("MEMORY.md"), "a");
        let of_user = of_worker.with_file_name("of-the-user.jsonl");
        write(&of_user, "");

        hako.talks.delete(&bot).unwrap();
        assert!(!own.exists() && !own.parent().unwrap().exists());
        assert!(!of_worker.exists() && of_user.exists());
        assert!(folder.join("trash").is_dir() && folder.join("a").is_dir());
        let left = Command::new("grep").args(["-rl", &bot]).arg(&home).output();
        assert_eq!(String::from_utf8_lossy(&left.unwrap().stdout), "");
        let left = bots.all().unwrap().unwrap();
        assert!(left.len() == 1 && left[0].id == other && bots.folder(&other).is_dir());
        assert!(of_others.iter().all(|file| file.exists()));
        assert!(home.join("settings.json").exists());
        let config = fs::read_to_string(config).unwrap();
        assert!(config.contains("Bash(of-the-user)"));
    }
}

/// What the documentation of Claude Code does not have is in here: `send_now`, and
/// which texts it says that it gives back.
#[test]
#[ignore = "needs Claude Code"]
fn reads_the_queue_at_once_or_gives_it_back() {
    let (folder, questions, _, bot, claude_code) = ready();
    let mut hako = hako(&folder, &bot, &claude_code);
    let last = || questions.lock().unwrap().last().unwrap().clone();

    hako.busy(&["text-1", "text-2", "text-3"]);
    let id = hako.queue[1].id.clone();
    hako.talks.take_out(&bot, &id, true).unwrap();
    hako.until(|hako| hako.returned == ["text-2"]);
    hako.talks.read_now(&bot).unwrap();
    hako.until_idle();
    assert_eq!(hako.shown(), ["long", "…", "text-1", "text-3", "fine"]);
    assert!(hako.queue.is_empty());
    assert!(last().contains("text-1") && last().contains("text-3"));
    assert!(!last().contains("text-2"));

    // A command is not read together with a text.
    hako.busy(&["text-4", "/clear", "text-5"]);
    hako.talks.read_now(&bot).unwrap();
    hako.until_idle();
    assert_eq!(
        hako.shown()[5..],
        [
            "long", "…", "text-4", "fine", "/clear", "---", "text-5", "fine"
        ]
    );

    hako.busy(&["text-6", "text-7"]);
    hako.talks.stop(&bot).unwrap();
    hako.until_idle();
    hako.until(|hako| hako.returned.len() == 2);
    assert_eq!(hako.returned[1], "text-6\ntext-7");
    assert!(hako.queue.is_empty());

    // What came back is sent again.
    hako.say("text-7");
    assert!(last().contains("text-7") && !last().contains("text-6"));
    let shown = hako.shown();
    assert_eq!(shown[13..], ["long", "…", "text-7", "fine"]);
    drop(hako);
    let next = self::hako(&folder, &bot, &claude_code);
    assert_eq!(next.shown(), shown);
}

/// Claude Code may have begun to read it by then or not.
#[test]
#[ignore = "needs Claude Code"]
fn what_was_just_said_comes_back_or_is_in_the_conversation_when_it_is_stopped() {
    let (folder, _, _, bot, claude_code) = ready();
    let mut hako = hako(&folder, &bot, &claude_code);
    for number in 0..10 {
        let text = format!("text-{number}");
        hako.send(&text);
        hako.talks.stop(&bot).unwrap();
        hako.until_idle();
        let is_back = hako.returned.contains(&text);
        assert_ne!(is_back, hako.shown().contains(&text), "{text}");
    }
    let shown = hako.shown();
    drop(hako);
    let next = self::hako(&folder, &bot, &claude_code);
    assert_eq!(next.shown(), shown);
}

/// Claude Code puts the queue in the conversation then, and Claude gets it with what
/// is said next.
#[test]
#[ignore = "needs Claude Code"]
fn the_queue_is_part_of_the_conversation_when_the_plan_is_used_up() {
    let (folder, questions, _, bot, claude_code) = ready();
    let mut hako = hako(&folder, &bot, &claude_code);
    hako.send("use it up");
    while questions.lock().unwrap().is_empty() {
        thread::sleep(Duration::from_millis(20));
    }
    hako.send("text-1");
    hako.until_idle();
    assert!(hako.queue.is_empty());
    let over = "Claude のプランの上限に達しました。";
    assert_eq!(hako.shown(), ["use it up", over, "text-1", over]);
}

#[test]
#[ignore = "needs Claude Code"]
fn the_queue_is_there_after_claude_code_was_killed_and_is_read_when_the_user_says_so() {
    let (folder, questions, _, bot, claude_code) = ready();
    let mut hako = hako(&folder, &bot, &claude_code);
    hako.busy(&["text-1", "text-2"]);
    // It writes what was said to its file a moment later.
    thread::sleep(Duration::from_millis(500));
    let pid = fs::read_to_string(folder.join("pid")).unwrap();
    let killed = Command::new("kill").args(["-9", pid.trim()]).status();
    assert!(killed.unwrap().success());
    while hako.state != State::Failed(Trouble::broke_off("signal: 9 (SIGKILL)".into())) {
        hako.hears();
    }

    hako.talks.open(&bot).unwrap();
    thread::sleep(Duration::from_millis(500));
    assert_eq!((hako.queue.len(), questions.lock().unwrap().len()), (2, 1));
    hako.talks.read_now(&bot).unwrap();
    hako.state = State::Working;
    hako.until_idle();
    let shown = hako.shown();
    let (before, texts): (Vec<_>, Vec<_>) =
        shown.iter().partition(|text| !text.starts_with("text"));
    assert_eq!(texts, ["text-1", "text-2"]);
    assert_eq!(before[0], "long");
}

/// A hook runs once Claude Code began with a text and before Claude gets it.
#[test]
#[ignore = "needs Claude Code"]
fn gives_back_what_a_hook_held_back_when_it_is_stopped() {
    let (folder, questions, _, bot, claude_code) = ready();
    let runs = folder.join("runs");
    let go = folder.join("go");
    let command = format!(
        "touch '{}'; until [ -e '{}' ]; do sleep 0.05; done",
        runs.display(),
        go.display()
    );
    let hook = json!([{"hooks": [{"type": "command", "command": command}]}]);
    settings(&folder, &json!({"hooks": {"UserPromptSubmit": hook}}));
    let mut hako = hako(&folder, &bot, &claude_code);
    hako.send("one");
    while !runs.exists() {
        thread::sleep(Duration::from_millis(20));
    }
    hako.talks.stop(&bot).unwrap();
    hako.until(|hako| hako.returned == ["one"]);
    hako.until_idle();
    assert!(hako.items.is_empty() && questions.lock().unwrap().is_empty());

    // When it makes way for the queue, Claude Code reads it once more itself.
    fs::remove_file(&runs).unwrap();
    hako.send("two");
    while !runs.exists() {
        thread::sleep(Duration::from_millis(20));
    }
    hako.send("three");
    hako.talks.read_now(&bot).unwrap();
    fs::write(&go, "").unwrap();
    hako.until_idle();
    assert_eq!(hako.shown(), ["two", "three", "fine"]);
    let question = questions.lock().unwrap().last().unwrap().clone();
    assert!(question.contains("two") && question.contains("three"));
    assert_eq!(hako.returned, ["one"]);
}

/// Hooks that keep each text with `SECRET` in it from Claude, and have Claude not answer to
/// one with `HALT`. A command that does `true` is the last thing that it does.
fn hooks(folder: &Folder) {
    let hook = |name: &str, script: &str| {
        let file = folder.join(name);
        fs::write(&file, format!("said=$(cat)\n{script}")).unwrap();
        json!([{"hooks": [{"type": "command", "command": format!("sh '{}'", file.display())}]}])
    };
    let on_text = hook(
        "on-text",
        r#"case "$said" in
        *SECRET*) echo '{"decision": "block", "reason": "it is secret 😀"}' ;;
        *'"prompt":"HALT"'*) echo '{"continue": false, "stopReason": "not now"}' ;;
        esac"#,
    );
    let on_tool = hook(
        "on-tool",
        r#"case "$said" in
        *'"command":"true"'*) echo '{"continue": false, "stopReason": "no more"}' ;;
        esac"#,
    );
    settings(
        folder,
        &json!({
            "permissions": {"allow": ["Bash(sleep 3)", "Bash(true)", "Bash(touch busy)"]},
            "hooks": {"UserPromptSubmit": on_text, "UserPromptExpansion": on_text, "PostToolUse": on_tool},
        }),
    );
    let commands = folder.join("home/.claude/commands");
    fs::create_dir(&commands).unwrap();
    fs::write(commands.join("greet.md"), "Say hello to $ARGUMENTS").unwrap();
}

const SECRET: &str = "it is secret 😀";

#[test]
#[ignore = "needs Claude Code"]
fn gives_back_what_a_hook_kept_from_claude() {
    let (folder, questions, _, bot, claude_code) = ready();
    hooks(&folder);
    let mut hako = hako(&folder, &bot, &claude_code);
    let whys = || Some(vec![SECRET.to_string()]);
    for text in ["SECRET one", "/greet SECRET"] {
        hako.say(text);
        assert_eq!(
            (hako.returned.pop().unwrap(), &hako.held),
            (text.into(), &whys())
        );
        assert_eq!(hako.shown(), Vec::<String>::new());
    }

    // In the middle of an answer, where Claude reads the others.
    hako.send(r#"use Bash {"command":"sleep 3","description":"x"}"#);
    hako.until(|hako| hako.items.len() == 2 && hako.held.is_none());
    for text in ["two", "SECRET three", "four"] {
        hako.send(text);
    }
    hako.until_idle();
    assert_eq!(
        (&hako.returned[..], &hako.held),
        (&["SECRET three".into()][..], &whys())
    );
    assert_eq!(hako.shown()[1..], ["Done", "two", "four", "fine"]);

    // After an answer, all of them are one.
    hako.busy(&["five", "SECRET six"]);
    hako.talks.read_now(&bot).unwrap();
    hako.state = State::Working;
    hako.until_idle();
    assert_eq!(hako.returned[1], "five\nSECRET six");
    assert!(
        !questions
            .lock()
            .unwrap()
            .iter()
            .any(|asked| asked.contains("SECRET"))
    );
}

#[test]
#[ignore = "needs Claude Code"]
fn says_that_a_hook_stopped_it_also_after_hako_quit() {
    let (folder, _, _, bot, claude_code) = ready();
    hooks(&folder);
    let mut first = hako(&folder, &bot, &claude_code);
    first.say("HALT");
    first.say(r#"use Bash {"command":"true","description":"x"}"#);
    let whys = |hako: &Hako| {
        let items = hako.items.iter();
        let whys = items.filter_map(|item| match &item.what {
            Shown::Trouble(trouble) => trouble.why.clone(),
            _ => None,
        });
        whys.collect::<Vec<_>>()
    };
    assert_eq!(whys(&first), ["not now", "no more"]);
    assert_eq!((first.items.len(), &first.held), (5, &None));
    first.say("and");
    assert_eq!(first.shown()[5..], ["and", "fine"]);
    let items = first.quit();

    // It keeps the notice with a time of its own.
    let next = hako(&folder, &bot, &claude_code);
    let is = |items: Vec<Item>| {
        let items = items.into_iter();
        items.map(|item| (item.id, item.what)).collect::<Vec<_>>()
    };
    assert_eq!(is(next.quit()), is(items));
}

#[test]
#[ignore = "needs Claude Code"]
fn tells_the_bot_that_a_hook_stopped_its_worker_and_not_what_the_user_said() {
    let (folder, questions, bots, bot, claude_code) = ready();
    hooks(&folder);
    let mut hako = hako(&folder, &bot, &claude_code);
    let starts = |prompt: &str| {
        let task =
            json!({"title": "題名", "folder": folder.path(), "in_place": true, "prompt": prompt});
        format!("use mcp__hako__start_worker {task}")
    };
    let told = |questions: &Questions, state: &str| {
        let all = questions.lock().unwrap();
        all.iter()
            .any(|question| question.contains(&format!(r#"state=\"{state}\""#)))
    };
    let run = r#"use Bash {"command":"true","description":"x"}"#;
    hako.say(&starts(run));
    hako.until(|_| told(&questions, "stopped by a hook of the user"));
    hako.until_idle();
    let worker = bots.all().unwrap().unwrap()[0].workers[0].number;
    let worker = format!("{bot}/w{worker}");
    hako.open(&worker);
    assert!(
        hako.shown()
            .contains(&"Claude Code の hook が処理を停止しました。".to_string())
    );

    let held = questions.lock().unwrap().len();
    hako.say("SECRET own");
    assert_eq!(hako.returned, ["SECRET own"]);
    hako.say("go");
    hako.open(&bot);
    hako.until(|hako| hako.state == State::Idle && questions.lock().unwrap().len() > held + 1);

    // Claude Code gets to it right after an answer, and is not idle in between.
    let busy = r#"use Bash {"command":"touch busy; sleep 3","description":"x"}"#;
    hako.say(&starts(busy));
    let began = Instant::now();
    while !folder.join("busy").exists() {
        assert!(began.elapsed() < LIMIT);
        thread::sleep(Duration::from_millis(20));
    }
    let before = questions.lock().unwrap().len();
    hako.say(r#"use mcp__hako__message_worker {"worker":"w2","message":"HALT"}"#);
    let all = |questions: &Questions| questions.lock().unwrap()[before..].join("\n");
    hako.until(|hako| {
        hako.state == State::Idle && all(&questions).contains(r#"<worker id=\"w2\""#)
    });
    let last = questions.lock().unwrap().last().unwrap().clone();
    let last = &last[last.rfind(r#"<worker id=\"w2\""#).unwrap()..];
    assert!(
        last.contains(r#"state=\"stopped by a hook of the user\""#),
        "{last}"
    );
    assert!(
        last.contains("may not have done all that you said"),
        "{last}"
    );
    assert!(
        !questions
            .lock()
            .unwrap()
            .iter()
            .any(|asked| asked.contains("SECRET"))
    );
}

/// By itself, before the answer goes on.
#[test]
#[ignore = "needs Claude Code"]
fn reads_what_is_left_of_the_queue_once_a_command_is_done() {
    let (folder, questions, _, bot, claude_code) = ready();
    settings(
        &folder,
        &json!({"permissions": {"allow": ["Bash(sleep 2)"]}}),
    );
    let mut hako = hako(&folder, &bot, &claude_code);
    hako.send(r#"use Bash {"command":"sleep 2","description":"x"}"#);
    hako.until(|hako| hako.items.len() == 2);
    for text in ["text-1", "text-2", "text-3"] {
        hako.send(text);
    }
    hako.until(|hako| hako.queue.len() == 3);
    hako.talks.take_out(&bot, &hako.queue[1].id, false).unwrap();
    hako.until_idle();
    assert_eq!(hako.shown()[1..], ["Done", "text-1", "text-3", "fine"]);
    assert!(hako.queue.is_empty() && hako.returned.is_empty());
    assert!(!questions.lock().unwrap().last().unwrap().contains("text-2"));
}

/// The lines are the same when Hako starts again, also after each way that it can end.
#[test]
#[ignore = "needs Claude Code"]
fn makes_the_conversation_shorter_and_says_so_or_why_not() {
    let (folder, _, _, bot, claude_code) = ready();
    let mut hako = hako(&folder, &bot, &claude_code);
    for text in ["/compact", "one", "/compact now", "/compact", "two"] {
        hako.say(text);
    }
    let failed = "コンテキストを圧縮できませんでした。";
    let mut expected = vec![
        "/compact", failed, "one", "fine", "/compact", "shorter", "/compact", failed, "two", "fine",
    ];
    assert_eq!(hako.shown(), expected);
    let summary = |hako: &Hako, at: usize| hako.talks.output(&bot, &hako.items[at].id);
    assert_eq!(summary(&hako, 5), Some(Output::Text("fine".into())));

    // It is stopped, and made way for something else. That leaves no line.
    hako.send("/compact slowly");
    hako.until(|hako| hako.is_compacting);
    hako.talks.stop(&bot).unwrap();
    hako.until_idle();
    hako.send("/compact slowly");
    hako.until(|hako| hako.is_compacting);
    hako.send("three");
    hako.until(|hako| hako.queue.len() == 1);
    hako.talks.read_now(&bot).unwrap();
    hako.until(|hako| hako.shown().last() == Some(&"fine".into()));
    assert!(!hako.is_compacting && hako.returned.is_empty());
    expected.extend(["/compact", "/compact", "three", "fine"]);
    assert_eq!(hako.shown(), expected);

    hako.say("use it up");
    hako.say("/compact");
    let over = "Claude のプランの上限に達しました。";
    expected.extend(["use it up", over, "/compact", over]);
    assert_eq!(hako.shown(), expected);

    let items = hako.quit();
    let next = self::hako(&folder, &bot, &claude_code);
    assert_eq!(next.items, items);
    assert_eq!(summary(&next, 5), Some(Output::Text("fine".into())));
}

/// Claude Code does it on its own once there is too much for Claude, before the answer.
/// What is said meanwhile gets the same answer.
#[test]
#[ignore = "needs Claude Code"]
fn makes_the_conversation_shorter_on_its_own() {
    let (folder, questions, _, bot, claude_code) = ready();
    let mut hako = hako(&folder, &bot, &claude_code);
    hako.say("slowly\nmuch");
    hako.send("one");
    hako.until(|hako| hako.is_compacting);
    hako.send("two");
    hako.until_idle();
    let mut shown = vec!["slowly\nmuch", "fine", "one", "shorter", "two", "fine"];
    assert_eq!(hako.shown(), shown);
    let question = questions.lock().unwrap().last().unwrap().clone();
    assert!(question.contains(r#""one\n""#) && question.contains(r"\ntwo\n"));
    assert!(hako.queue.is_empty() && hako.returned.is_empty());
    hako.say("three");
    shown.extend(["three", "fine"]);
    assert_eq!(hako.shown(), shown);

    let items = hako.quit();
    let next = self::hako(&folder, &bot, &claude_code);
    assert_eq!(next.items, items);
}

#[test]
#[ignore = "needs Claude Code"]
fn the_queue_waits_while_the_conversation_is_made_shorter() {
    let (folder, _, _, bot, claude_code) = ready();
    let mut hako = hako(&folder, &bot, &claude_code);
    hako.say("one");
    hako.send("/compact");
    hako.send("two");
    hako.send("three");
    hako.until(|hako| hako.queue.len() == 2);
    hako.until_idle();
    assert!(hako.queue.is_empty() && hako.returned.is_empty());
    let shown = ["one", "fine", "/compact", "shorter", "two", "three", "fine"];
    assert_eq!(hako.shown(), shown);

    hako.send("/compact");
    hako.send("four");
    hako.send("five");
    hako.until(|hako| hako.queue.len() == 2);
    hako.talks.read_now(&bot).unwrap();
    hako.until(|hako| hako.queue.is_empty());
    hako.until_idle();
    let shown = hako.shown();
    for text in ["four", "five"] {
        assert_eq!(shown.iter().filter(|shown| *shown == text).count(), 1);
    }
    assert!(hako.returned.is_empty());
}

/// Claude Code leaves a command running for it, and says so once that is done.
#[test]
#[ignore = "needs Claude Code"]
fn reads_the_queue_at_once_while_a_command_runs() {
    let (folder, _, _, bot, claude_code) = ready();
    // Without its safety check, for which there is no model, it runs no other.
    settings(
        &folder,
        &json!({"permissions": {"allow": ["Bash(sleep 5)"]}}),
    );
    let mut hako = hako(&folder, &bot, &claude_code);
    let since = Instant::now();
    hako.send(r#"use Bash {"command":"sleep 5","description":"x"}"#);
    hako.until(|hako| hako.items.len() == 2);
    // A command that just began would be stopped.
    thread::sleep(Duration::from_secs(3));
    hako.send("one");
    hako.talks.read_now(&bot).unwrap();
    hako.until(|hako| hako.items.len() == 4);
    assert_eq!(hako.shown()[1..], ["Done", "one", "fine"]);
    assert!(since.elapsed() < Duration::from_secs(5));
    hako.until(|hako| hako.items.len() == 5);
    assert_eq!(hako.shown()[4], "fine");
}

/// It is one of the answer that is stopped, and Claude left it running for that alone.
#[test]
#[ignore = "needs Claude Code"]
fn a_stop_ends_a_command_that_was_left_running_for_the_queue() {
    let (folder, _, _, bot, claude_code) = ready();
    settings(
        &folder,
        &json!({"permissions": {"allow": ["Bash(sleep 50)"]}}),
    );
    let mut hako = hako(&folder, &bot, &claude_code);
    hako.send(r#"use Bash {"command":"sleep 50","description":"x"}"#);
    hako.until(|hako| hako.items.len() == 2);
    thread::sleep(Duration::from_secs(3));
    hako.send("long");
    hako.talks.read_now(&bot).unwrap();
    hako.until(|hako| hako.is_writing);
    assert!(hako.talks.lock().talks[&bot].background);
    hako.talks.stop(&bot).unwrap();
    let since = Instant::now();
    while hako.talks.is_any_busy() {
        assert!(since.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
#[ignore = "needs Claude Code"]
fn runs_with_the_model_that_the_user_chose_also_after_hako_quit() {
    let (folder, questions, _, bot, claude_code) = ready();
    settings(&folder, &json!({"model": "sonnet"}));
    let mut hako = hako(&folder, &bot, &claude_code);
    let runs_with = |model: &'static str| {
        move |hako: &Hako| {
            let now = hako.runs.now.as_ref();
            now.is_some_and(|now| now.model.contains(model))
        }
    };
    hako.until(runs_with("sonnet"));
    let choice = Choice {
        model: Some("opus".into()),
        effort: Some("max".into()),
    };
    let opus = |model: &Model| model.value == "opus" && model.name == "Opus";
    assert!(hako.runs.models.iter().any(opus));
    hako.talks.choose(&bot, choice.clone());
    hako.say("one");
    let asked = |text: &str| {
        let question = questions.lock().unwrap().last().unwrap().clone();
        let question: Value = serde_json::from_str(&question).unwrap();
        assert_eq!(question["output_config"]["effort"], "max");
        assert!(
            question["model"].as_str().unwrap().contains(text),
            "{}",
            question["model"]
        );
    };
    asked("opus");

    let items = hako.quit();
    let mut next = self::hako(&folder, &bot, &claude_code);
    // Claude Code notes the choice down as a command, which nobody typed.
    assert_eq!((&next.items, next.shown().len()), (&items, 2));
    next.until(runs_with("opus"));
    assert_eq!(next.runs.chosen, choice);
    next.say("two");
    asked("opus");
}

#[test]
#[ignore = "needs Claude Code"]
fn offers_the_commands_and_skills_there_are_also_new_ones() {
    let (folder, questions, _, bot, claude_code) = ready();
    let skill = |name: &str| {
        let skill = folder.join(format!("home/.claude/skills/{name}/SKILL.md"));
        fs::create_dir_all(skill.parent().unwrap()).unwrap();
        fs::write(
            skill,
            format!("---\ndescription: 書く\n---\nThis is {name}."),
        )
        .unwrap();
    };
    skill("first");
    let mut hako = hako(&folder, &bot, &claude_code);
    let offers = |hako: &Hako, typed: &str| -> Vec<String> {
        let commands = hako.talks.commands(&hako.bot);
        let names = commands.find(typed, true).into_iter();
        names.map(|offer| offer.name.clone()).collect()
    };
    hako.until(|hako| offers(hako, "").starts_with(&["first".into()]));
    assert_eq!(hako.talks.commands(&bot).missing(), Vec::<&str>::new());

    // Claude Code does not hear of one that comes after it said which there are, and before
    // it looks for new ones. It takes a moment for that.
    let since = Instant::now();
    let is_new = |name: &String| name.starts_with("new");
    let mut numbers = 1..;
    let new = loop {
        skill(&format!("new{}", numbers.next().unwrap()));
        thread::sleep(Duration::from_secs(2));
        if let Some(name) = offers(&hako, "").into_iter().find(is_new) {
            break name;
        }
        assert!(since.elapsed() < LIMIT);
    };
    hako.say(&format!("/{new} 0.6.0"));
    let question = questions.lock().unwrap().last().unwrap().clone();
    assert!(question.contains(&format!("This is {new}.")), "{question}");
}

/// A skill with an agent of its own, `/code-review`, which comes with Claude Code as one,
/// and one with the name of a command that Claude Code has too.
#[test]
#[ignore = "needs Claude Code"]
fn shows_what_a_skill_with_an_agent_of_its_own_answered_also_after_hako_quit() {
    let (folder, _, _, bot, claude_code) = ready();
    skills(&folder, &[("look", "Look."), ("bg", "Look.")]);
    let mut first = hako(&folder, &bot, &claude_code);
    for text in ["/look", "/Users を見て", "/code-review", "/bg", "/context"] {
        first.say(text);
    }
    let shown = [
        "/look",
        "fine",
        "/Users を見て",
        "fine",
        "/code-review",
        "fine",
        "/bg",
        "fine",
        "/context",
        "printed",
    ];
    assert_eq!(first.shown(), shown);
    let is_command = |item: &&Item| matches!(&item.what, Shown::Said { parts } if matches!(parts[..], [Part::Command(_)]));
    assert_eq!(first.items.iter().filter(is_command).count(), 4);
    let items = first.quit();
    let next = hako(&folder, &bot, &claude_code);
    assert_eq!(next.items, items);
}

/// Claude Code keeps what was said, and Claude gets it with what is said next. It is there as
/// any other text that Claude did not answer to, and what the user writes meanwhile is not
/// touched.
#[test]
#[ignore = "needs Claude Code"]
fn a_skill_with_an_agent_of_its_own_stays_in_the_conversation_when_it_is_stopped() {
    let (folder, questions, _, bot, claude_code) = ready();
    skills(&folder, &[("slow", "long")]);
    let mut first = hako(&folder, &bot, &claude_code);
    first.send("/slow");
    while questions.lock().unwrap().is_empty() {
        thread::sleep(Duration::from_millis(20));
    }
    let draft = vec!["打ちかけ".into()];
    first.talks.write_draft(&bot, draft.clone(), None);
    first.talks.stop(&bot).unwrap();
    first.until_idle();
    let command = Part::Command("/slow".into());
    let is_said = |item: &Item| {
        item.what
            == Shown::Said {
                parts: vec![command.clone()],
            }
    };
    assert!(first.items.len() == 1 && is_said(&first.items[0]));
    assert!(first.returned.is_empty());
    let (drafts, returned) = first.talks.written();
    assert!(drafts[&bot] == draft && returned.is_empty());

    first.say("次");
    assert!(questions.lock().unwrap().last().unwrap().contains("/slow"));
    // Claude Code may have begun with it by then or not.
    for wait in (0..10).map(|number| number * 10) {
        let (said, back) = (first.items.len(), first.returned.len());
        first.send("/slow");
        thread::sleep(Duration::from_millis(wait));
        first.talks.stop(&bot).unwrap();
        first.until_idle();
        let is_back = first.returned.len() > back;
        assert_ne!(is_back, first.items[said..].iter().any(is_said), "{wait}");
    }
    let items = first.quit();
    let next = hako(&folder, &bot, &claude_code);
    assert_eq!(next.items, items);
}

/// Skills of the user with an agent of their own, by their names and what they say.
fn skills(folder: &Folder, skills: &[(&str, &str)]) {
    for (name, says) in skills {
        let skill = folder.join(format!("home/.claude/skills/{name}/SKILL.md"));
        fs::create_dir_all(skill.parent().unwrap()).unwrap();
        let skill_text = format!("---\ndescription: 見る\ncontext: fork\n---\n{says}");
        fs::write(skill, skill_text).unwrap();
    }
}

/// An image of 30x20 and one of 40x20.
const IMAGES: [&str; 2] = [
    "iVBORw0KGgoAAAANSUhEUgAAAB4AAAAUCAIAAAAVyRqTAAAAIUlEQVR4nGP8z0ArwEQzk0eNHjV61OhRo0eNHjWahkYDAKmaASfq+1XNAAAAAElFTkSuQmCC",
    "iVBORw0KGgoAAAANSUhEUgAAACgAAAAUCAIAAABwJOjsAAAAJUlEQVR4nO3NMQEAAAgDoGn/zhpjDxRgkkvDVlaxWCwWi8XiigcuqQEnnWbPLQAAAABJRU5ErkJggg==",
];

/// What the user said, with the size of each image in the place of its ID, which is
/// another one after Hako was opened again.
fn said_in(items: &[Item]) -> Vec<Vec<Part>> {
    let said = items.iter().filter_map(|item| match &item.what {
        Shown::Said { parts } => Some(parts.clone()),
        _ => None,
    });
    let mut said: Vec<_> = said.collect();
    for part in said.iter_mut().flatten() {
        if let Part::Image(image) = part {
            image.id = image.width.to_string();
        }
    }
    said
}

#[test]
#[ignore = "needs Claude Code"]
fn images_and_files_are_where_the_user_put_them_for_claude_and_after_hako_quit() {
    let (folder, questions, _, bot, claude_code) = ready();
    let skill = folder.join("home/.claude/skills/look/SKILL.md");
    fs::create_dir_all(skill.parent().unwrap()).unwrap();
    fs::write(skill, "---\ndescription: a\n---\nThis is a skill.").unwrap();
    skills(&folder, &[("aside", "This has an agent.")]);
    let inside = folder.join("日本 語 [1]");
    fs::create_dir(&inside).unwrap();
    for name in ["a.log", "b.log", "C#.log"] {
        fs::write(inside.join(name), format!("this is in {name}")).unwrap();
    }
    let file = |path: PathBuf| {
        Part::File(said::File {
            path: path.to_str().unwrap().into(),
        })
    };

    let mut hako = hako(&folder, &bot, &claude_code);
    let talks = hako.talks.clone();
    let image = |which: usize, path: Option<&str>| {
        let data = BASE64_STANDARD.decode(IMAGES[which]).unwrap();
        let path = path.map(String::from);
        let image = Some(data);
        talks.attach(Found { path, image }).unwrap().unwrap()
    };
    let last = || questions.lock().unwrap().last().unwrap().clone();

    let mixed = [
        "一覧、".into(),
        image(0, None),
        " は ".into(),
        image(1, Some("/x/ui [1].png")),
        " と違う。ログは".into(),
        file(inside.join("a.log")),
        file(inside.join("b.log")),
        "と".into(),
        file(inside.join("")),
    ];
    hako.send_parts(&mixed);
    hako.until_idle();
    let question = last();
    for name in ["a.log", "b.log"] {
        assert!(question.contains(&format!("this is in {name}")), "{name}");
    }
    let order = [
        "一覧、[画像1]",
        IMAGES[0],
        " は [画像: ",
        IMAGES[1],
        " と違う。",
    ];
    let places: Vec<_> = order.iter().map(|part| question.find(part)).collect();
    assert!(places.is_sorted() && places[0].is_some(), "{places:?}");

    // Claude Code does not read this one by itself, and Claude is told where it is.
    hako.send_parts(&["これ ".into(), file(inside.join("C#.log"))]);
    hako.until_idle();
    assert!(last().contains("これ [ファイル: ") && last().contains("C#.log"));

    // Of a skill, also right after its name.
    hako.send_parts(&["/look".into(), image(0, None)]);
    hako.until_idle();
    assert!(last().contains("This is a skill."));
    hako.send_parts(&["/look 0.6.0 ".into(), image(0, None), " を見て".into()]);
    hako.until_idle();
    let question = last();
    assert!(question.contains("This is a skill.") && question.contains("0.6.0 [画像1] を見て"));
    let is_command_with_image = |hako: &Hako| {
        matches!(&hako.items.iter().rev().nth(1).unwrap().what,
            Shown::Said { parts } if matches!(parts[..], [Part::Command(_), _, Part::Image(_), _]))
    };
    assert!(is_command_with_image(&hako));
    hako.send_parts(&["/aside 0.6.0 ".into(), image(0, None), " を見て".into()]);
    hako.until_idle();
    assert!(last().contains("This has an agent.") && is_command_with_image(&hako));

    // Neither is a command.
    hako.send_parts(&[image(0, None), "/look".into()]);
    hako.until_idle();
    hako.send_parts(&["/x/y は ".into(), image(1, None)]);
    hako.until_idle();
    assert_eq!(hako.shown().last().unwrap(), "fine");

    // Read together.
    hako.busy(&[]);
    hako.send_parts(&[image(0, None), " ひとつ".into()]);
    hako.send("ふたつ");
    hako.send_parts(&["みっつ ".into(), image(1, None)]);
    hako.until(|hako| hako.queue.len() == 3);
    hako.talks.read_now(&bot).unwrap();
    hako.until_idle();

    // Read once the command is done, and Claude Code moves the image behind the text.
    hako.send(&format!("use Bash {}", json!({"command": "sleep 3"})));
    hako.until(|hako| hako.shown().last().unwrap() == "step");
    hako.send_parts(&["途中 ".into(), image(0, None), " 後".into()]);
    hako.until_idle();
    assert!(last().contains("途中 [画像1]"));

    let said = said_in(&hako.items);
    assert_eq!(said.len(), 13);
    drop(talks);
    hako.quit();
    let next = self::hako(&folder, &bot, &claude_code);
    assert_eq!(said_in(&next.items), said);
}

#[test]
#[ignore = "needs Claude Code"]
fn goes_on_after_hako_ended_in_the_middle_only_when_the_user_says_so() {
    let (folder, questions, _, bot, claude_code) = ready();
    let asked = || questions.lock().unwrap().len();
    let again = |hako: Hako| {
        // It writes what was said to its file a moment later.
        thread::sleep(Duration::from_millis(500));
        hako.quit();
        let before = asked();
        let next = self::hako(&folder, &bot, &claude_code);
        assert_eq!(next.state, State::Failed(Trouble::stopped()));
        thread::sleep(Duration::from_millis(500));
        assert_eq!(asked(), before);
        next
    };
    let texts = |hako: &Hako| {
        let queue = hako.queue.iter().map(|text| said::text(&text.parts));
        queue.collect::<Vec<_>>()
    };
    let go_on = |hako: &mut Hako| {
        hako.talks.go_on(&bot).unwrap();
        hako.state = State::Working;
    };

    let mut hako = self::hako(&folder, &bot, &claude_code);
    hako.busy(&["text-1", "text-2"]);
    let mut hako = again(hako);
    assert_eq!(texts(&hako), ["text-1", "text-2"]);
    go_on(&mut hako);
    hako.until_idle();
    assert!(hako.queue.is_empty());
    let shown = hako.shown();
    let count = |text: &str| shown.iter().filter(|shown| *shown == text).count();
    assert_eq!((count("text-1"), count("text-2")), (1, 1));

    // Two that are read at once.
    hako.busy(&["text-3", "long"]);
    hako.talks.read_now(&bot).unwrap();
    hako.until(|hako| hako.queue.is_empty());
    hako.until(|hako| hako.is_writing);
    let mut hako = again(hako);
    assert_eq!(texts(&hako), [""; 0]);
    go_on(&mut hako);
    hako.until_idle();
    assert_eq!(hako.shown().iter().filter(|it| *it == "text-3").count(), 1);

    // One that is read between two steps has its own ID in what is kept too.
    hako.send(r#"use Bash {"command":"sleep 2"}"#);
    hako.until(|hako| hako.shown().last().unwrap() == "step");
    hako.send("text-4");
    hako.until(|hako| hako.queue.len() == 1);
    let id = hako.queue[0].id.clone();
    hako.until_idle();
    thread::sleep(Duration::from_millis(500));
    hako.quit();
    let next = self::hako(&folder, &bot, &claude_code);
    assert_eq!(next.state, State::Idle);
    let all = next.talks.lock();
    assert!(all.talks[&bot].conversation.as_ref().unwrap().has(&id));
}

#[test]
#[ignore = "needs Claude Code"]
fn a_bot_answers_nothing_as_it_is_opened_after_hako_cut_its_worker_off() {
    let (folder, questions, bots, bot, claude_code) = ready();
    let task = json!({"title": "題名", "folder": folder.path(), "in_place": true,
        "prompt": "long"});
    let mut first = hako(&folder, &bot, &claude_code);
    first.say(&format!("use mcp__hako__start_worker {task}"));
    let worker = format!("{bot}/w1");
    let since = Instant::now();
    let is_alone = || {
        let unfinished = &bots.all().unwrap().unwrap()[0].unfinished;
        unfinished.keys().eq([&worker])
    };
    let is_asked = || {
        let all = questions.lock().unwrap();
        all.iter().any(|question| question.contains("You work for"))
    };
    while !(is_alone() && is_asked()) {
        assert!(since.elapsed() < LIMIT);
        thread::sleep(Duration::from_millis(20));
    }
    thread::sleep(Duration::from_millis(500));
    first.quit();

    let before = questions.lock().unwrap().len();
    let mut next = hako(&folder, &bot, &claude_code);
    assert_eq!(next.state, State::Failed(Trouble::stopped()));
    thread::sleep(Duration::from_secs(2));
    assert_eq!(questions.lock().unwrap().len(), before);
    next.open(&worker);
    assert_eq!(next.state, State::Failed(Trouble::stopped()));
    next.talks.go_on(&worker).unwrap();
    next.state = State::Working;
    next.until_idle();
    assert_eq!(next.shown().last().unwrap(), "fine");
    let all = questions.lock().unwrap();
    assert!(all[before..].iter().any(|asked| asked.contains("続けて")));
}
