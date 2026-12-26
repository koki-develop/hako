//! What Claude says in a form that Hako does not know. The parts are as Claude Code 2.1.356
//! hands them on.

use serde_json::{Value, json};

use super::*;

fn answer(id: &str, part: &Value) -> String {
    json!({
        "type": "assistant", "uuid": id, "parent_tool_use_id": null,
        "timestamp": "2026-12-26T00:00:00Z",
        "message": {"id": "msg", "model": "claude", "content": [part]},
    })
    .to_string()
}

fn text(id: &str, text: &str) -> String {
    answer(id, &json!({"type": "text", "text": text}))
}

fn chart(id: &str, title: &str) -> String {
    answer(
        id,
        &json!({"type": "chart", "title": title, "data": [1, 2]}),
    )
}

fn said(id: &str) -> String {
    json!({
        "type": "user", "uuid": id, "timestamp": "2026-12-26T00:00:00Z",
        "origin": {"kind": "human"}, "message": {"content": "やあ"},
    })
    .to_string()
}

fn opened<'a>(talk: &'a Conversation, id: &str) -> &'a str {
    match talk.output(id) {
        Some(Output::Text(text)) => text,
        other => panic!("{other:?}"),
    }
}

#[test]
fn shows_a_line_for_what_it_does_not_know() {
    let lines = [
        text("1", "前"),
        chart("2", "a"),
        text("3", "後"),
        // One that it knows, in another form.
        answer("4", &json!({"type": "text", "text": {"value": "b"}})),
        answer("5", &json!({"type": "tool_use", "id": "t", "name": 1})),
        answer("5b", &json!({"type": "text", "value": "d"})),
        answer("5c", &json!({"type": "tool_use", "name": "e"})),
        text("6", "終"),
        json!({"type": "assistant", "uuid": "7", "message": {"content": "c"}}).to_string(),
    ];
    let (talk, page) = followed(lines.iter().map(String::as_str));
    // The two in a row are one.
    assert_eq!(words(&page), ["前", "?", "後", "?", "終", "?"]);
    assert_eq!(talk.items, page);
    let expected = "{\n  \"data\": [1, 2],\n  \"title\": \"a\",\n  \"type\": \"chart\"\n}";
    assert_eq!(opened(&talk, "2"), expected);
    for part in ["\"b\"", "\"t\"", "\"d\"", "\"e\""] {
        assert!(opened(&talk, "4").contains(part), "{part}");
    }
    assert!(opened(&talk, "7").contains("\"c\""));
}

#[test]
fn shows_nothing_for_the_parts_that_are_no_answer() {
    let result = |kind: &str, content: Value| json!({"type": kind, "tool_use_id": "srvtoolu_1", "content": content});
    let ran = |kind: &str| json!({"type": kind, "stdout": "1", "stderr": "", "return_code": 0, "content": []});
    let parts = [
        json!({"type": "thinking", "thinking": "a", "signature": "b"}),
        json!({"type": "redacted_thinking", "data": "a"}),
        json!({"type": "server_tool_use", "id": "srvtoolu_1", "name": "web_search", "input": {"query": "a"}}),
        result("web_search_tool_result", json!([])),
        result(
            "web_fetch_tool_result",
            json!({"type": "web_fetch_tool_result_error", "error_code": "unavailable"}),
        ),
        result(
            "advisor_tool_result",
            json!({"type": "advisor_result", "text": "a"}),
        ),
        result("code_execution_tool_result", ran("code_execution_result")),
        result(
            "bash_code_execution_tool_result",
            ran("bash_code_execution_result"),
        ),
        result(
            "text_editor_code_execution_tool_result",
            json!({"type": "text_editor_code_execution_create_result", "is_file_update": false}),
        ),
        result(
            "tool_search_tool_result",
            json!({"type": "tool_search_tool_search_result", "tool_references": []}),
        ),
        json!({"type": "mcp_tool_use", "id": "a", "name": "b", "server_name": "c", "input": {}}),
        json!({"type": "mcp_tool_result", "tool_use_id": "a", "is_error": false, "content": []}),
        json!({"type": "mcp_tool_listing", "mcp_server_name": "a", "tools": []}),
        json!({"type": "container_upload", "file_id": "a"}),
        json!({"type": "compaction", "content": "a", "encrypted_content": null}),
        json!({"type": "fallback", "from": {"model": "a"}, "to": {"model": "b"}}),
    ];
    for (at, part) in parts.iter().enumerate() {
        let (talk, _) = followed([answer(&at.to_string(), part).as_str()]);
        assert_eq!(words(&talk.items), [""; 0], "{part}");
    }
}

/// Another agent said it, and nothing of that is shown.
#[test]
fn shows_nothing_of_another_agent() {
    for of in [
        json!({"isSidechain": true}),
        json!({"parent_tool_use_id": "toolu_1"}),
    ] {
        for message in [
            json!({"content": [{"type": "chart"}]}),
            json!({"content": {"type": "chart"}}),
            json!(1),
        ] {
            let mut line = of.clone();
            line["type"] = json!("assistant");
            line["uuid"] = json!("1");
            line["message"] = message;
            let (talk, _) = followed([line.to_string().as_str()]);
            assert_eq!(words(&talk.items), [""; 0], "{line}");
        }
    }
}

/// Claude Code has Claude try once more when there is nothing else in the answer.
#[test]
fn has_one_line_for_two_in_a_row() {
    let again = json!({
        "type": "user", "uuid": "again", "isSynthetic": true,
        "message": {"content": [{"type": "text", "text": "[Your previous response had no visible output.]"}]},
    });
    let lines = [
        said("0"),
        chart("1", "一"),
        again.to_string(),
        chart("2", "二"),
        // It comes again.
        chart("1", "一"),
        chart("2", "二"),
        said("3"),
        chart("4", "三"),
    ];
    let (talk, page) = followed(lines.iter().map(String::as_str));
    assert_eq!(words(&page), ["> やあ", "?", "> やあ", "?"]);
    let both = opened(&talk, "1");
    assert_eq!(
        (both.matches('一').count(), both.matches('二').count()),
        (1, 1)
    );
    assert!(opened(&talk, "4").contains('三'));
}

#[test]
fn says_so_in_few_words_when_there_is_nothing_else_in_the_answer() {
    let of = |lines: &[String]| followed(lines.iter().map(String::as_str)).0;
    let before = [said("1"), text("2", "前")];

    let talk = of(&[&before[..], &[said("3"), chart("4", "a")]].concat());
    assert_eq!(talk.words(), 2);
    assert_eq!(talk.last_words(), "対応していない形式の返答です");
    assert_eq!(talk.last_line(1), "対応していない形式の返答です");

    // What can be read says more, on either side of it.
    for answer in [
        [chart("4", "a"), text("5", "後")],
        [text("5", "後"), chart("4", "a")],
    ] {
        let mut talk = of(&[&before[..], &[said("3")], &answer].concat());
        assert_eq!(
            (talk.last_words(), talk.last_line(2)),
            ("後".into(), "後".into())
        );
        // What waits is not answered yet.
        talk.say("6", &["次".into()]);
        assert_eq!(talk.last_words(), "後");
    }
}

/// What came of it before the line shows that it is in another form.
#[test]
fn gives_up_what_was_on_its_way() {
    let piece = json!({
        "type": "stream_event", "uuid": "p", "parent_tool_use_id": null,
        "event": {"type": "content_block_delta", "delta": {"type": "text_delta", "text": "あ"}},
    });
    let part = answer("1", &json!({"type": "text", "text": ["あ"]}));
    let (talk, _) = followed([piece.to_string().as_str(), &part]);
    assert_eq!(
        (talk.writing(), &words(&talk.items)[..]),
        ("", &["?".to_string()][..])
    );
}

#[test]
fn calls_a_tool_of_an_mcp_server_as_its_server_does() {
    for (name, expected) in [
        ("mcp__github__create_issue", "github: create_issue"),
        ("mcp__a-b__c__d", "a-b: c__d"),
        ("Agent", "Agent"),
        ("mcp__a", "mcp__a"),
    ] {
        assert_eq!(tool::title(name), expected);
    }
    let call =
        json!({"type": "tool_use", "id": "t", "name": "mcp__github__create_issue", "input": {}});
    let (talk, _) = followed([answer("1", &call).as_str()]);
    assert_eq!(
        words(&talk.items),
        [r#"Other { name: "github: create_issue" } None"#]
    );
}

/// Claude Code asks for it all at once when it cannot get it in pieces, and says each part
/// in a line of its own, but keeps them in one.
#[test]
fn shows_all_of_an_answer_that_is_kept_in_one_line() {
    let line = |id: &str, parts: &[Value]| {
        json!({
            "type": "assistant", "uuid": id, "timestamp": "2026-12-26T00:00:00Z",
            "message": {"id": "msg", "model": "claude", "content": parts},
        })
        .to_string()
    };
    let text = |text: &str| json!({"type": "text", "text": text});
    let parts = [
        json!({"type": "thinking", "thinking": "a"}),
        text("前"),
        json!({"type": "chart"}),
        json!({"type": "tool_use", "id": "t1", "name": "a", "input": {}}),
        text("後"),
        json!({"type": "tool_use", "id": "t2", "name": "b", "input": {}}),
    ];
    // As the real ones are.
    let kept = "9e295581-7f70-43c7-b062-08843f749106";
    let said: Vec<_> = parts
        .iter()
        .enumerate()
        .map(|(at, part)| {
            line(
                &format!("9e295581-7f70-43c7-b062-{at:012x}"),
                std::slice::from_ref(part),
            )
        })
        .collect();
    let kept_line = line(kept, &parts);
    let (mut talk, page) = followed([kept_line.as_str()]);
    let step = |name: &str| format!("Other {{ name: {name:?} }} None");
    assert_eq!(words(&page), ["前", "?", &step("a"), "後", &step("b")]);

    // They come again when the conversation is opened in the middle of it.
    for line in &said {
        assert_eq!(talk.take(line), []);
    }
    assert_eq!(talk.items, followed(said.iter().map(String::as_str)).1);

    // All of it goes when Claude Code takes it back.
    let next = json!({"type": "assistant", "uuid": "2", "supersedes": [kept],
        "message": {"content": [text("次")]}});
    talk.take(&next.to_string());
    assert_eq!(words(&talk.items), ["次"]);
}

/// Also one that nobody asked for, as when a command is done that was left running.
#[test]
fn tells_two_answers_apart() {
    let done = json!({
        "type": "user", "uuid": "done", "origin": {"kind": "task-notification"},
        "message": {"content": "<task-notification>"},
    })
    .to_string();
    let lines = [said("1"), text("2", "前"), done.clone(), chart("3", "a")];
    let (mut talk, _) = followed(lines.iter().map(String::as_str));
    assert_eq!(talk.last_words(), "対応していない形式の返答です");
    let next = done.replace("\"done\"", "\"done-2\"");
    talk.take(&next);
    talk.take(&chart("4", "b"));
    assert_eq!(words(&talk.items), ["> やあ", "前", "?", "?"]);
    assert_eq!(talk.words(), 3);
    // Nothing is said to this yet.
    talk.take(&text("5", "後"));
    talk.take(&said("6"));
    assert_eq!(talk.last_words(), "後");
}
