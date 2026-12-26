//! What Claude Code 2.1.356 keeps when a hook of the user stops it.

use serde_json::{Value, json};

use super::workers::answer;
use super::*;
use crate::testing::Folder;

fn said(id: &str, text: &str, origin: &str) -> String {
    json!({"type": "user", "uuid": id, "origin": {"kind": origin}, "message": {"content": text}})
        .to_string()
}

/// A hook that runs at a tool, or at the end of what Claude does, stopped it.
fn stopped(id: &str, event: &str, why: &Value) -> String {
    let said = json!({"type": "hook_stopped_continuation", "hookEvent": event, "message": why});
    json!({"type": "attachment", "uuid": id, "timestamp": "t", "attachment": said}).to_string()
}

/// A hook that runs at what the user says had Claude not answer.
fn unanswered(id: &str, why: &str) -> [String; 2] {
    let text = format!("Operation stopped by hook: {why}");
    let told = json!({"type": "user", "uuid": format!("{id}-told"), "isMeta": true,
        "origin": {"kind": "unclassified"}, "message": {"content": text}});
    let notice = json!({"type": "system", "subtype": "informational", "uuid": id,
        "timestamp": "t", "content": text, "preventContinuation": true});
    [told.to_string(), notice.to_string()]
}

/// The IDs with why it stopped, or nothing.
fn stops(talk: &Conversation) -> Vec<(&str, Option<&str>)> {
    let items = talk.items.iter();
    items
        .map(|item| match &item.what {
            What::Trouble(trouble) => {
                assert_eq!(trouble.short, "処理が停止しました。");
                (item.id.as_str(), Some(trouble.why.as_deref().unwrap_or("")))
            }
            _ => (item.id.as_str(), None),
        })
        .collect()
}

#[test]
fn says_that_a_hook_stopped_it_once_the_answer_is_over() {
    let file = [
        said("a", "やあ", "human"),
        answer("b"),
        stopped("c", "PostToolUse", &"だめ\n".into()),
        stopped("d", "PostToolBatch", &"ほかも".into()),
        stopped("e", "PostToolUse", &"だめ".into()),
        // Tools that ran together say what came of them later.
        answer("f"),
        said("g", "次", "human"),
        stopped("h", "Stop", &"おわり".into()),
        said("i", "次", "human"),
        stopped("j", "PreToolUse", &Value::Null),
        stopped("k", "PreToolUse", &"だめ".into()),
    ];
    for of_worker in [false, true] {
        let talk = kept_as(&file, of_worker);
        let expected = [
            ("a", None),
            ("b", None),
            ("f", None),
            ("c", Some("だめ\nほかも")),
            ("g", None),
            ("i", None),
            ("k", Some("だめ")),
        ];
        assert_eq!(stops(&talk), expected);
        // The one of the last answer is asked for, by one that does not have it.
        let mut here = read_all(&file[..2]);
        let halt = talk.last_halt(&here).unwrap();
        assert_eq!(halt.id, "k");
        assert_eq!(here.have(halt).len(), 1);
        assert_eq!(talk.last_halt(&here).map(|halt| halt.id), Some("c".into()));
    }
}

fn kept_as(lines: &[String], of_worker: bool) -> Conversation {
    let folder = Folder::new();
    let file = folder.join("a.jsonl");
    std::fs::write(&file, lines.join("\n")).unwrap();
    Conversation::kept(&[Some(file)], (!of_worker).then_some(Path::new("/bot"))).unwrap()
}

fn read_all(lines: &[String]) -> Conversation {
    let mut talk = Conversation::default();
    for line in lines {
        talk.take(line);
    }
    talk
}

#[test]
fn says_that_a_hook_had_claude_not_answer() {
    let mut file = vec![said("a", "やあ", "human")];
    file.extend(unanswered("b", "だめ"));
    // A command goes back to the box to write in, and is not kept as said.
    let [_, command] = unanswered("c", "/x");
    let mut blocked: Value = serde_json::from_str(&command).unwrap();
    blocked["uuid"] = "d".into();
    blocked["content"] = "UserPromptSubmit operation blocked by hook:\nだめ".into();
    file.push(blocked.to_string());
    for of_worker in [false, true] {
        let talk = kept_as(&file, of_worker);
        assert_eq!(stops(&talk), [("a", None), ("b", Some("だめ"))]);
    }
    let talk = kept_as(&[command], false);
    assert_eq!(stops(&talk), []);
}

/// The notice comes as Claude Code says it, and with the same ID when it is kept.
#[test]
fn says_it_once_when_it_is_read_again() {
    let mut talk = read_all(&[said("a", "やあ", "human")]);
    let why = ["だめ".to_string()];
    assert_eq!(talk.halt("b".into(), None, &why).len(), 1);
    assert_eq!(talk.halt("b".into(), None, &why).len(), 0);
}

#[test]
fn puts_what_was_kept_from_claude_where_it_happened() {
    let at = |line: String, at: &str| {
        let mut line: Value = serde_json::from_str(&line).unwrap();
        line["timestamp"] = at.into();
        line.to_string()
    };
    let mut talk = read_all(&[
        at(said("a", "やあ", "human"), "2026-12-26T00:00:01Z"),
        at(said("b", "次", "human"), "2026-12-26T00:00:03Z"),
    ]);
    let mut held = Held {
        id: "n".into(),
        at: Some("2026-12-26T00:00:02Z".into()),
        whys: vec!["x".into()],
        told: vec![("t".into(), "頼む".into())],
    };
    talk.hold(&held);
    assert_eq!(words(&talk.items)[..2], ["> やあ", ">> 頼む"]);
    assert_eq!(talk.items[2].id, "n");
    // It is there already.
    assert!(talk.hold(&held).is_empty());
    held.id = "m".into();
    held.at = Some("2026-12-26T00:00:04Z".into());
    held.told.clear();
    talk.hold(&held);
    assert_eq!(talk.items.last().unwrap().id, "m");
}
