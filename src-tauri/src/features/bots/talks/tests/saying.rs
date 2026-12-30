//! What becomes of what the user says, writes and attaches.

use super::*;

#[test]
fn gives_claude_code_an_image_that_the_user_attached() {
    let (go, wait) = channel::<()>();
    let wait = Mutex::new(wait);
    let hako = outside_that(&[], move |_| {
        let _ = wait.lock().unwrap().recv();
        Ok(Got::at("/claude"))
    });
    hako.open();
    let png = crate::features::bots::picture::testing::png(30, 20);
    let found = |path: Option<&str>, image: &[u8]| Found {
        path: path.map(String::from),
        image: Some(image.to_owned()),
    };
    let attach = |found| hako.talks.attach(found).unwrap();
    assert_eq!(attach(Found::default()), None);
    let file = Part::File(said::File {
        path: "/a.png".into(),
    });
    assert_eq!(attach(found(Some("/a.png"), b"plain")), Some(file));
    let Some(Part::Image(image)) = attach(found(Some("/a.png"), &png)) else {
        panic!();
    };
    assert_eq!((image.width, image.height), (30, 20));
    assert_eq!(hako.talks.picture(&image.id), Some(("image/png", png)));

    let parts = ["これ ".into(), Part::Image(image)];
    assert!(hako.talks.say(&hako.bot.id, &parts, false).unwrap());
    // It goes back to the user, who says it again.
    hako.talks.stop(&hako.bot.id).unwrap();
    assert_eq!(hako.talks.returned()[&hako.bot.id][0].parts, parts);
    assert!(hako.talks.say(&hako.bot.id, &parts, false).unwrap());
    drop(go);
    hako.start();
    let Ask::Send { line } = hako.asked() else {
        panic!();
    };
    let line: serde_json::Value = serde_json::from_str(&line).unwrap();
    let content = &line["message"]["content"];
    assert_eq!(content[0]["text"], "これ [画像: \"/a.png\"]");
    assert_eq!(content[1]["source"]["media_type"], "image/png");
    let all = hako.talks.lock();
    let items = all.talks[&hako.bot.id].conversation.as_ref().unwrap();
    let said = &items.items(None, 1)[0].what;
    assert!(matches!(said, Shown::Said { parts: said } if *said == parts));
}

#[test]
fn keeps_a_file_that_is_nowhere_with_the_bot() {
    let hako = ready(&[]);
    for (name, kept) in [
        ("見積.pdf", "見積.pdf"),
        ("../a b", "a b"),
        ("..", "attached"),
    ] {
        // A worker has no folder of its own.
        let worker = format!("{}/1", hako.bot.id);
        let part = hako.talks.keep_file(&worker, name, b"a").unwrap();
        let Part::File(said::File { path }) = part else {
            panic!();
        };
        assert_eq!(fs::read(&path).unwrap(), b"a");
        let path = Path::new(&path);
        let folder = hako.talks.0.bots.folder(&hako.bot.id);
        assert!(path.starts_with(folder.join(ATTACHED)));
        assert_eq!(path.file_name().unwrap(), kept);
    }
    for gone in ["gone", ".."] {
        assert!(hako.talks.keep_file(gone, "a", b"a").is_err());
    }
}

#[test]
fn says_what_the_user_says_and_shows_what_comes_of_it() {
    let hako = ready(&[]);
    hako.open();
    let empty = |state| Told::Opened {
        title: None,
        items: vec![],
        writing: String::new(),
        compacting: None,
        state,
        queue: vec![],
        held: None,
        runs: Box::default(),
        asking: vec![],
        known: vec![],
        awaits: vec![],
    };
    assert_eq!(hako.told(), empty(State::Idle));
    assert_eq!(hako.told(), Told::Now(State::Preparing));
    assert_eq!(hako.told(), Told::Now(State::Idle));
    let start = hako.start();
    let Session::New(session) = &start.session else {
        panic!("{start:?}");
    };
    assert_eq!(start.folder, hako.folder.join("bots").join(&hako.bot.id));
    assert_eq!(start.path, "/opt/tools:/bin");
    assert_eq!(start.keep.unwrap().logs, hako.logs);
    let hear = hako.hears.recv().unwrap();
    // Nothing was said in it yet.
    hako.state(&hear, "idle", session);
    assert!(matches!(hako.asks(), Ask::Forget { .. }));
    assert_eq!(hako.sessions(), [""; 0]);

    assert!(hako.say("やあ"));
    assert!(matches!(hako.told(), Told::Changed(changes) if changes.len() == 1));
    assert_eq!(hako.told(), Told::Now(State::Working));
    let (said, text) = hako.sent();
    assert_eq!(text, "やあ");
    // The next Hako goes on with it.
    assert!(hako.talks.is_any_at_work() && !hako.talks.is_any_busy());
    hako.state(&hear, "running", session);
    assert_eq!(&hako.sessions(), std::slice::from_ref(session));
    hako.line(
        &hear,
        &format!(r#"{{"type":"user","uuid":"{said}","isReplay":true,"timestamp":"2026-12-24T00:00:00Z","origin":{{"kind":"human"}},"message":{{"content":"やあ"}}}}"#),
    );
    assert!(matches!(hako.told(), Told::Changed(_)));
    hako.line(
        &hear,
        r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"こん"}}}"#,
    );
    assert_eq!(
        hako.told(),
        Told::Changed(vec![Change::Writes("こん".into())])
    );

    // The window was closed, and is opened again.
    hako.open();
    let Told::Opened {
        items,
        writing,
        state,
        ..
    } = hako.told()
    else {
        panic!();
    };
    assert_eq!((texts(&items), writing.as_str()), (vec!["やあ"], "こん"));
    assert_eq!(state, State::Working);

    hako.line(&hear, &answer("2", "こんにちは"));
    assert!(matches!(hako.told(), Told::Changed(changes) if changes.len() == 2));
    assert!(hako.asked.try_recv().is_err());
    hako.state(&hear, "idle", session);
    assert_eq!(hako.told(), Told::Now(State::Idle));
    assert!(!hako.talks.is_any_at_work());
    assert!(matches!(hako.asks(), Ask::Forget { .. }));
    assert_eq!(texts(&hako.talks.earlier(&hako.bot.id, "2")), ["やあ"]);
}

#[test]
fn says_it_again_to_the_next_one_when_one_ends_before_it_gets_to_it() {
    let hako = ready(&[]);
    hako.open();
    hako.start();
    let hear = hako.hears.recv().unwrap();
    hako.say("読んだ");
    let (read, _) = hako.sent();
    hako.line(
        &hear,
        &format!(r#"{{"type":"command_lifecycle","command_uuid":"{read}","state":"started"}}"#),
    );
    hako.happens(&hear, ENDED);
    assert!(!hako.talks.is_any_busy());

    hako.say("まだ");
    hako.start();
    assert_eq!(hako.sent().1, "まだ");
    hear(Said::Over(hako_runner::Over::UnknownMessage));
    while !matches!(hako.told(), Told::Now(State::Failed(why)) if why.is_in_the_middle()) {}

    // With a Hako Bots of its own. What the last one still says is nothing.
    hako.say("次");
    hako.start();
    assert_eq!([hako.sent().1, hako.sent().1], ["まだ", "次"]);
    let next = hako.hears.recv().unwrap();
    hako.happens(&hear, ENDED);
    while hako.told() != Told::Now(State::Working) {}
    let settings = vec![hako_runner::messages::Unread {
        file: "settings.json".into(),
        path: "a".into(),
        message: "b".into(),
    }];
    let why = NotStarted::Settings(settings.clone());
    hako.happens(&next, Event::NotStarted(why));
    let failed = State::Failed(Trouble::settings(settings, Path::new("/")));
    assert_eq!(hako.told(), Told::Now(failed));
}

#[test]
fn a_text_is_in_the_queue_until_the_bot_reads_it() {
    let hako = ready(&[]);
    let (hear, _) = busy(&hako, &["やあ"]);
    assert!(hako.say("もう一つ"));
    assert_eq!(in_queue(&hako.told()), ["もう一つ"]);
    let (id, _) = hako.sent();
    hako.open();
    assert!(matches!(hako.told(), Told::Opened { queue, .. } if queue.len() == 1));

    // It is idle for a moment before it reads it, and that is not the end.
    hako.state(&hear, "idle", "s");
    assert!(
        hako.told
            .try_iter()
            .all(|told| matches!(told, Told::Row(row) if row.at_work))
    );
    hako.line(&hear, &began(&id));
    let Told::Changed(changes) = hako.told() else {
        panic!();
    };
    assert!(matches!(&changes[..], [Change::Add { item, .. }] if item.id == id));
    assert_eq!(in_queue(&hako.told()), [""; 0]);
    assert_eq!(hako.told(), Told::Now(State::Idle));
}

#[test]
fn a_stop_gives_the_user_back_what_is_in_the_queue() {
    let hako = ready(&[]);
    let (hear, ids) = busy(&hako, &["やあ", "一", "二"]);
    hako.talks.close();
    hako.talks.stop(&hako.bot.id).unwrap();
    let (request, what) = hako.control();
    assert_eq!(what["subtype"], "interrupt");
    for id in &ids[1..] {
        hako.line(
            &hear,
            &format!(r#"{{"type":"command_lifecycle","command_uuid":"{id}","state":"cancelled"}}"#),
        );
    }
    assert_eq!(hako.queue(), ["一", "二"]);
    hako.answers(&hear, &request, &json!({"cancelled": ids[1..]}));
    assert_eq!(hako.queue(), [""; 0]);

    // Also when no window is there. It is kept until a page took it.
    let returned = Returned {
        number: 1,
        parts: vec!["一\n二".into()],
    };
    assert_eq!(hako.told(), Told::Returned(returned.clone()));
    assert_eq!(hako.talks.returned()[&hako.bot.id], [returned]);
    hako.talks.write_draft(&hako.bot.id, vec![], Some(1));
    assert!(hako.talks.returned().is_empty());
    hako.state(&hear, "idle", "s");
    assert!(!hako.talks.is_any_busy());

    // There is nothing to stop.
    hako.talks.stop(&hako.bot.id).unwrap();
    assert!(hako.say("次"));
    assert_eq!(hako.sent().1, "次");
}

#[test]
fn what_the_bot_was_stopped_before_it_read_leaves_the_conversation() {
    let hako = ready(&[]);
    let (hear, _) = busy(&hako, &["前"]);
    // It made way for the next one, which it began with then.
    hako.say("やあ");
    let ids = [hako.sent().0];
    hako.line(
        &hear,
        r#"{"type":"result","terminal_reason":"aborted_tools","num_turns":2,"queued_turn_count":1}"#,
    );
    hako.line(&hear, &began(&ids[0]));
    while hako.told.try_recv().is_ok() {}
    hako.talks.stop(&hako.bot.id).unwrap();
    let (request, _) = hako.control();
    hako.answers(&hear, &request, &json!({"cancelled": []}));
    hako.line(
        &hear,
        r#"{"type":"result","is_error":true,"terminal_reason":"aborted_streaming","num_turns":0}"#,
    );
    let gone = Change::Remove(ids[0].clone());
    assert_eq!(hako.told(), Told::Changed(vec![gone]));
    assert!(matches!(hako.told(), Told::Returned(back) if back.parts == ["やあ".into()]));
}

#[test]
fn has_the_queue_read_now_and_gives_one_of_it_back() {
    let hako = ready(&[]);
    let (hear, ids) = busy(&hako, &["やあ", "一", "二"]);
    hako.talks.take_out(&hako.bot.id, &ids[1], true).unwrap();
    let (request, what) = hako.control();
    assert_eq!(what["message_uuid"], json!(ids[1]));
    hako.answers(&hear, &request, &json!({"cancelled": true}));
    assert_eq!(in_queue(&hako.told()), ["二"]);
    assert!(matches!(hako.told(), Told::Returned(back) if back.parts == ["一".into()]));

    hako.talks.read_now(&hako.bot.id).unwrap();
    let (_, what) = hako.control();
    assert_eq!(what, json!({"subtype": "interrupt", "send_now": true}));
    assert_eq!(hako.queue(), ["二"]);
}

/// Opening the Bot, or Hako Bots coming back, sends nothing by itself.
#[test]
fn the_queue_stays_when_claude_code_ends_and_is_sent_once_the_user_says_so() {
    let hako = ready(&[]);
    let (hear, _) = busy(&hako, &["やあ", "一", "二"]);
    hako.happens(&hear, cut_off());
    assert_eq!(hako.told(), Told::Now(broke_off()));
    // It is there after an update too.
    assert!(!hako.talks.is_any_busy());
    hako.open();
    assert!(matches!(hako.told(), Told::Opened { state, .. } if state == broke_off()));
    assert_eq!(hako.queue(), ["一", "二"]);
    assert!(!hako.talks.rows().unwrap()[0].at_work);

    hako.talks.read_now(&hako.bot.id).unwrap();
    hako.start();
    assert_eq!([hako.sent().1, hako.sent().1], ["一", "二"]);
    while hako.told() != Told::Now(State::Working) {}

    hako.happens(&hear, ENDED);
    assert!(hako.say("三"));
    hako.start();
    let sent = [hako.sent().1, hako.sent().1, hako.sent().1];
    assert_eq!(sent, ["一", "二", "三"]);

    // Claude Code is not asked for what it does not have.
    hako.happens(&hear, cut_off());
    hako.open();
    let queue = hako.talks.lock().talks[&hako.bot.id]
        .waiting
        .queue()
        .to_vec();
    for (text, back) in [(&queue[0], true), (&queue[1], false)] {
        hako.talks.take_out(&hako.bot.id, &text.id, back).unwrap();
    }
    while hako.queue() != ["三"] {}
    let returned = hako.talks.returned().remove(&hako.bot.id).unwrap();
    assert!(matches!(&returned[..], [back] if back.parts == ["一".into()]));
    hako.asks_nothing();
}

#[test]
fn a_stop_while_claude_code_is_on_its_way_gives_all_back() {
    let (go, wait) = channel::<()>();
    let wait = Mutex::new(wait);
    let hako = outside_that(&[], move |_| {
        let _ = wait.lock().unwrap().recv();
        Ok(Got::at("/claude"))
    });
    hako.open();
    assert!(hako.say("やあ") && hako.say("一"));
    hako.talks.stop(&hako.bot.id).unwrap();
    assert!(
        matches!(&hako.talks.returned()[&hako.bot.id][..], [back] if back.parts == ["やあ\n一".into()])
    );
    drop(go);
    hako.start();
    assert!(hako.say("次"));
    assert_eq!(hako.sent().1, "次");
}

#[test]
fn a_bot_that_broke_off_goes_on_once_the_user_wants_that() {
    let hako = ready(&[]);
    let (hear, _) = busy(&hako, &["やあ"]);
    hako.happens(&hear, cut_off());
    while hako.told() != Told::Now(broke_off()) {}
    let row = || hako.talks.rows().unwrap().remove(0);
    assert_eq!(row().says, "異常終了しました。");
    hako.open();
    hako.talks.go_on(&hako.bot.id).unwrap();
    hako.start();
    assert_eq!(hako.sent().1, "続けて");
    assert_eq!(row().says, "");

    // It did not get to that, so there is nothing else to say.
    hako.happens(&hear, cut_off());
    hako.talks.go_on(&hako.bot.id).unwrap();
    hako.start();
    assert_eq!(hako.sent().1, "続けて");
    assert!(hako.asked.try_recv().is_err());
}

#[test]
fn starts_again_for_what_was_said_as_claude_code_ended() {
    let hako = ready(&[]);
    hako.open();
    let hear = hako.hears.recv().unwrap();
    hako.start();
    hako.say("a");
    let said = hako.sent();
    // It ended before it got that.
    hako.happens(&hear, ENDED);
    hako.start();
    assert_eq!(hako.sent(), said);
}
