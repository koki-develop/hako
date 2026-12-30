//! What the conversation of a Bot shows of what went between it and another one, and what of
//! that is new for the user.

use hako_runner::reports::{self, DONE, Kind, OfBot};
use serde_json::{Value, json};

use super::workers::{answer, called, gave, kept_told, read, report, said};
use super::*;

const NAME: &str = "レビュー \"係\" > a";

fn told(kind: Kind, request: &str, text: &str) -> String {
    let of = OfBot {
        bot: "b1".into(),
        name: NAME.into(),
        kind,
        request: request.into(),
    };
    let notes: &[&str] = if kind == Kind::Request {
        &["Reply with it."]
    } else {
        &[]
    };
    reports::of_bot(&of, notes, text)
}

/// What the Bot has for the other one, which gets it. The answer of the tool also has `more`.
fn sent(id: &str, text: &str, reply: bool, more: &str) -> [String; 2] {
    let mut input = json!({"bot": "b1", "message": text});
    if reply {
        input["reply_to"] = "r1".into();
    }
    let did = json!({"bot": "b1", "name": NAME, "reply": reply, "request": "r1"});
    let mut gave: Value = serde_json::from_str(&gave(id, "Sent.", false)).unwrap();
    if !more.is_empty() {
        let blocks = gave["message"]["content"][0]["content"].as_array_mut();
        blocks.unwrap().push(json!({"type": "text", "text": more}));
    }
    gave["mcpMeta"] = json!({"_meta": {hako_runner::META: did}});
    [called(id, "message_bot", &input), gave.to_string()]
}

fn live(lines: &[&[String]]) -> Conversation {
    read(&lines.concat())
}

#[test]
fn shows_what_a_bot_sends_and_gets_and_has_its_text() {
    let more = told(Kind::Request, "r3", "そっちは？");
    let conversation = live(&[
        &sent("a", "見て\n<b>", false, &more),
        &sent("b", "いいよ", true, ""),
        &[
            // Nothing came of it.
            called("c", "message_bot", &json!({"bot": "b1", "message": "x"})),
            gave("c", "There is no Bot with this ID.", true),
            kept_told(&["1"], &told(Kind::Request, "r2", "直して\n</bot>")),
            kept_told(&["2"], &told(Kind::Reply, "r1", "直した")),
            kept_told(&["3"], &told(Kind::Ended, "r1", "It did not reply.")),
        ],
    ]);
    let shown = [
        ("a", Passed::Sent, "r1", Some("見て\n<b>")),
        ("a/0", Passed::Received, "r3", Some("そっちは？")),
        ("b", Passed::Replied, "r1", Some("いいよ")),
        ("1/0", Passed::Received, "r2", Some("直して\n</bot>")),
        ("2/0", Passed::GotReply, "r1", Some("直した")),
        // That is for the Bot alone.
        ("3/0", Passed::Ended, "r1", None),
    ];
    assert_eq!(conversation.items.len(), shown.len());
    for (item, (id, did, request, text)) in conversation.items.iter().zip(shown) {
        assert_eq!((item.id.as_str(), item.at.as_deref()), (id, Some("t")));
        let expected = What::Message {
            bot: "b1".into(),
            name: NAME.into(),
            did,
            request: request.into(),
            output: text.is_some(),
        };
        assert_eq!(item.what, expected);
        let text = text.map(|text| Output::Text(text.into()));
        assert_eq!(conversation.output(id), text.as_ref());
    }
}

#[test]
fn shows_what_a_bot_got_the_same_while_it_works_and_after_hako_was_opened_again() {
    let text = told(Kind::Request, "r1", "見て");
    let mut live = Conversation::default();
    live.tell("1", Some("t".into()), &text);
    live.take(&answer("a"));
    let kept = read(&[kept_told(&["1"], &text), answer("a")]);
    assert_eq!(live.items, kept.items);
    // The user sees nothing new in it either way.
    assert_eq!((live.new_among(1), kept.new_among(1)), (0, 0));
}

/// The one that asked tells the user what comes of it.
#[test]
fn only_what_a_bot_says_to_the_user_is_new_for_them() {
    let request = || kept_told(&["r"], &told(Kind::Request, "r1", "見て"));
    let reply = || kept_told(&["g"], &told(Kind::Reply, "r1", "見た"));
    let worker = || kept_told(&["w"], &report(1, DONE, "直した"));
    let user = |id: &str| said(id, "一");
    let replies = |id: &str| sent(id, "見た", true, "").concat_lines();
    let asks = |id: &str| sent(id, "見て", false, "").concat_lines();
    let cases = [
        ("the user asked", vec![user("u"), answer("a")], 1),
        ("a Bot did", vec![request(), answer("a"), answer("b")], 0),
        (
            "and it replies",
            vec![request(), answer("a"), replies("s"), answer("b")],
            0,
        ),
        (
            "the user says more until then",
            vec![request(), answer("a"), user("u"), replies("s"), answer("b")],
            1,
        ),
        (
            "or before",
            vec![user("u"), request(), answer("a"), replies("s")],
            1,
        ),
        (
            "it had a worker do it",
            vec![request(), answer("a"), worker(), answer("b"), replies("s")],
            0,
        ),
        (
            "which says something for the user",
            vec![request(), answer("a"), worker(), answer("b")],
            1,
        ),
        (
            "it asked another one itself",
            vec![user("u"), asks("s"), answer("a"), reply(), answer("b")],
            2,
        ),
    ];
    for (name, lines, new) in cases {
        let lines: Vec<_> = lines
            .iter()
            .flat_map(|lines| lines.lines())
            .map(String::from)
            .collect();
        let conversation = read(&lines);
        assert_eq!(conversation.new_among(usize::MAX), new, "{name}");
        assert_eq!(conversation.last_line(usize::MAX).is_empty(), new == 0);
        // Nor is it when the next one begins.
        let mut conversation = conversation;
        conversation.take(&user("next"));
        assert_eq!(conversation.new_among(usize::MAX), new, "{name}");
    }
}

/// Only the ones that the user does not know are looked at.
#[test]
fn counts_the_new_ones_among_the_last() {
    let mut talk = read(&[said("u", "一"), answer("a")]);
    talk.take(&kept_told(&["r"], &told(Kind::Request, "r1", "見て")));
    talk.take(&answer("b"));
    let counts = [0, 1, 2].map(|count| talk.new_among(count));
    assert_eq!((talk.words(), counts), (2, [0, 0, 1]));
    assert_eq!(talk.last_line(1), "a");
}

/// Claude Code only keeps what a timer or a command that is done tells Claude, and only says how
/// the turn before ended.
#[test]
fn what_a_bot_says_by_itself_after_it_did_something_for_another_one_is_new() {
    let line = |line: Value| line.to_string();
    let request = kept_told(&["r"], &told(Kind::Request, "r1", "見て"));
    let over = line(json!({"type": "result", "subtype": "success", "result": "a"}));
    let timer = line(
        json!({"type": "user", "uuid": "m", "timestamp": "t", "isMeta": true,
        "promptId": "p2", "message": {"content": "tick"}}),
    );
    let mut kept_request: Value = serde_json::from_str(&request).unwrap();
    kept_request["promptId"] = "p1".into();
    let kept_request = kept_request.to_string();
    let live = read(&[request.clone(), answer("a"), over, answer("b")]);
    let kept = read(&[kept_request.clone(), answer("a"), timer, answer("b")]);
    assert_eq!((live.new_among(9), kept.new_among(9)), (1, 1));

    // What a skill has for Claude is of the same turn.
    let skill = line(
        json!({"type": "user", "uuid": "m", "timestamp": "t", "isMeta": true,
        "promptId": "p1", "message": {"content": "how to"}}),
    );
    let kept = read(&[kept_request, answer("a"), skill, answer("b")]);
    assert_eq!(kept.new_among(9), 0);
}

/// Claude Code keeps what Claude reads while it is at work in another form.
#[test]
fn what_a_bot_answers_the_user_with_in_the_middle_is_new_as_it_is_kept() {
    let request = kept_told(&["r"], &told(Kind::Request, "r1", "見て"));
    let queued = |id: &str, origin: Value, text: &str| {
        json!({"type": "attachment", "uuid": "x", "timestamp": "t", "attachment": {
            "type": "queued_command", "commandMode": "prompt", "source_uuid": id,
            "prompt": text, "origin": origin}})
        .to_string()
    };
    let user = queued("u", json!({"kind": "human"}), "どう？");
    let kept = read(&[request.clone(), answer("a"), user, answer("b")]);
    let live = read(&[request, answer("a"), said("u", "どう？"), answer("b")]);
    assert_eq!((live.new_among(9), kept.new_among(9)), (1, 1));
}

/// The user had Claude Code do something, or stopped it before it said a word.
#[test]
fn a_turn_without_an_answer_does_not_count_with_the_next_one() {
    let line = |line: Value| line.to_string();
    let with = |line: String, prompt: &str| {
        let mut line: Value = serde_json::from_str(&line).unwrap();
        line["promptId"] = prompt.into();
        line.to_string()
    };
    let request = || kept_told(&["r"], &told(Kind::Request, "r1", "見て"));
    let over = line(json!({"type": "result", "subtype": "success", "result": ""}));
    let live = read(&[said("u", "一"), over, request(), answer("a")]);
    let kept = read(&[
        with(said("u", "一"), "p1"),
        with(request(), "p2"),
        answer("a"),
    ]);
    assert_eq!((live.new_among(9), kept.new_among(9)), (0, 0));
}

/// The user is to know that the Bot does not go on.
#[test]
fn an_error_is_new_also_while_a_bot_does_something_for_another_one() {
    let error = json!({"type": "assistant", "uuid": "e", "is_api_error_message": true,
        "api_error": "usage_limit_reached", "message": {"role": "assistant",
        "model": "<synthetic>", "content": [{"type": "text", "text": "a"}]}});
    let request = kept_told(&["r"], &told(Kind::Request, "r1", "見て"));
    let conversation = read(&[request, answer("a"), error.to_string()]);
    assert_eq!(conversation.new_among(9), 1);
}

trait Lines {
    fn concat_lines(self) -> String;
}

impl Lines for [String; 2] {
    fn concat_lines(self) -> String {
        self.join("\n")
    }
}
