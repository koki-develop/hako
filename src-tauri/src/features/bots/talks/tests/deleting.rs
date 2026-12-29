//! What goes with a Bot that is deleted, and what does not.

use super::*;

#[test]
fn deletes_a_bot_once_it_and_its_workers_stopped() {
    const ID: &str = "6a1f0c52-3c0f-4c51-9d0a-0f1d2c3b4a50";
    const OWN: &str = "7b2f0c52-3c0f-4c51-9d0a-0f1d2c3b4a51";
    let hako = ready(&[OWN]);
    hako.log(OWN, "");
    hako.log(ID, "");
    hako.open();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    hako.start();
    let first = Worker {
        sessions: vec![ID.into()],
        ..worker(1, "一つ目")
    };
    hako.happens(&hear, Event::Workers(vec![first.clone()]));
    while hako.row().workers.is_empty() {}

    let (talks, id) = (hako.talks.clone(), hako.bot.id.clone());
    let deleting = thread::spawn(move || talks.delete(&id));
    while hako.told() != Told::Gone {}
    assert_eq!(hako.asked(), Ask::Stop);
    assert!(hako.talks.rows().unwrap().is_empty());
    assert!(hako.talks.is_any_busy() && !hako.say("a"));
    for id in [hako.bot.id.clone(), worker_of(&hako)] {
        assert!(hako.talks.open(&id).is_err());
    }
    let changes = Changes {
        task: Some("a".into()),
        ..Changes::default()
    };
    assert!(hako.talks.set_up(&hako.bot.id, changes).is_err());
    assert_eq!(hako.bots.task(&hako.bot.id).unwrap(), "");
    // It started one just before.
    hako.happens(&hear, Event::Workers(vec![first, worker(2, "二つ目")]));
    hako.happens(&hear, ENDED);
    let mut stopped = [(); 2].map(|()| {
        let request = hako.asked.recv_timeout(LIMIT).unwrap();
        assert_eq!(request.ask, Ask::Stop);
        request.conversation
    });
    stopped.sort();
    let workers = [1, 2].map(|number| format!("{}/w{number}", hako.bot.id));
    assert_eq!(stopped, workers);
    hako.happens_in(&workers[0], &hear, ENDED);
    assert!(!hako.folder.join("trash").exists());
    hear(Said::Message(Message {
        conversation: workers[1].clone(),
        what: What::NotRunning,
    }));

    deleting.join().unwrap().unwrap();
    let id = &hako.bot.id;
    assert!(hako.folder.join("trash").is_dir() && !hako.bots.folder(id).exists());
    assert_eq!(hako.bots.all().unwrap(), Some(vec![]));
    assert!(hako.talks.log(ID).unwrap().is_none());
    assert!(!hako.talks.is_any_busy());
    assert!(hako.talks.open(id).is_err());
}

#[test]
fn deletes_nothing_else_with_a_bot_that_nobody_talked_to() {
    let hako = ready(&[]);
    let logs = hako.folder.join("logs");
    assert_eq!(hako.talks.kept_of(&hako.bot.id).parent().unwrap(), logs);
    for folder in ["-Users-a", "-Users-a-memory"] {
        fs::create_dir_all(logs.join(folder)).unwrap();
    }
    hako.log("of-the-user", "");
    let left = || fs::read_dir(&logs).unwrap().count();
    let before = left();
    hako.talks.delete(&hako.bot.id).unwrap();
    assert_eq!((left(), hako.bots.all().unwrap()), (before, Some(vec![])));
    assert!(hako.talks.log("of-the-user").unwrap().is_some());
}

#[test]
fn a_bot_that_cannot_be_deleted_is_there_again() {
    const ID: &str = "6a1f0c52-3c0f-4c51-9d0a-0f1d2c3b4a50";
    let hako = ready(&[ID]);
    hako.log(ID, &answer("1", "a"));
    // Nothing can be moved over a folder with something in it.
    let trash = hako.folder.join("trash");
    fs::create_dir_all(trash.join("a")).unwrap();
    assert!(hako.talks.delete(&hako.bot.id).is_err());
    assert_eq!(hako.told(), Told::Gone);
    assert_eq!(hako.row().says, "a");
    assert_eq!(hako.talks.rows().unwrap().len(), 1);
    hako.open();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    hako.start();

    fs::remove_dir_all(trash).unwrap();
    let (talks, id) = (hako.talks.clone(), hako.bot.id.clone());
    let deleting = thread::spawn(move || talks.delete(&id));
    while hako.asked() != Ask::Stop {}
    // Hako Bots ends, and nothing runs any more.
    hear(Said::Over(hako_runner::Over::UnknownMessage));
    deleting.join().unwrap().unwrap();
    assert_eq!(hako.talks.rows().unwrap(), []);
    assert!(hako.talks.log(ID).unwrap().is_none());
}
