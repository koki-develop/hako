//! What a Bot has done with the Bots, which Hako does.

use std::fmt::Write;

use hako_runner::messages::{Ask, ChangedBot, NewBot, OfBots, What};
use serde_json::{Value, json};

use crate::workers::{Hako, LISTENS, bot, line};

impl Hako {
    /// What the Bot wants to have done next, by its question.
    fn wants(&self) -> (String, OfBots) {
        self.next_of("wants", |message| match &message.what {
            What::Asks { question, what } => Some((question.clone(), what.clone())),
            _ => None,
        })
    }

    fn did(&self, question: &str, text: &str, meta: Option<Value>) {
        self.ask(Ask::Answer {
            question: question.into(),
            done: Ok(text.into()),
            meta,
        });
    }

    /// Whether the Bot wanted anything so far.
    fn has_wanted(&self) -> bool {
        self.is_heard("bot");
        let messages = self.messages.borrow();
        let mut all = messages.iter();
        all.any(|message| matches!(message.what, What::Asks { .. }))
    }
}

/// Uses a tool, and does not wait for what comes of it.
pub fn call(id: &str, name: &str, arguments: &Value) -> String {
    let message = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
        "params": {"name": name, "arguments": arguments}});
    json!({"type": "control_request", "request_id": id,
        "request": {"subtype": "mcp_message", "server_name": "hako", "message": message}})
    .to_string()
}

#[test]
fn has_hako_do_it_and_answers_with_what_came_of_it() {
    let mut script = String::new();
    for (name, arguments) in [
        ("list_bots", json!({})),
        ("create_bot", json!({"name": "レビュー"})),
        ("update_bot", json!({"bot": "b", "instructions": "短く。"})),
    ] {
        writeln!(script, "calls {name} '{arguments}'").unwrap();
    }
    let host = Hako::with(&[], &format!("{script}answers ok; {LISTENS}"));
    let new = NewBot {
        name: "レビュー".into(),
        instructions: None,
    };
    let changed = ChangedBot {
        bot: "b".into(),
        name: None,
        instructions: Some("短く。".into()),
    };
    for expected in [
        OfBots::List,
        OfBots::Create(new),
        OfBots::Update(changed.clone()),
    ] {
        let (question, what) = host.wants();
        assert_eq!(what, expected);
        let error = what == OfBots::Update(changed.clone());
        host.did("another", "not this", None);
        if error {
            host.ask(Ask::Answer {
                question,
                done: Err("It is not there.".into()),
                meta: None,
            });
            assert_eq!(host.told(), ("It is not there.".into(), true));
            continue;
        }
        host.did(&question, "Made.", Some(json!({"name": "レビュー"})));
        // Once.
        host.did(&question, "Made again.", None);
        let told = host.event("answers", "bot", |event| {
            line(event).filter(|line| line["type"] == "told")
        });
        let result = &told["answer"]["response"]["response"]["mcp_response"]["result"];
        assert_eq!(
            result["content"],
            json!([{"type": "text", "text": "Made."}])
        );
        assert_eq!(result["_meta"], json!({"hako/did": {"name": "レビュー"}}));
        assert_eq!(host.told(), ("Made.".into(), false));
    }
}

/// What the Bot is to hear of its workers comes with it, and apart from it: what the Bots
/// are to do can have anything in it.
#[test]
fn hands_on_what_waits_apart_from_what_came_of_it() {
    let host = Hako::with(
        &[("a", "settings; hears; answers first; stay")],
        &format!("awaits go; calls list_bots '{{}}'; answers ok; {LISTENS}"),
    );
    host.told();
    host.workers(|all| all[0].unread);
    host.write("go", "");
    let (question, _) = host.wants();
    host.did(&question, "a", None);
    let (text, _) = host.told();
    let (own, rest) = text.split_once("\n\n").unwrap();
    assert!(
        own == "a" && rest.starts_with("<worker id=\"w1\""),
        "{text}"
    );
}

/// The user stops the Bot while it waits, or its Claude Code ends, and the next one is
/// not to get the answer.
#[test]
fn drops_what_nobody_waits_for_any_more() {
    let wants = call("y", "create_bot", &json!({"name": "a"}));
    let gives_up = r#"asks_hako c '{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":"y"}}'"#;
    let rest = "touch waits; while read -r line; do echo \"$line\" >>heard; done";
    let host = Hako::with(&[], &format!("say '{wants}'; {gives_up}; {rest}"));
    let (question, _) = host.wants();
    while !host.folder().join("waits").exists() {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    host.did(&question, "late", None);
    host.say("u2", "more");
    assert!(!host.written("heard").contains("late"));

    let host = Hako::with(&[], &format!("say '{wants}'; exit 1"));
    let (question, _) = host.wants();
    host.ended("bot");
    let script = format!("settings; {rest}");
    host.ask(Ask::Start(bot(&host, &script, Vec::new())));
    host.did(&question, "late", None);
    host.say("u2", "more");
    assert!(!host.written("heard").contains("late"));
}

/// The Bot uses it once more on its way out.
#[test]
fn has_nothing_done_once_the_bot_is_to_stop() {
    let host = Hako::new();
    let wants = call("b", "create_bot", &json!({"name": "a"}));
    host.write("call", &format!("{wants}\n"));
    let script = "trap 'cat call; sleep 0.5; exit' TERM; settings; hears; answers ok
        while :; do sleep 0.05; done";
    host.ask(Ask::Start(bot(&host, script, Vec::new())));
    host.say("u1", "go");
    host.line("bot", r#""result":"ok""#);
    host.ask(Ask::Stop);
    host.ended("bot");
    assert!(!host.has_wanted());
}
