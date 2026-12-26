//! What a hook of the user keeps from Claude, and where a hook stops it.

use serde_json::json;

use super::*;

/// The Bot runs, and is open.
fn running() -> (Outside, Hear) {
    let hako = ready(&["s"]);
    hako.log("s", "");
    hako.open();
    hako.start();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    hako.state(&hear, "idle", "s");
    hako.all_told();
    (hako, hear)
}

/// Claude Code says that a hook kept something from Claude for this reason.
pub fn blocks(why: &str) -> String {
    let content = format!("UserPromptSubmit operation blocked by hook:\n{why}");
    json!({
        "type": "system", "subtype": "informational", "uuid": format!("n-{why}"),
        "timestamp": "2026-12-26T00:00:02Z", "content": content,
        "prompt_submit_outcome": {"kind": "blocked_by_hook", "prompt_kept": false, "reason": why},
        "prompt_hook_notice": {"kind": "blocked", "reason_at": 44},
    })
    .to_string()
}

/// What was to be read next is over, without a word of Claude.
pub fn over(said: &[&str]) -> String {
    json!({"type": "result", "is_error": false, "num_turns": 0, "result": "blocked",
        "user_message_uuids": said})
    .to_string()
}

impl Outside {
    /// What was told and asked before does not matter.
    fn all_told(&self) {
        drop(self.talks.lock());
        while self.told.try_recv().is_ok() {}
        while self.asked.try_recv().is_ok() {}
        self.notices();
    }

    /// The user says these, and a hook keeps them from Claude.
    fn says_in_vain(&self, hear: &Hear, texts: &[&str], why: &str) {
        let said: Vec<_> = texts
            .iter()
            .map(|text| {
                assert!(self.say(text));
                self.sent().0
            })
            .collect();
        self.state(hear, "running", "s");
        for id in &said {
            self.line(hear, &began(id));
        }
        self.line(hear, &blocks(why));
        self.line(
            hear,
            &over(&said.iter().map(String::as_str).collect::<Vec<_>>()),
        );
        self.state(hear, "idle", "s");
    }

    fn held(&self) -> Option<Vec<String>> {
        self.talks.lock().talks[&self.bot.id].whys()
    }

    /// What is to be in the box to write in again, and up to which number.
    fn back(&self) -> Option<(u64, String)> {
        let returned = self.talks.returned().remove(&self.bot.id)?;
        let texts = returned.iter().map(|each| said::text(&each.parts));
        let number = returned.last()?.number;
        Some((number, texts.collect::<Vec<_>>().join("\n")))
    }

    fn row_now(&self) -> Row {
        self.talks.rows().unwrap().remove(0)
    }

    fn items(&self) -> Vec<Item> {
        let all = self.talks.lock();
        let conversation = all.talks[&self.bot.id].conversation.as_ref();
        conversation.unwrap().items(None, PAGE).to_vec()
    }
}

#[test]
fn gives_back_what_a_hook_kept_from_claude_and_says_why() {
    let (hako, hear) = running();
    hako.says_in_vain(&hear, &["a", "b"], "だめ");
    let (number, text) = hako.back().unwrap();
    assert_eq!(text, "a\nb");
    assert_eq!(hako.held(), Some(vec!["だめ".into()]));
    assert_eq!(hako.items(), []);
    while hako.told() != Told::Held(hako.held()) {}
    // A conversation that opens says so too.
    hako.open();
    let held = loop {
        if let Told::Opened { held, .. } = hako.told() {
            break held;
        }
    };
    assert_eq!(held, hako.held());

    // Why the last ones came back.
    hako.says_in_vain(&hear, &["c"], "ほか");
    assert_eq!(hako.held().unwrap(), ["ほか"]);
    assert_eq!(hako.row_now().says, "送信できませんでした。");

    // What comes back is not in the box yet, so that is no reason to say no more.
    hako.talks.is_empty(&hako.bot.id);
    assert!(hako.held().is_some());
    let back = vec!["a\nb".into()];
    hako.talks.write_draft(&hako.bot.id, back, Some(number + 1));
    hako.talks.is_empty(&hako.bot.id);
    assert_eq!(hako.held(), None);

    hako.says_in_vain(&hear, &["e"], "だめ");
    assert!(hako.held().is_some() && hako.say("f"));
    assert_eq!(hako.held(), None);
}

/// Claude goes on with what else it was told in the middle of an answer.
#[test]
fn gives_back_what_a_hook_kept_in_the_middle_of_an_answer() {
    let (hako, hear) = running();
    hako.talks.in_front(true);
    let said = ["a", "b", "c", "d"].map(|text| {
        hako.say(text);
        hako.sent().0
    });
    hako.state(&hear, "running", "s");
    hako.line(&hear, &began(&said[0]));
    hako.line(&hear, &began(&said[1]));
    hako.line(&hear, &began(&said[1]).replace("started", "completed"));
    hako.line(&hear, &blocks("だめ"));
    assert_eq!(hako.back(), None);
    hako.line(&hear, &began(&said[2]));
    hako.line(&hear, &answer("x", "はい"));
    assert_eq!(hako.back().unwrap().1, "b");
    assert_eq!(texts(&hako.items()), ["a", "c", "はい"]);
    // It is at work, and the user sees why below that.
    assert_eq!(hako.row_now().says, "はい");
    // It gets to the last one after the answer, and the user has yet to say something else.
    hako.line(&hear, &began(&said[3]));
    hako.line(&hear, &blocks("だめ"));
    hako.line(&hear, &blocks("ほか"));
    hako.line(&hear, &over(&[&said[3]]));
    assert_eq!(hako.back().unwrap().1, "b\nd");
    assert_eq!(hako.held().unwrap(), ["だめ", "ほか"]);
}

/// Before Claude has a word to say to it.
#[test]
fn gives_back_what_a_hook_kept_also_when_the_answer_or_claude_code_ends_then() {
    let aborted = r#"{"type":"result","is_error":true,"num_turns":3,"terminal_reason":"aborted_streaming","queued_turn_count":1}"#;
    let ends: [fn(&Outside, &Hear, &str); 2] = [
        |hako, hear, aborted| hako.line(hear, aborted),
        |hako, hear, _| hako.happens(hear, ENDED),
    ];
    for end in ends {
        let (hako, hear) = running();
        let said = ["a", "b"].map(|text| {
            hako.say(text);
            hako.sent().0
        });
        hako.state(&hear, "running", "s");
        hako.line(&hear, &began(&said[0]));
        hako.line(&hear, &began(&said[1]));
        hako.line(&hear, &began(&said[1]).replace("started", "completed"));
        hako.line(&hear, &blocks("だめ"));
        end(&hako, &hear, aborted);
        assert_eq!(hako.back().unwrap().1, "b");
        assert_eq!(hako.held().unwrap(), ["だめ"]);
        assert_eq!(texts(&hako.items()), ["a"]);
    }
}

#[test]
fn gives_back_what_a_hook_kept_when_claude_code_ends_before_it_says_what_that_was() {
    let (hako, hear) = running();
    hako.say("a");
    let (said, _) = hako.sent();
    hako.state(&hear, "running", "s");
    hako.line(&hear, &began(&said));
    hako.line(&hear, &blocks("だめ"));
    hako.happens(&hear, ENDED);
    assert_eq!(hako.back().unwrap().1, "a");
    assert_eq!(hako.items(), []);
}

/// Claude Code left a command running, and Claude was to hear that it is done.
#[test]
fn says_in_the_conversation_that_a_hook_kept_what_nobody_said() {
    let (hako, hear) = running();
    hako.state(&hear, "running", "s");
    hako.line(&hear, &blocks("だめ"));
    hako.line(&hear, &over(&[]));
    hako.state(&hear, "idle", "s");
    assert_eq!((hako.back(), hako.held()), (None, None));
    let items = hako.items();
    let [
        Item {
            what: Shown::Trouble(trouble),
            ..
        },
    ] = &items[..]
    else {
        panic!("{items:?}");
    };
    assert_eq!(trouble.why.as_deref(), Some("だめ"));
    assert_eq!(hako.row_now().says, "ブロックされました。");
}

#[test]
fn is_new_until_the_user_saw_what_a_hook_kept() {
    let (hako, hear) = running();
    hako.talks.in_front(false);
    hako.says_in_vain(&hear, &["a"], "だめ");
    assert!(hako.row_now().unread && hako.talks.is_any_busy());
    assert_eq!(hako.notices(), ["送信できませんでした。"]);
    // It is gone once Hako ends.
    assert!(!hako.bots.all().unwrap().unwrap()[0].unread);
    // Another one.
    hako.says_in_vain(&hear, &["b"], "だめ");
    assert_eq!(hako.notices(), ["送信できませんでした。"]);

    hako.talks.in_front(true);
    let row = hako.row_now();
    assert!(!row.unread && !hako.talks.is_any_busy());
    assert_eq!(row.says, "送信できませんでした。");
    // It is not new again.
    hako.talks.close();
    assert!(!hako.row_now().unread);
}

/// Claude Code keeps why by the time that the answer ends, and does not say it.
#[test]
fn says_that_a_hook_stopped_an_answer() {
    let (hako, hear) = running();
    let halted = r#"{"type":"result","is_error":false,"num_turns":1,"session_id":"s","terminal_reason":"hook_stopped"}"#;
    let whys = || {
        let items = hako.items().into_iter();
        let whys = items.filter_map(|item| match item.what {
            Shown::Trouble(trouble) => Some((trouble.short, trouble.why)),
            _ => None,
        });
        whys.collect::<Vec<_>>()
    };
    let user = |id: &str| {
        format!(
            r#"{{"type":"user","uuid":"{id}","origin":{{"kind":"human"}},"message":{{"content":"{id}"}}}}"#
        )
    };
    let hook = |id: &str| {
        format!(
            r#"{{"type":"attachment","uuid":"{id}","attachment":{{"type":"hook_stopped_continuation","hookEvent":"PostToolUse","message":"{id}"}}}}"#
        )
    };
    let mut kept = vec![user("a"), hook("b")];
    hako.state(&hear, "running", "s");
    hako.log("s", &kept.join("\n"));
    hako.line(&hear, halted);
    hako.state(&hear, "idle", "s");
    let short = "処理が停止しました。";
    assert_eq!(whys(), [(short, Some("b".into()))]);
    assert_eq!(hako.row_now().says, short);

    kept.extend([user("c"), hook("d")]);
    hako.log("s", &kept.join("\n"));
    hako.line(&hear, halted);
    assert_eq!(whys()[1..], [(short, Some("d".into()))]);
    // It keeps none.
    hako.line(&hear, halted);
    assert_eq!(whys()[2..], [(short, None)]);
}
