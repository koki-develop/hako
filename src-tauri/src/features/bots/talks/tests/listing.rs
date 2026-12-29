//! What the list and the notices say.

use super::*;

#[test]
fn has_one_bot_at_first() {
    let folder = Folder::new();
    let talks = Talks::new(
        folder.path(),
        folder.path(),
        |_| panic!("it is not for work"),
        |_, told| panic!("{told:?}"),
        |told| panic!("{told:?}"),
    );
    let rows = talks.rows().unwrap();
    assert_eq!((rows.len(), rows[0].name.as_str()), (1, "Hako"));
    assert_eq!(talks.rows().unwrap(), rows);
}

#[test]
fn says_nothing_of_a_bot_that_ended_with_nothing_to_do_until_a_worker_is_done() {
    let hako = ready(&[]);
    hako.open();
    let hear = hako.hears.recv().unwrap();
    hako.start();
    let workers = |unread: bool| {
        let mut workers = vec![worker(1, "一つ目"), worker(2, "二つ目")];
        // Also when a command that it left running still does.
        workers[0].unread = unread;
        Event::Workers(workers)
    };
    hako.happens(&hear, workers(false));
    while !matches!(hako.told(), Told::Known(known) if known.len() == 2) {}
    hako.happens(&hear, ENDED);
    hako.happens(&hear, workers(false));
    hako.asks_nothing();
    hako.happens(&hear, workers(true));
    hako.start();
    assert_eq!(hako.told(), Told::Now(State::Preparing));
    assert_eq!(hako.told(), Told::Now(State::Idle));

    // It cannot start any more, and nobody looks.
    hako.talks.close();
    hako.happens(&hear, Event::NotStarted(NotStarted::Other("a".into())));
    let row = hako.row();
    assert!(row.unread && row.says == "起動できませんでした。");
    hako.happens(&hear, workers(false));
    hako.happens(&hear, workers(true));
    hako.asks_nothing();
}

#[test]
fn says_in_the_list_what_a_bot_said_last_and_whether_the_user_saw_it() {
    let hako = ready(&["a"]);
    hako.log("a", &(answer("1", "**前**") + "\n"));
    assert_eq!(hako.talks.rows().unwrap()[0].says, "");
    hako.talks.read_all().unwrap();
    assert_eq!(hako.row().says, "前");
    // Nothing of a conversation that is not open.
    assert!(hako.told.try_recv().is_err());

    hako.open();
    hako.talks.in_front(true);
    hako.start();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    let answers = |text| {
        assert!(hako.say("やあ"));
        assert!(hako.row().at_work);
        let (said, _) = hako.sent();
        hako.state(&hear, "running", "a");
        hako.line(
            &hear,
            &format!(r#"{{"type":"command_lifecycle","command_uuid":"{said}","state":"started"}}"#),
        );
        hako.line(&hear, &answer(text, text));
        assert_eq!(hako.row().says, text);
        hako.state(&hear, "idle", "a");
        hako.row()
    };
    let seen = answers("見た");
    assert!(!seen.at_work && !seen.unread);

    hako.talks.in_front(false);
    let not_seen = answers("まだ");
    assert!(!not_seen.at_work && not_seen.unread);
    assert!(hako.bots.all().unwrap().unwrap()[0].unread);
    hako.talks.in_front(true);
    assert!(!hako.row().unread);
    assert!(!hako.bots.all().unwrap().unwrap()[0].unread);

    // The window closes, and opens again.
    hako.talks.close();
    assert!(answers("閉じた").unread);
    assert_eq!(hako.talks.rows().unwrap()[0].says, "閉じた");
    assert_eq!(hako.told.try_recv(), Ok(Told::Answered));
    hako.talks.in_front(true);
    assert!(hako.told.try_recv().is_err());
    hako.open();
    assert!(!hako.row().unread);
}

/// What happens to a Bot whose conversation nobody looks at, and whether there is
/// something new in it then.
#[test]
fn has_something_new_only_when_there_is_something_to_see() {
    type Step = fn(&Outside, &Hear);
    let begins: Step = |hako, hear| {
        assert!(hako.say("やあ"));
        let (said, _) = hako.sent();
        hako.state(hear, "running", "a");
        hako.line(hear, &began(&said));
    };
    let says: Step = |hako, hear| hako.line(hear, &answer("2", "調べました"));
    let is_done: Step = |hako, hear| hako.state(hear, "idle", "a");
    let asks: Step = |hako, hear| hako.line(hear, &asks_to_run("q", "ls"));
    let asks_more: Step = |hako, hear| hako.line(hear, &asks_to_run("r", "pwd"));
    let takes_back: Step = |hako, hear| {
        hako.line(
            hear,
            r#"{"type":"control_cancel_request","request_id":"r"}"#,
        );
    };
    let refused: Step = |hako, _| hako.talks.answer(&hako.bot.id, "q", &Answer::No);
    let allowed: Step = |hako, _| hako.talks.answer(&hako.bot.id, "q", &Answer::Yes);
    let ends: Step = |hako, hear| hako.happens(hear, ENDED);
    let breaks_off: Step = |hako, hear| hako.happens(hear, cut_off());

    // Nothing is new of some, and of others there is no notice.
    let cases: &[(&str, Option<&str>, &[Step])] = &[
        ("it answered", Some("調べました"), &[begins, says, is_done]),
        ("it is not done", None, &[begins, says]),
        (
            "it was woken for nothing",
            None,
            &[
                |hako, hear| hako.state(hear, "running", "a"),
                |hako, hear| {
                    hako.line(hear, r#"{"type":"result","num_turns":0,"result":""}"#);
                },
                is_done,
            ],
        ),
        (
            "it was woken and answered",
            Some("調べました"),
            &[|hako, hear| hako.state(hear, "running", "a"), says, is_done],
        ),
        ("it said nothing", None, &[begins, is_done]),
        (
            "a command printed something",
            Some("ok"),
            &[
                begins,
                |hako, hear| {
                    hako.line(
                        hear,
                        r#"{"type":"assistant","uuid":"2","message":{"model":"<synthetic>","content":[{"type":"text","text":"ok"}]},"local_command_run":{"command":"usage"}}"#,
                    );
                },
                is_done,
            ],
        ),
        ("it asks", Some(ASKS), &[begins, asks]),
        (
            "it asks while the user looks",
            None,
            &[begins, |hako, _| hako.talks.in_front(true), asks],
        ),
        (
            "the user stopped it",
            None,
            &[
                begins,
                says,
                |hako, _| hako.talks.stop(&hako.bot.id).unwrap(),
                is_done,
            ],
        ),
        (
            "the user said no",
            None,
            &[begins, asks, SEEN, refused, says, is_done],
        ),
        (
            "the user said no, and the queue was read",
            Some("調べました"),
            &[
                begins,
                asks,
                SEEN,
                |hako, _| {
                    assert!(hako.say("次"));
                },
                refused,
                |hako, hear| {
                    let (said, _) = hako.sent();
                    hako.line(hear, &began(&said));
                },
                says,
                is_done,
            ],
        ),
        (
            "the user said yes",
            Some("調べました"),
            &[begins, asks, SEEN, allowed, says, is_done],
        ),
        (
            "it asks something else before the first is answered",
            Some(ASKS),
            &[begins, asks, SEEN, asks_more],
        ),
        (
            "the user saw all that it said",
            None,
            &[begins, says, SEEN, is_done],
        ),
        (
            "it answered after the user said no to a worker",
            Some("調べました"),
            &[
                |hako, hear| {
                    let line = asks_to_run("q", "ls");
                    hako.happens_in(&worker_of(hako), hear, Event::Output { line });
                },
                SEEN,
                |hako, _| hako.talks.answer(&worker_of(hako), "q", &Answer::No),
                |hako, hear| hako.state(hear, "running", "a"),
                says,
                is_done,
            ],
        ),
        (
            "Hako Bots broke off",
            Some("異常終了しました。"),
            &[begins, |_, hear| {
                hear(Said::Over(hako_runner::Over::UnknownMessage))
            }],
        ),
        (
            "it broke off",
            Some("異常終了しました。"),
            &[begins, says, breaks_off],
        ),
        (
            "it did not start",
            Some("起動できませんでした。"),
            &[|hako, hear| {
                let why = NotStarted::Other("a".into());
                hako.happens(hear, Event::NotStarted(why));
            }],
        ),
        (
            "it broke off once more, after the user had it go on",
            Some("異常終了しました。"),
            &[
                begins,
                breaks_off,
                SEEN,
                |hako, _| hako.talks.go_on(&hako.bot.id).unwrap(),
                breaks_off,
            ],
        ),
        (
            "the plan is used up",
            Some("プランの上限に達しました。"),
            &[
                begins,
                says,
                |hako, hear| hako.line(hear, &trouble("usage_limit_reached")),
                is_done,
            ],
        ),
        (
            "it answered, and the user pays more for that",
            Some("調べました"),
            &[
                begins,
                |hako, hear| {
                    hako.line(
                        hear,
                        r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","isUsingOverage":true}}"#,
                    );
                },
                says,
                is_done,
            ],
        ),
        (
            "it broke off while it waited for an answer",
            Some("異常終了しました。"),
            &[begins, asks, SEEN, breaks_off],
        ),
        (
            "the user said no while it asked something else too",
            None,
            &[
                begins, asks, asks_more, SEEN, refused, takes_back, says, is_done,
            ],
        ),
        (
            "it took back what it asked and went on",
            Some("調べました"),
            &[begins, asks_more, SEEN, takes_back, says, is_done],
        ),
        (
            "the user had the queue read at once",
            Some("次です"),
            &[
                begins,
                |hako, _| {
                    assert!(hako.say("次"));
                    hako.talks.read_now(&hako.bot.id).unwrap();
                },
                says,
                SEEN,
                is_done,
                |hako, hear| {
                    let (said, _) = hako.sent();
                    hako.line(hear, &began(&said));
                },
                |hako, hear| hako.state(hear, "running", "a"),
                |hako, hear| hako.line(hear, &answer("3", "次です")),
                is_done,
            ],
        ),
        ("it ended with nothing to do", None, &[ends]),
        (
            "it ended after the user saw its answer",
            None,
            &[begins, says, is_done, SEEN, ends],
        ),
    ];
    for &(what, expected, steps) in cases {
        let hako = ready(&["a"]);
        hako.log("a", &(answer("1", "前") + "\n"));
        hako.open();
        hako.start();
        let hear = hako.hears.recv_timeout(LIMIT).unwrap();
        while hako.told() != Told::Now(State::Idle) {}
        for step in steps {
            step(&hako, &hear);
        }
        // The page moves the mark of the Bot for an answer alone, once its row has the dot.
        let is_answer = expected
            .is_some_and(|says| ["調べました", "ok", "次です"].contains(&says))
            // Its notice went away again.
            || what == "it ended after the user saw its answer";
        let mut answered = 0;
        let mut unread = false;
        for told in hako.told.try_iter() {
            match told {
                Told::Row(row) => unread = row.unread,
                Told::Answered => {
                    assert!(unread, "{what}");
                    answered += 1;
                }
                _ => {}
            }
        }
        assert_eq!(answered, usize::from(is_answer), "{what}");
        let row = hako.talks.rows().unwrap().remove(0);
        // What waits for an answer has a sign of its own.
        let has_dot = expected.is_some() && !row.asks;
        assert_eq!(row.unread, has_dot, "{what}");
        let said = expected.filter(|text| !text.is_empty());
        assert_eq!(hako.notices(), Vec::from_iter(said), "{what}");
    }
}

#[test]
fn says_of_each_answer_that_the_user_does_not_see() {
    let hako = ready(&["a"]);
    hako.log("a", &(answer("1", "前") + "\n"));
    hako.open();
    hako.start();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    while hako.told() != Told::Now(State::Idle) {}
    let answers = |id: &str| {
        while hako.told.try_recv().is_ok() {}
        hako.state(&hear, "running", "a");
        // The same words leave the row as it is.
        hako.line(&hear, &answer(id, "調べました"));
        hako.state(&hear, "idle", "a");
        let is = |told: &_| *told == Told::Answered;
        hako.told.try_iter().filter(is).count()
    };
    assert_eq!(answers("2"), 1);
    assert_eq!(answers("3"), 1);
    hako.talks.in_front(true);
    assert_eq!(answers("4"), 0);
    hako.talks.in_front(false);
    assert_eq!(answers("5"), 1);

    // What the user sees is only the worker.
    hako.happens(&hear, Event::Workers(vec![worker(1, "一つ目")]));
    hako.talks.open(&worker_of(&hako)).unwrap();
    hako.talks.in_front(true);
    assert_eq!(answers("6"), 1);
    hako.talks.open(&hako.bot.id).unwrap();
    assert_eq!(answers("7"), 0);
}

#[test]
fn says_what_is_new_in_a_notice() {
    let hako = ready(&["a"]);
    hako.log("a", &(answer("1", "前") + "\n"));
    hako.open();
    hako.start();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    while hako.told() != Told::Now(State::Idle) {}
    let asks = |id: &str, command: &str| hako.line(&hear, &asks_to_run(id, command));
    hako.happens(&hear, Event::Workers(vec![worker(1, "一つ目")]));
    let worker = worker_of(&hako);
    let worker_asks = |id: &str| {
        let line = asks_to_run(id, "ls");
        hako.happens_in(&worker, &hear, Event::Output { line });
    };
    let of_worker = "「一つ目」のワーカーがコマンドの実行の許可を求めています";

    hako.state(&hear, "running", "a");
    hako.line(&hear, &answer("2", "調べます"));
    assert!(hako.notices().is_empty());
    asks("q", "ls");
    worker_asks("q");
    worker_asks("r");
    assert_eq!(hako.notices(), [ASKS, of_worker, of_worker]);

    // One is answered, and the others are still there.
    hako.talks.answer(&hako.bot.id, "q", &Answer::Yes);
    hako.talks.answer(&worker, "q", &Answer::Yes);
    for id in ["q", &format!("{worker}/q")] {
        let over = notices::Told::Over(vec![notices::of_question(&hako.bot.id, id)]);
        assert_eq!(hako.notified.try_recv(), Ok(over));
    }

    // Its notice has the last thing that it said, and the next one takes its place.
    hako.line(&hear, &answer("3", "## 直した所\\n\\n1. **一覧**"));
    hako.state(&hear, "idle", "a");
    hako.state(&hear, "running", "a");
    hako.line(&hear, &answer("4", "終わりました。"));
    hako.state(&hear, "idle", "a");
    let news: Vec<_> = hako.notified.try_iter().collect();
    let said = |body: &str| {
        notices::Told::New(Notice {
            id: notices::of_words(&hako.bot.id),
            title: "Hako".into(),
            body: body.into(),
        })
    };
    assert_eq!(news, [said("直した所"), said("終わりました。")]);

    // The user looks at the worker, and then at the Bot.
    hako.talks.open(&worker).unwrap();
    hako.talks.in_front(true);
    let asked = notices::of_question(&hako.bot.id, &format!("{worker}/r"));
    let over = |ids: &[&String]| {
        let ids = ids.iter().copied().cloned().collect();
        Ok(notices::Told::Over(ids))
    };
    assert_eq!(hako.notified.try_recv(), over(&[&asked]));
    assert!(hako.notified.try_recv().is_err());
    hako.talks.open(&hako.bot.id).unwrap();
    let words = notices::of_words(&hako.bot.id);
    assert_eq!(hako.notified.try_recv(), over(&[&words, &asked]));

    // It still waits for an answer when they go, which is not news.
    hako.talks.close();
    assert!(hako.talks.rows().unwrap()[0].workers[0].asks);
    assert!(hako.notified.try_recv().is_err());
    assert!(hako.notified.try_recv().is_err());
}

#[test]
fn has_no_notice_of_a_bot_that_is_deleted() {
    const ID: &str = "6a1f0c52-3c0f-4c51-9d0a-0f1d2c3b4a50";
    let hako = ready(&[ID]);
    hako.open();
    hako.start();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    while hako.told() != Told::Now(State::Idle) {}
    hako.state(&hear, "running", ID);
    hako.line(&hear, &answer("1", "a"));
    hako.state(&hear, "idle", ID);
    hako.line(&hear, &asks_to_run("q", "ls"));
    let (talks, id) = (hako.talks.clone(), hako.bot.id.clone());
    let deleting = thread::spawn(move || talks.delete(&id));
    assert_eq!(hako.asked(), Ask::Stop);
    hako.happens(&hear, ENDED);
    deleting.join().unwrap().unwrap();
    assert!(hako.notices().is_empty());
}

#[test]
fn going_to_a_bot_is_not_seeing_the_one_that_was_open() {
    let hako = ready(&["a"]);
    hako.open();
    hako.start();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    while hako.told() != Told::Now(State::Idle) {}
    hako.state(&hear, "running", "a");
    hako.line(&hear, &answer("1", "a"));
    hako.state(&hear, "idle", "a");
    let other = hako.bots.make("ghasec", 1, "").unwrap();

    hako.talks.go_to(&other.id).unwrap();
    while hako.told() != Told::GoTo {}
    // The window comes to the front after it.
    hako.talks.in_front(true);
    let rows = hako.talks.rows().unwrap();
    let unread = rows
        .iter()
        .find(|row| row.id == hako.bot.id)
        .unwrap()
        .unread;
    assert!(unread);
    assert_eq!(hako.notices(), ["a"]);

    // And the one it goes to is seen, once the window is there.
    hako.talks.in_front(false);
    hako.talks.go_to(&hako.bot.id).unwrap();
    hako.talks.in_front(true);
    assert!(!hako.talks.rows().unwrap().iter().any(|row| row.unread));
    let over = hako.notified.try_iter().last();
    assert!(
        matches!(over, Some(notices::Told::Over(ids)) if ids[0] == notices::of_words(&hako.bot.id))
    );
}
