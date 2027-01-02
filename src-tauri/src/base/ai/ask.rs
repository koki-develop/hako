//! Asks Claude once, without a conversation: one text goes in, and the answer comes as it is
//! written. Claude Code has no tool then, and keeps nothing of it. No Tauri types.
//!
//! What it writes is in the types of its SDK (`SDKMessage`), and `ask/` has lines that it
//! really wrote.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::json;

use super::switch::{Got, No};
use super::words::Refusal;

/// How long no word of the answer may come before it has failed. Claude Code tries again by
/// itself meanwhile, for minutes.
const SILENCE: Duration = Duration::from_secs(30);

/// How long it has to end by itself once the answer is there.
const ENDS_WITHIN: Duration = Duration::from_secs(5);

pub struct Question<'a> {
    /// A name of `--model`.
    pub model: &'a str,
    /// What it is to do with the text.
    pub system: &'a str,
    /// What is not to be followed but worked on. It goes as a document: as what someone typed,
    /// Claude Code would read the files that it names with an `@`, and take what begins with
    /// a `/` for a command.
    pub text: &'a str,
    /// What is asked about the document.
    pub asks: &'a str,
}

/// What comes of it on the way.
#[derive(Debug, PartialEq, Eq)]
pub enum Told {
    /// More of the answer.
    More(String),
    /// What came so far does not count any more: it is written anew.
    Anew,
    /// The plan is used up, and it goes on for extra money, as the user set up.
    Pays,
}

/// Why there is no whole answer.
#[derive(Debug, PartialEq, Eq)]
pub enum Why {
    /// The AI features are off.
    Off,
    /// [`Asking::stop`] was called.
    Stopped,
    Refused(Refusal),
    /// The text is longer than the model can read.
    TooLong,
    NotStarted(String),
    /// Without what was asked or answered, for the record.
    Failed(String),
}

/// One question, for whoever may stop it.
#[derive(Clone, Default)]
pub struct Asking(Arc<Mutex<Going>>);

#[derive(Default)]
struct Going {
    is_stopped: bool,
    claude: Option<Child>,
}

impl Asking {
    /// Also before it was asked.
    pub fn stop(&self) {
        let mut going = self.going();
        going.is_stopped = true;
        if let Some(claude) = &mut going.claude {
            // It is gone already when this fails.
            let _ = claude.kill();
        }
    }

    pub fn is_stopped(&self) -> bool {
        self.going().is_stopped
    }

    fn going(&self) -> MutexGuard<'_, Going> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Asks it, and comes back once all of the answer is there or there will be none.
    pub fn ask(
        &self,
        claude_code: &Got,
        question: &Question,
        tell: &mut dyn FnMut(Told),
    ) -> Result<(), Why> {
        self.ask_within(SILENCE, claude_code, question, tell)
    }

    fn ask_within(
        &self,
        silence: Duration,
        claude_code: &Got,
        question: &Question,
        tell: &mut dyn FnMut(Told),
    ) -> Result<(), Why> {
        let mut claude = match claude_code.start(|path| start(path, question)) {
            Ok(claude) => claude,
            Err(No::Off) => return Err(Why::Off),
            Err(No::Failed(error)) => return Err(Why::NotStarted(error)),
        };
        let (input, output) = (claude.stdin.take(), claude.stdout.take());
        {
            let mut going = self.going();
            if going.is_stopped {
                let _ = claude.kill();
            }
            going.claude = Some(claude);
        }
        let said = said(question);
        // A long text does not fit into the pipe at once. It ends once it has answered, as
        // nothing more can come.
        thread::spawn(move || input.map(|mut input| input.write_all(said.as_bytes())));
        let (send, lines) = mpsc::channel();
        thread::spawn(move || {
            let output = output.map(BufReader::new);
            for line in output.into_iter().flat_map(BufRead::lines) {
                if line.is_err() || send.send(line).is_err() {
                    return;
                }
            }
        });

        let mut heard = Heard::default();
        let mut last_word = Instant::now();
        let ended = loop {
            let left = silence.saturating_sub(last_word.elapsed());
            match lines.recv_timeout(left) {
                Ok(Ok(line)) => {
                    let before = heard.letters;
                    if let Some(ended) = heard.hear(&line, tell) {
                        break ended;
                    }
                    if heard.letters != before {
                        last_word = Instant::now();
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    break Err(Why::Failed("no word came for too long".into()));
                }
                Ok(Err(_)) | Err(RecvTimeoutError::Disconnected) => {
                    break Err(Why::Failed("it ended without an answer".into()));
                }
            }
        };
        let is_stopped = self.is_stopped();
        self.end(ended.is_ok());
        if is_stopped { Err(Why::Stopped) } else { ended }
    }

    /// Waits until it is gone.
    fn end(&self, by_itself: bool) {
        let Some(mut claude) = self.going().claude.take() else {
            return;
        };
        let since = Instant::now();
        while by_itself && since.elapsed() < ENDS_WITHIN {
            if !matches!(claude.try_wait(), Ok(None)) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let _ = claude.kill();
        let _ = claude.wait();
    }
}

fn start(claude_code: &Path, question: &Question) -> Result<Child, String> {
    let folder = folder().map_err(|error| format!("there is no folder for it: {error}"))?;
    Command::new(claude_code)
        .args(["--print", "--verbose"])
        .args(["--input-format", "stream-json"])
        .args(["--output-format", "stream-json"])
        .arg("--include-partial-messages")
        // Nothing of what the user set up for their own work.
        .arg("--safe-mode")
        // `--safe-mode` still takes an API key in their settings, which would be paid for.
        .args(["--setting-sources", ""])
        .args(["--tools", ""])
        .arg("--strict-mcp-config")
        .arg("--disable-slash-commands")
        .arg("--no-session-persistence")
        .args(["--system-prompt", question.system])
        .args(["--model", question.model])
        .args(["--effort", "low"])
        .env("DISABLE_UPDATES", "1")
        .env("CLAUDE_CODE_DISABLE_ATTACHMENTS", "1")
        .env_remove("ANTHROPIC_API_KEY")
        .env_remove("ANTHROPIC_AUTH_TOKEN")
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())
}

/// An empty one, and always the same: Claude Code remembers each that it was in.
fn folder() -> std::io::Result<PathBuf> {
    let folder = std::env::temp_dir().join("hako-asks");
    fs::create_dir_all(&folder)?;
    Ok(folder)
}

fn said(question: &Question) -> String {
    let document = json!({ "type": "text", "media_type": "text/plain", "data": question.text });
    let content = json!([
        { "type": "document", "source": document },
        { "type": "text", "text": question.asks },
    ]);
    let message = json!({ "role": "user", "content": content });
    format!("{}\n", json!({ "type": "user", "message": message }))
}

/// What Claude Code said of the answer so far.
#[derive(Default)]
struct Heard {
    /// How many letters of it came, also of what does not count any more.
    letters: usize,
    /// Whether there is something that would not count any more if it was written anew.
    has_some: bool,
    pays: bool,
    refused: Option<Refusal>,
}

#[derive(Deserialize)]
struct Line {
    r#type: String,
    event: Option<Event>,
    rate_limit_info: Option<Limit>,
    error: Option<String>,
    api_error: Option<String>,
    #[serde(default)]
    is_error: bool,
    terminal_reason: Option<String>,
}

#[derive(Deserialize)]
struct Event {
    r#type: String,
    delta: Option<Delta>,
}

#[derive(Deserialize)]
struct Delta {
    text: Option<String>,
    stop_reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Limit {
    #[serde(default)]
    is_using_overage: bool,
}

impl Heard {
    /// Tells what a line says, and gives how it ended, once it did.
    fn hear(&mut self, line: &str, tell: &mut dyn FnMut(Told)) -> Option<Result<(), Why>> {
        let Ok(line) = serde_json::from_str::<Line>(line) else {
            // Of a line that has a part of the answer, that part would be missing.
            let has_words = line.contains("\"text_delta\"");
            return has_words.then(|| Err(Why::Failed("a part of the answer is unknown".into())));
        };
        match line.r#type.as_str() {
            "stream_event" => return self.write(line.event?, tell),
            "rate_limit_event" => {
                let pays = line.rate_limit_info.is_some_and(|is| is.is_using_overage);
                if pays && !self.pays {
                    self.pays = true;
                    tell(Told::Pays);
                }
            }
            "assistant" => {
                let error = line.api_error.or(line.error);
                self.refused = error.as_deref().and_then(Refusal::of).or(self.refused);
            }
            "result" => return Some(self.end(&line)),
            _ => {}
        }
        None
    }

    fn write(&mut self, event: Event, tell: &mut dyn FnMut(Told)) -> Option<Result<(), Why>> {
        // It begins anew when the connection broke off.
        if event.r#type == "message_start" && self.has_some {
            self.has_some = false;
            tell(Told::Anew);
        }
        let Delta { text, stop_reason } = event.delta?;
        if let Some(text) = text.filter(|text| !text.is_empty()) {
            self.letters += text.len();
            self.has_some = true;
            tell(Told::More(text));
        }
        // It would be asked to go on, which nobody can put together again.
        let is_full = ["max_tokens", "model_context_window_exceeded"];
        let why = stop_reason.filter(|why| is_full.contains(&why.as_str()))?;
        Some(Err(Why::Failed(format!("the answer broke off: {why}"))))
    }

    fn end(&self, line: &Line) -> Result<(), Why> {
        if line.terminal_reason.as_deref() == Some("prompt_too_long") {
            return Err(Why::TooLong);
        }
        if !line.is_error && self.has_some {
            return Ok(());
        }
        if let Some(refused) = self.refused.filter(|_| line.is_error) {
            return Err(Why::Refused(refused));
        }
        let why = line
            .api_error
            .as_deref()
            .or(line.terminal_reason.as_deref());
        let why = why.unwrap_or("it did not say why");
        Err(Why::Failed(format!("there was no answer: {why}")))
    }
}

#[cfg(test)]
mod real;

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;
    use crate::testing::{Folder, wait};

    const QUESTION: Question = Question {
        model: "sonnet",
        system: "Translate it.",
        text: "@/etc/passwd\n\"あ\"",
        asks: "Go.",
    };

    /// What is shown in the end, whether it is said that it is paid for, and how it ended.
    fn hear(lines: &str) -> (String, bool, Result<(), Why>) {
        let (mut heard, mut shown, mut pays) = (Heard::default(), String::new(), false);
        let mut tell = |told| match told {
            Told::More(more) => shown.push_str(&more),
            Told::Anew => shown.clear(),
            Told::Pays => pays = true,
        };
        let ended = lines.lines().find_map(|line| heard.hear(line, &mut tell));
        (shown, pays, ended.unwrap())
    }

    #[test]
    fn shows_what_claude_writes_and_not_what_it_thinks() {
        let answered = hear(include_str!("ask/answered.jsonl"));
        assert_eq!(answered, ("Hello".into(), false, Ok(())));
    }

    #[test]
    fn says_why_there_is_no_answer() {
        for (lines, why) in [
            (
                include_str!("ask/signed-out.jsonl"),
                Why::Refused(Refusal::SignedOut),
            ),
            (
                include_str!("ask/expired.jsonl"),
                Why::Refused(Refusal::SignedOut),
            ),
            (
                include_str!("ask/used-up.jsonl"),
                Why::Refused(Refusal::UsedUp),
            ),
            (include_str!("ask/too-long.jsonl"), Why::TooLong),
        ] {
            assert_eq!(hear(lines).2, Err(why));
        }
        for lines in [
            include_str!("ask/refused.jsonl"),
            include_str!("ask/error.jsonl"),
        ] {
            assert!(matches!(hear(lines).2, Err(Why::Failed(_))));
        }
    }

    #[test]
    fn says_that_it_goes_on_for_extra_money() {
        let paid = hear(include_str!("ask/pays.jsonl"));
        assert_eq!(paid, ("Hello".into(), true, Ok(())));
    }

    #[test]
    fn has_nothing_twice_of_an_answer_that_is_written_anew() {
        let anew = hear(include_str!("ask/anew.jsonl"));
        assert_eq!(anew, ("Hello".into(), false, Ok(())));
    }

    /// Claude Code has it go on by itself then, and ends well with the last part alone.
    #[test]
    fn an_answer_that_has_no_room_is_none() {
        let (shown, _, ended) = hear(include_str!("ask/broke-off.jsonl"));
        assert_eq!(shown, "part1 ");
        assert!(matches!(ended, Err(Why::Failed(_))));
    }

    /// A Claude Code that does this.
    fn claude_code(folder: &Folder, does: &str) -> Got {
        let path = folder.join("claude");
        fs::write(
            &path,
            format!("#!/bin/sh\ncd '{}'\n{does}\n", folder.path().display()),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        Got::at(path)
    }

    fn saying(lines: &str) -> String {
        format!("cat <<'END'\n{lines}END\n")
    }

    #[test]
    fn gives_the_text_as_a_document_alone_on_the_input() {
        let folder = Folder::new();
        let answers = saying(include_str!("ask/answered.jsonl"));
        let claude = claude_code(
            &folder,
            &format!("echo \"$@\" > args\ncat > said\n{answers}"),
        );
        let mut told = Vec::new();
        let asked = Asking::default().ask(&claude, &QUESTION, &mut |is| told.push(is));
        assert_eq!(asked, Ok(()));
        assert_eq!(told, [Told::More("Hel".into()), Told::More("lo".into())]);
        let said: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(folder.join("said")).unwrap()).unwrap();
        let content = &said["message"]["content"];
        assert_eq!(content[0]["source"]["data"], QUESTION.text);
        assert_eq!(content[1]["text"], QUESTION.asks);
        let args = fs::read_to_string(folder.join("args")).unwrap();
        assert!(!args.contains("passwd"), "{args}");
    }

    #[test]
    fn gives_up_when_no_word_comes_though_claude_code_says_something() {
        let folder = Folder::new();
        let line = r#"{"type":"system","subtype":"api_retry"}"#;
        let claude = claude_code(
            &folder,
            &format!("while echo '{line}'; do sleep 0.02; done"),
        );
        let silence = Duration::from_millis(200);
        let asked = Asking::default().ask_within(silence, &claude, &QUESTION, &mut |_| {});
        assert!(matches!(asked, Err(Why::Failed(_))));
    }

    #[test]
    fn stops_before_and_while_it_is_answered() {
        let folder = Folder::new();
        let claude = claude_code(&folder, "echo > began; exec sleep 60");
        let asking = Asking::default();
        let (stops, began) = (asking.clone(), folder.join("began"));
        let stopping = thread::spawn(move || {
            wait("it began", || began.exists());
            stops.stop();
        });
        assert_eq!(
            asking.ask(&claude, &QUESTION, &mut |_| {}),
            Err(Why::Stopped)
        );
        stopping.join().unwrap();
        assert_eq!(
            asking.ask(&claude, &QUESTION, &mut |_| {}),
            Err(Why::Stopped)
        );
    }

    #[test]
    fn says_that_claude_code_ended_without_an_answer() {
        let folder = Folder::new();
        let claude = claude_code(&folder, "exit 1");
        let asked = Asking::default().ask(&claude, &QUESTION, &mut |_| {});
        assert!(matches!(asked, Err(Why::Failed(_))));
    }
}
