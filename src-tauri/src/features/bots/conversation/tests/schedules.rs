//! What the conversation of a Bot shows of what it does at set times.

use hako_runner::reports::{self, OfSchedule as At};
use serde_json::{Value, json};

use super::workers::{answer, called, gave, read, said};
use super::*;

const NAME: &str = "朝の \"まとめ\" > a";
const AT: &str = "2026-12-30T09:00";

fn text(prompt: &str) -> String {
    let of = At {
        name: NAME.into(),
        at: AT.into(),
    };
    reports::of_schedule(&of, prompt)
}

fn line(id: &str, text: &str, more: &Value) -> String {
    let mut line = json!({"type": "user", "uuid": id, "timestamp": "t",
        "origin": {"kind": "task-notification", "subkind": "scheduled-trigger"},
        "message": {"role": "user", "content": text}});
    let more = more.as_object().unwrap().clone();
    line.as_object_mut().unwrap().extend(more);
    line.to_string()
}

fn began(prompt: bool) -> What {
    What::Scheduled {
        name: NAME.into(),
        due: AT.into(),
        output: prompt,
    }
}

#[test]
fn shows_that_the_time_came_the_same_while_it_works_and_after_hako_was_opened_again() {
    let text = text("まとめて\n<b> & </schedule>");
    let mut live = Conversation::default();
    live.tell("1", Some("t".into()), &text);
    live.take(&line("1", &text, &json!({"isReplay": true})));
    live.take(&answer("a"));
    let kept = read(&[line("1", &text, &json!({})), answer("a")]);
    // In the middle of what it was at.
    let queued = json!({"type": "attachment", "uuid": "x", "timestamp": "t", "attachment": {
        "type": "queued_command", "commandMode": "prompt", "source_uuid": "1", "prompt": text,
        "origin": {"kind": "task-notification", "subkind": "scheduled-trigger"},
    }});
    let queued = read(&[queued.to_string(), answer("a")]);
    for conversation in [&live, &kept, &queued] {
        assert_eq!(conversation.items, kept.items);
        assert_eq!(conversation.items.len(), 2);
        assert_eq!(conversation.items[0].what, began(true));
        let prompt = Output::Text("まとめて\n<b> & </schedule>".into());
        assert_eq!(conversation.output("1/0"), Some(&prompt));
        assert!(conversation.has("1/0"));
        // Nobody else tells the user what comes of it.
        assert_eq!(conversation.new_among(1), 1);
    }
}

#[test]
fn shows_what_the_bot_does_with_its_schedules() {
    let did = |id: &str, tool: &str, before: Option<&str>, did: &str| {
        let kept = json!({"name": NAME, "before": before, "did": did, "prompt": "a\nb",
            "when": {"repeat": "daily", "time": "09:00"}});
        let mut gave: Value = serde_json::from_str(&gave(id, "Made.", false)).unwrap();
        gave["mcpMeta"] = json!({"_meta": {hako_runner::META: kept}});
        [
            called(id, tool, &json!({"schedule": "s1"})),
            gave.to_string(),
        ]
    };
    let create = |id: &str| {
        let input = json!({"name": "a", "prompt": "b", "when": {"repeat": "daily", "time": "9"}});
        [
            called(id, "create_schedule", &input),
            gave(id, "9 is not a time.", true),
        ]
    };
    let list = [
        called("l", "list_schedules", &json!({})),
        gave("l", "[]", false),
    ];
    let conversation = read(
        &[
            did("a", "delete_schedule", None, "deleted"),
            did("b", "update_schedule", Some("前"), "changed"),
            create("c"),
            list,
        ]
        .concat(),
    );
    let shown = |before: Option<&str>, did, output| What::Schedule {
        name: NAME.into(),
        before: before.map(String::from),
        did,
        when: "毎日 9:00".into(),
        output,
    };
    let items: Vec<_> = conversation
        .items
        .iter()
        .map(|item| item.what.clone())
        .collect();
    let expected = [
        shown(None, Put::Deleted, false),
        shown(Some("前"), Put::Changed, true),
    ];
    assert_eq!(items, expected);
    assert_eq!(conversation.output("a"), None);
    let prompt = Output::Text("a\nb".into());
    assert_eq!(conversation.output("b"), Some(&prompt));
}

/// The user can say anything, that too.
#[test]
fn is_the_words_of_the_user_when_they_say_the_same() {
    let conversation = read(&[said("1", &text("a"))]);
    assert!(matches!(conversation.items[0].what, What::Said { .. }));
}
