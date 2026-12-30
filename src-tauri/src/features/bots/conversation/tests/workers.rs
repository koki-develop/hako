//! What the conversation of a Bot shows of its workers.

use hako_runner::messages::{Choice, Worker};
use hako_runner::reports::{self, DONE, FAILED, NOT_ALLOWED, REFUSED};
use serde_json::{Value, json};

use super::*;

/// What the Bot is told of a worker.
pub fn report(number: u64, state: &str, text: &str) -> String {
    let worker = Worker {
        number,
        title: "ログイン \"a\" > b".into(),
        prompt: String::new(),
        folder: "/a".into(),
        works_in: "/a".into(),
        sessions: Vec::new(),
        worked: 0,
        begun: true,
        working: false,
        cut_off: false,
        unread: false,
        stopped: false,
        chosen: Choice::default(),
        ran_with: Choice::default(),
    };
    let notes = ["The user wrote to it: 急いで\nね".into()];
    reports::write(&worker, state, &["/log".into()], &notes, text)
}

pub fn answer(id: &str) -> String {
    let content = json!([{"type": "text", "text": id}]);
    json!({"type": "assistant", "uuid": id, "message": {"content": content}}).to_string()
}

pub fn called(id: &str, name: &str, input: &Value) -> String {
    let name = format!("mcp__hako__{name}");
    let content = json!([{"type": "tool_use", "id": id, "name": name, "input": input}]);
    json!({"type": "assistant", "uuid": format!("{id}-call"), "message": {"content": content}})
        .to_string()
}

pub fn gave(id: &str, text: &str, is_error: bool) -> String {
    let content = json!([{"type": "tool_result", "tool_use_id": id, "is_error": is_error,
        "content": [{"type": "text", "text": text}]}]);
    json!({"type": "user", "uuid": format!("{id}-gave"), "timestamp": "t",
        "message": {"content": content}})
    .to_string()
}

/// What Claude Code keeps of what the Bot was told, and of what waited together with it.
pub fn kept_told(ids: &[&str], text: &str) -> String {
    let (id, merged) = ids.split_last().unwrap();
    json!({"type": "user", "uuid": id, "isMeta": true, "timestamp": "t",
        "origin": {"kind": "unclassified"}, "mergedSendUuids": merged,
        "message": {"role": "user", "content": format!("{NOT_OF_USER}{text}")}})
    .to_string()
}

pub fn said(id: &str, text: &str) -> String {
    json!({"type": "user", "uuid": id, "timestamp": "t", "origin": {"kind": "human"},
        "message": {"content": text}})
    .to_string()
}

fn waited(text: &str) -> String {
    json!({"type": "queue-operation", "operation": "enqueue", "content": text}).to_string()
}

fn trouble(id: &str, error: &str) -> String {
    json!({"type": "assistant", "uuid": id, "is_api_error_message": true, "error": error,
        "message": {"model": "<synthetic>", "content": [{"type": "text", "text": "a"}]}})
    .to_string()
}

pub fn read(lines: &[String]) -> Conversation {
    let mut conversation = Conversation::default();
    for line in lines {
        conversation.take(line);
    }
    conversation
}

fn ids(conversation: &Conversation) -> Vec<(&str, &What)> {
    let items = conversation.items.iter();
    items.map(|item| (item.id.as_str(), &item.what)).collect()
}

#[test]
fn shows_what_the_bot_has_a_worker_do_and_what_comes_of_it() {
    let started = "w2 was started. Its reply comes to you as a message after your turn.";
    let with = |text: &str| format!("{text}\n\n{}", report(1, DONE, "直しました"));
    let task = json!({"title": "a", "folder": "/a", "prompt": "直して"});
    let more = json!({"worker": "w1", "message": "テストも"});
    let one = json!({"worker": "1"});
    let lines = [
        called("a", "start_worker", &task),
        gave("a", started, false),
        // The answer to any of them can have more with it.
        called("b", "start_worker", &task),
        gave("b", &with(started), false),
        called("c", "message_worker", &more),
        gave("c", &with("It reads this now."), false),
        called("d", "stop_worker", &one),
        gave("d", &with("w1 was stopped."), false),
        // Nothing came of these.
        called("e", "start_worker", &task),
        gave(
            "e",
            &format!("w3 did not start.\n\n{}", report(3, FAILED, "no")),
            false,
        ),
        called("f", "start_worker", &task),
        gave("f", "/a: No such file or directory", true),
        called("g", "message_worker", &more),
        gave("g", "w1 was stopped. You have these: none.", true),
        called("h", "stop_worker", &one),
        gave("h", "w1 was stopped. You have these: none.", true),
    ];
    let conversation = read(&lines);
    let shown = [
        ("a", "w2 Started", "直して"),
        ("b", "w2 Started", "直して"),
        ("b/0", "w1 Done", "直しました"),
        ("c", "w1 Messaged", "テストも"),
        ("c/0", "w1 Done", "直しました"),
        ("d", "w1 Finished", ""),
        ("d/0", "w1 Done", "直しました"),
        ("e/0", "w3 Failed", "no"),
    ];
    assert_eq!(words(&conversation.items), shown.map(|(_, words, _)| words));
    for (item, (id, words, text)) in conversation.items.iter().zip(shown) {
        assert_eq!((item.id.as_str(), item.at.as_deref()), (id, Some("t")));
        let output = (!text.is_empty()).then(|| Output::Text(text.into()));
        assert_eq!(conversation.output(id), output.as_ref(), "{words}");
        let What::Worker {
            output: is_there, ..
        } = item.what
        else {
            panic!("{item:?}");
        };
        assert_eq!(is_there, output.is_some(), "{words}");
    }
}

#[test]
fn shows_what_a_bot_is_told_the_same_while_it_works_and_after_hako_was_opened_again() {
    let one = [
        report(1, DONE, "一"),
        report(2, REFUSED, "上限"),
        report(1, NOT_ALLOWED, "rm a"),
    ]
    .join("\n\n");
    let (two, three) = (report(2, DONE, "二"), report(2, DONE, ""));
    let mut live = Conversation::default();
    live.tell("1", Some("t".into()), &one);
    live.take(&answer("a"));
    // Claude Code says it too, when it was in the middle of an answer.
    let echo = json!({"type": "user", "uuid": "2", "isSynthetic": true, "timestamp": "t",
        "origin": {"kind": "unclassified"}, "message": {"content": two}});
    live.take(&echo.to_string());
    assert_eq!(live.tell("2", None, &two), []);
    live.take(&answer("b"));
    let compacted = [
        json!({"type": "system", "subtype": "compact_boundary",
            "compactMetadata": {"trigger": "auto", "duration_ms": 1}}),
        json!({"type": "user", "uuid": "c", "isSynthetic": true, "isCompactSummary": true,
            "message": {"content": "Summary:\na"}}),
    ]
    .map(|line| line.to_string());
    for line in &compacted {
        live.take(line);
    }
    live.tell("3", None, &two);
    live.tell("4", None, &three);

    let absorbed = json!({"type": "attachment", "uuid": "x", "timestamp": "t", "attachment": {
        "type": "queued_command", "commandMode": "prompt", "source_uuid": "2", "prompt": two,
        "origin": {"kind": "unclassified"}}});
    let kept = read(&[
        kept_told(&["1"], &one),
        answer("a"),
        absorbed.to_string(),
        answer("b"),
        compacted[0].clone(),
        compacted[1].clone(),
        waited(&two),
        waited(&three),
        kept_told(&["3", "4"], &format!("{two}\n{three}")),
    ]);
    let shown = [
        ("1/0", "w1 Done"),
        ("1/2", "w1 NotAllowed"),
        ("a", "a"),
        ("2/0", "w2 Done"),
        ("b", "b"),
        ("c", "compacted Some(1)"),
        ("3/0", "w2 Done"),
        ("4/0", "w2 Done"),
    ];
    assert_eq!(words(&kept.items), shown.map(|(_, words)| words));
    assert_eq!(
        kept.items
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        shown.map(|(id, _)| id)
    );
    assert_eq!(ids(&live), ids(&kept));
    assert_eq!(live.outputs, kept.outputs);
    // The user knows what they did not allow.
    assert_eq!(kept.output("1/2"), None);
}

/// Hako shows what the user says at once, and Claude Code gets to what it was told before.
#[test]
fn what_a_bot_is_told_is_above_what_it_reads_after_that() {
    let mut talk = read(&[answer("a")]);
    talk.say("u1", &["一".into()]);
    talk.say("u2", &["二".into()]);
    let changes = talk.tell("1", None, &report(1, DONE, "x"));
    let [Change::Add { before, .. }] = &changes[..] else {
        panic!("{changes:?}");
    };
    assert_eq!(before.as_deref(), Some("u1"));
    talk.take(&said("u1", "一"));
    talk.tell("2", None, &report(2, DONE, "x"));
    talk.take(&said("u2", "二"));
    talk.tell("3", None, &report(3, DONE, "x"));
    // In the middle of an answer it comes with what was said around it.
    for line in [
        said("u3", "三"),
        kept_told(&["4"], &report(4, DONE, "x")),
        said("u4", "四"),
    ] {
        talk.take(&line);
    }
    let shown = [
        "a", "w1 Done", "> 一", "w2 Done", "> 二", "w3 Done", "> 三", "w4 Done", "> 四",
    ];
    assert_eq!(words(&talk.items), shown);
}

#[test]
fn a_worker_changes_nothing_of_what_the_user_can_do_about_a_trouble() {
    for error in ["authentication_failed", "rate_limit", "server_error"] {
        let mut talk = Conversation::default();
        talk.say("u1", &["一".into()]);
        talk.tell("0", None, &report(1, DONE, "x"));
        talk.take(&trouble("e", error));
        let before = talk.trouble().cloned();
        assert!(before.is_some());
        let count = talk.words();
        talk.tell("1", None, &report(1, DONE, "x"));
        talk.tell("2", None, &report(1, FAILED, "x"));
        assert_eq!(talk.trouble(), before.as_ref());
        assert_eq!(talk.unread(), Some(vec!["一".into()]));
        // It is no news either: what the Bot says to it is.
        assert_eq!((talk.words(), talk.last_words()), (count, String::new()));

        // The user signed in, and it is said again.
        talk.say("u2", &["一".into()]);
        let shown = words(&talk.items);
        if error == "authentication_failed" {
            assert_eq!(shown, ["w1 Done", "w1 Done", "w1 Failed", "> 一"]);
        } else {
            assert_eq!(shown.len(), 6);
        }
    }
}

/// What the Bot did itself shows that it read what the user said.
#[test]
fn what_the_bot_did_with_a_worker_is_not_done_again_once_the_user_signed_in() {
    let task = json!({"title": "a", "folder": "/a", "prompt": "直して"});
    let started = "w1 was started. Its reply comes to you as a message after your turn.";
    let mut talk = Conversation::default();
    talk.take(&said("u1", "一"));
    talk.take(&called("a", "start_worker", &task));
    talk.take(&gave("a", started, false));
    talk.take(&trouble("e", "authentication_failed"));
    assert_eq!(talk.unread(), None);
    // It goes on after that, without a word.
    talk.tell("1", None, &report(1, DONE, "x"));
    talk.take(&called("b", "stop_worker", &json!({"worker": "w1"})));
    talk.take(&gave("b", "w1 was stopped.", false));
    assert_eq!(talk.trouble(), None);
    let shown = ["> 一", "w1 Started", "w1 Done", "w1 Finished"];
    assert_eq!(words(&talk.items), shown);
}
