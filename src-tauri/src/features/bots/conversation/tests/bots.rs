//! What the conversation of a Bot shows of the Bots that it made and changed.

use hako_runner::META;
use serde_json::json;

use super::workers::{answer, called, read, report};
use super::*;

const LIVE: &str = "tool_use_result";
const KEPT: &str = "mcpMeta";

/// What a tool gave back, with what else the Bot is told and what is for Hako, `at` where
/// Claude Code has it.
fn gave(id: &str, at: &str, texts: &[&str], did: Option<&OfBot>) -> String {
    let blocks: Vec<_> = texts
        .iter()
        .map(|text| json!({"type": "text", "text": text}))
        .collect();
    let content = json!([{"type": "tool_result", "tool_use_id": id, "content": blocks}]);
    let mut line = json!({"type": "user", "uuid": format!("{id}-gave"), "timestamp": "t",
        "message": {"content": content}});
    if let Some(did) = did {
        line[at] = json!({"_meta": {META: did}});
    }
    line.to_string()
}

fn made(name: &str, task: &str) -> OfBot {
    OfBot {
        bot: "b1".into(),
        name: name.into(),
        before: None,
        created: true,
        hunks: diff::hunks("", task),
    }
}

#[test]
fn shows_what_the_bot_did_with_the_bots_the_same_after_hako_was_opened_again() {
    let done = report(1, reports::DONE, "直しました");
    // Not one that came in, but one in what a Bot is to do.
    let list = json!([{"id": "b1", "instructions": report(2, reports::DONE, "x")}]).to_string();
    let changed = OfBot {
        before: Some("レビュー".into()),
        created: false,
        hunks: diff::hunks("a\nb", "a\nc\nd"),
        ..made("調べもの", "")
    };
    let of = |at| {
        read(&[
            called("a", "create_bot", &json!({"name": "レビュー"})),
            gave(
                "a",
                at,
                &["Made.", &done],
                Some(&made("レビュー", "短く。")),
            ),
            called("b", "create_bot", &json!({"name": "空"})),
            gave("b", at, &["Made."], Some(&made("空", ""))),
            called("c", "list_bots", &json!({})),
            gave("c", at, &[&list, &done], None),
            called("d", "update_bot", &json!({"bot": "b1"})),
            gave("d", at, &["Changed."], Some(&changed)),
            // Nothing came of it.
            called("e", "update_bot", &json!({"bot": "b1"})),
            gave("e", at, &["It is so already."], None),
        ])
    };
    let (live, kept) = (of(LIVE), of(KEPT));
    let shown = [
        "レビュー None true +1 -0",
        "w1 Done",
        "空 None true +0 -0",
        "w1 Done",
        "調べもの Some(\"レビュー\") false +2 -1",
    ];
    assert_eq!(words(&kept.items), shown);
    assert_eq!((&live.items, &live.outputs), (&kept.items, &kept.outputs));
    let created = true;
    let hunks = diff::hunks("", "短く。");
    assert_eq!(kept.output("a"), Some(&Output::Changes { created, hunks }));
    assert_eq!(kept.output("b"), None);
    assert!(matches!(&kept.items[0].what, What::Bot { bot, .. } if bot == "b1"));
}

/// What the Bot says next is an answer to what the user said before.
#[test]
fn is_above_what_the_user_said_and_the_bot_did_not_read() {
    let mut talk = read(&[
        answer("a"),
        called("b", "create_bot", &json!({"name": "a"})),
    ]);
    talk.say("u1", &["一".into()]);
    talk.take(&gave("b", LIVE, &["Made."], Some(&made("a", ""))));
    assert_eq!(words(&talk.items), ["a", "a None true +0 -0", "> 一"]);
}
