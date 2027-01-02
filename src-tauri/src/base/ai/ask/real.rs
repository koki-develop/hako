//! With the real Claude Code, and a server in here in the place of the model, so nobody has
//! to be signed in and nothing is paid for. `HAKO_CLAUDE_CODE` is the path of the one to try:
//!
//! ```sh
//! HAKO_CLAUDE_CODE="$(which claude)" cargo test ai::ask::real -- --ignored
//! ```

use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;

use serde_json::Value;

use super::*;
use crate::testing::Folder;

/// What was asked of the model: the header, and what it says.
type Asked = Arc<Mutex<Vec<(String, Value)>>>;

/// Says "Hello" to all that is asked.
fn serve() -> (String, Asked) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Asked::default();
    let all = asked.clone();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let asked = asked.clone();
            thread::spawn(move || answer(stream, &asked));
        }
    });
    (address, all)
}

fn answer(mut stream: TcpStream, asked: &Asked) -> Option<()> {
    let mut from = BufReader::new(stream.try_clone().ok()?);
    let mut header = String::new();
    while !header.ends_with("\r\n\r\n") {
        if from.read_line(&mut header).ok()? == 0 {
            return None;
        }
    }
    let header = header.to_lowercase();
    let length = header
        .lines()
        .find_map(|line| line.strip_prefix("content-length:"));
    let mut body = vec![0; length.map_or(0, |length| length.trim().parse().unwrap())];
    from.read_exact(&mut body).ok()?;
    if !header.starts_with("post /v1/messages?") {
        let none = "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
        return stream.write_all(none.as_bytes()).ok();
    }
    let body = serde_json::from_slice(&body).unwrap();
    asked.lock().unwrap().push((header, body));
    let usage = json!({ "input_tokens": 1, "output_tokens": 1 });
    let message = json!({
        "id": "msg_1", "type": "message", "role": "assistant", "model": "claude", "content": [],
        "stop_reason": null, "stop_sequence": null, "usage": usage,
    });
    let events = [
        json!({ "type": "message_start", "message": message }),
        json!({ "type": "content_block_start", "index": 0,
            "content_block": { "type": "text", "text": "" } }),
        json!({ "type": "content_block_delta", "index": 0,
            "delta": { "type": "text_delta", "text": "Hello" } }),
        json!({ "type": "content_block_stop", "index": 0 }),
        json!({ "type": "message_delta", "usage": usage,
            "delta": { "stop_reason": "end_turn", "stop_sequence": null } }),
        json!({ "type": "message_stop" }),
    ];
    let events = events.map(|event| {
        let name = event["type"].as_str().unwrap();
        format!("event: {name}\ndata: {event}\n\n")
    });
    let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n";
    stream
        .write_all((head.to_owned() + &events.concat()).as_bytes())
        .ok()
}

/// The Claude Code of someone who is signed in, or is not.
fn claude_code(folder: &Folder, address: &str, is_signed_in: bool) -> Got {
    let path = folder.join("claude");
    let program = std::env::var("HAKO_CLAUDE_CODE").expect("HAKO_CLAUDE_CODE is its path");
    let token = if is_signed_in {
        "export CLAUDE_CODE_OAUTH_TOKEN=none"
    } else {
        ""
    };
    // An agent that runs the tests can have the last ones set.
    let script = format!(
        "#!/bin/sh
        export HOME='{}' ANTHROPIC_BASE_URL='{address}'
        export CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1
        unset CLAUDE_CODE_OAUTH_TOKEN CLAUDE_CODE_REMOTE CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST
        unset CLAUDE_CONFIG_DIR CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR
        {token}
        exec '{program}' \"$@\"",
        folder.path().display(),
    );
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    Got::at(path)
}

/// All files in it that have the words.
fn with(words: &str, folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).unwrap().flatten();
    entries
        .flat_map(|entry| {
            let (path, kind) = (entry.path(), entry.file_type().unwrap());
            if kind.is_dir() {
                with(words, &path)
            } else {
                let has = kind.is_file()
                    && String::from_utf8_lossy(&fs::read(&path).unwrap()).contains(words);
                if has { vec![path] } else { vec![] }
            }
        })
        .collect()
}

#[test]
#[ignore = "needs Claude Code"]
fn asks_the_text_as_it_is_with_the_plan_of_the_user() {
    let folder = Folder::new();
    let (address, asked) = serve();
    let claude = claude_code(&folder, &address, true);
    // What the user set up is not for this: a key that is paid for, and what Claude is to know.
    fs::create_dir(folder.join(".claude")).unwrap();
    let settings = json!({ "env": { "ANTHROPIC_API_KEY": "paid" }, "apiKeyHelper": "echo paid" });
    fs::write(folder.join(".claude/settings.json"), settings.to_string()).unwrap();
    fs::write(folder.join(".claude/CLAUDE.md"), "Speak like a pirate.").unwrap();
    let secret = folder.join("secret");
    fs::write(&secret, "what is in the file").unwrap();

    for text in [
        format!("@{} ultrathink\n\n\"七つの海\"\t", secret.display()),
        "/help 七つの海".into(),
        "!ls 七つの海 \\ #".into(),
    ] {
        let question = Question {
            model: "sonnet",
            system: "Translate the document into English.",
            text: &text,
            asks: "Translate the document.",
        };
        let mut told = Vec::new();
        let ended = Asking::default().ask(&claude, &question, &mut |is| told.push(is));
        assert_eq!((ended, told), (Ok(()), vec![Told::More("Hello".into())]));

        let asked = std::mem::take(&mut *asked.lock().unwrap());
        let [(header, body)] = &asked[..] else {
            panic!("it was asked {} times", asked.len());
        };
        assert!(!header.contains("x-api-key"), "{header}");
        assert!(header.contains("authorization: bearer none"), "{header}");
        assert!(body["model"].as_str().unwrap().contains("sonnet"));
        assert_eq!(body["tools"].as_array().map_or(0, Vec::len), 0);
        let content = body["messages"][0]["content"].as_array().unwrap();
        assert_eq!(content[0]["source"]["data"], text);
        let said = body.to_string();
        for unwanted in ["what is in the file", "pirate"] {
            assert!(!said.contains(unwanted), "{said}");
        }
    }
    assert_eq!(with("七つの海", folder.path()), [] as [PathBuf; 0]);
}

#[test]
#[ignore = "needs Claude Code"]
fn says_that_the_user_is_not_signed_in() {
    let folder = Folder::new();
    let (address, _) = serve();
    let claude = claude_code(&folder, &address, false);
    let question = Question {
        model: "haiku",
        system: "Translate it.",
        text: "あ",
        asks: "Go.",
    };
    let asked = Asking::default().ask(&claude, &question, &mut |_| {});
    assert_eq!(asked, Err(Why::Refused(Refusal::SignedOut)));
}
