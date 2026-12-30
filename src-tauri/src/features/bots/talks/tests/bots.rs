use hako_runner::messages::{ChangedBot, NewBot, OfBots};
use serde_json::Value;

use super::*;
use crate::features::bots::conversation::OfBot;

/// The Bot runs.
fn running() -> (Outside, Hear) {
    let hako = ready(&["s"]);
    hako.log("s", "");
    hako.open();
    hako.start();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    drop(hako.talks.lock());
    while hako.told.try_recv().is_ok() {}
    (hako, hear)
}

fn create(name: &str, instructions: Option<&str>) -> OfBots {
    OfBots::Create(NewBot {
        name: name.into(),
        instructions: instructions.map(String::from),
    })
}

fn update(bot: &str, name: Option<&str>, instructions: Option<&str>) -> OfBots {
    OfBots::Update(ChangedBot {
        bot: bot.into(),
        name: name.map(String::from),
        instructions: instructions.map(String::from),
    })
}

impl Outside {
    /// What the Bot is told of what it wants, and what is for Hako.
    fn wants(&self, hear: &Hear, what: OfBots) -> (Result<String, String>, Option<OfBot>) {
        let question = "q1".to_string();
        hear(Said::Message(Message {
            conversation: self.bot.id.clone(),
            what: What::Asks {
                question: question.clone(),
                what,
            },
        }));
        let Ask::Answer {
            question: of,
            done,
            meta,
        } = self.asked()
        else {
            panic!();
        };
        assert_eq!(of, question);
        (
            done,
            meta.map(|meta| serde_json::from_str(&meta.to_string()).unwrap()),
        )
    }

    fn list(&self, hear: &Hear) -> Value {
        let (done, did) = self.wants(hear, OfBots::List);
        assert_eq!(did, None);
        serde_json::from_str(&done.unwrap()).unwrap()
    }

    /// All but the Bot itself.
    fn others(&self) -> Vec<Bot> {
        let mut bots = self.bots.all().unwrap().unwrap();
        bots.retain(|bot| bot.id != self.bot.id);
        bots
    }

    fn write_task(&self, id: &str, task: &str) {
        let changes = Changes {
            task: Some(task.into()),
            ..Changes::default()
        };
        self.talks.set_up(id, changes).unwrap();
        while self.told.try_recv().is_ok() {}
    }
}

#[test]
fn makes_bots_for_a_bot() {
    let (hako, hear) = running();
    let (done, did) = hako.wants(&hear, create(" レビュー\n", Some("短く。\nやさしく。")));
    let made = hako.others().remove(0);
    assert_eq!(done, Ok(format!("Made. Its ID is {}.", made.id)));
    assert_eq!((made.name.as_str(), made.mark), ("レビュー", 1));
    assert_eq!(hako.bots.task(&made.id).unwrap(), "短く。\nやさしく。");
    let did = did.unwrap();
    assert_eq!((&did.bot, did.name.as_str()), (&made.id, "レビュー"));
    assert!(did.created && did.hunks[0].lines.len() == 2);
    // It is in the list at once, with nothing that the user has to see.
    let row = hako.row();
    assert!(row.id == made.id && !row.unread);
    assert_eq!(hako.listed(&made.id), row);

    // The names can be the same.
    let (done, did) = hako.wants(&hear, create("レビュー", None));
    let mut others = hako.others().into_iter();
    let next = others.find(|bot| bot.id != made.id).unwrap();
    let of = format!(
        "Made. Its ID is {}. There is another one with this name: {}.",
        next.id, made.id
    );
    assert_eq!((done, next.mark), (Ok(of), 2));
    assert_eq!(did.unwrap().hunks, []);

    let own = &hako.bot.id;
    let mut expected = [
        json!({"id": own, "name": "Hako", "instructions": "", "you": true}),
        json!({"id": made.id, "name": "レビュー", "instructions": "短く。\nやさしく。"}),
        json!({"id": next.id, "name": "レビュー", "instructions": ""}),
    ];
    // By their IDs, as in the list: two made within a millisecond can be in either order.
    expected.sort_by_key(|bot| bot["id"].to_string());
    assert_eq!(hako.list(&hear), json!(expected));
}

#[test]
fn changes_bots_for_a_bot_and_itself() {
    let (hako, hear) = running();
    let id = hako.bots.make("レビュー", 1, "一\n二").unwrap().id;
    hako.list(&hear);

    let (done, did) = hako.wants(&hear, update(&id, Some("調べもの"), None));
    assert_eq!(done, Ok("Changed.".into()));
    let did = did.unwrap();
    assert_eq!(did.before.as_deref(), Some("レビュー"));
    assert_eq!((did.name.as_str(), &did.hunks[..]), ("調べもの", &[][..]));
    assert_eq!(hako.row().name, "調べもの");

    let (done, did) = hako.wants(&hear, update(&id, None, Some("一\n三")));
    assert!(done.is_ok());
    let did = did.unwrap();
    assert!(did.before.is_none() && !did.created && did.hunks.len() == 1);
    assert_eq!(hako.told(), Told::Task("一\n三".into()));

    let (done, did) = hako.wants(&hear, update(&id, Some("a"), Some(" \n")));
    assert!(done.is_ok() && did.unwrap().before.is_some());
    assert_eq!(hako.told(), Told::Task(String::new()));
    assert!(!hako.bots.folder(&id).join("CLAUDE.md").exists());

    // It reads its own once it is started again, for what is said next.
    let own = hako.bot.id.clone();
    assert!(
        hako.wants(&hear, update(&own, None, Some("短く。")))
            .0
            .is_ok()
    );
    hako.asks_nothing();
    assert!(hako.say("a"));
    hako.make_way(&hear, &own);
    hako.start();
}

/// It has what the user wrote only once it asked for that.
#[test]
fn does_not_write_over_what_a_bot_did_not_see() {
    let (hako, hear) = running();
    let id = hako.bots.make("a", 1, "人が書いた").unwrap().id;
    let new = || update(&id, None, Some("新しい"));
    let refused = |hako: &Outside| {
        let (done, did) = hako.wants(&hear, new());
        assert_eq!(did, None);
        let why = done.unwrap_err();
        assert!(why.contains("Nothing was changed"), "{why}");
    };

    refused(&hako);
    refused(&hako);
    assert_eq!(hako.bots.task(&id).unwrap(), "人が書いた");
    hako.list(&hear);
    assert!(hako.wants(&hear, new()).0.is_ok());
    // The user is in the middle of it, which its name has nothing to do with.
    hako.write_task(&id, "人が直した");
    assert!(hako.wants(&hear, update(&id, Some("b"), None)).0.is_ok());
    refused(&hako);
    hako.list(&hear);

    // Claude knows nothing of it any more.
    let compacted = [
        json!({"type": "system", "subtype": "compact_boundary",
            "compact_metadata": {"trigger": "auto", "duration_ms": 1}}),
        json!({"type": "user", "uuid": "c", "isSynthetic": true, "timestamp": "t",
            "message": {"content": "Summary:\na"}}),
    ];
    for line in compacted {
        hako.line(&hear, &line.to_string());
    }
    refused(&hako);
    hako.list(&hear);
    hako.log("t", "");
    hako.state(&hear, "running", "t");
    refused(&hako);
    hako.list(&hear);
    assert!(hako.wants(&hear, new()).0.is_ok());
}

#[test]
fn says_why_it_did_nothing_with_a_bot() {
    let (hako, hear) = running();
    let id = hako.bots.make("a", 1, "b").unwrap().id;
    let nothing = |what: OfBots| {
        let (done, did) = hako.wants(&hear, what);
        assert_eq!(did, None);
        done
    };
    for name in ["", "\u{200b}"] {
        assert!(nothing(create(name, None)).is_err());
        assert!(nothing(update(&id, Some(name), Some("c"))).is_err());
    }
    for what in [update(&id, None, None), update(&id, Some(" a"), Some("b"))] {
        assert_eq!(nothing(what), Ok("It is so already.".into()));
    }
    for gone in ["none", "../bots", "a"] {
        let why = nothing(update(gone, Some("c"), None)).unwrap_err();
        assert!(why.contains("no Bot with this ID"), "{why}");
    }
    assert_eq!(hako.others().len(), 1);
    assert_eq!(hako.bots.task(&id).unwrap(), "b");

    assert_eq!(hako.talks.free_mark().unwrap(), 2);
    // While it is deleted, it is in no list, and another one can have its mark.
    let going = super::super::deleting::Going::default();
    hako.talks.lock().deleting.insert(id.clone(), going);
    assert!(nothing(update(&id, Some("c"), None)).is_err());
    assert_eq!(hako.list(&hear).as_array().unwrap().len(), 1);
    assert_eq!(hako.talks.free_mark().unwrap(), 1);
}

/// What it is about to do has the name of the Bot, and not its ID.
#[test]
fn asks_the_user_in_words_whether_it_may_change_a_bot() {
    let (hako, hear) = running();
    let id = hako.bots.make("レビュー", 1, "一").unwrap().id;
    let asks = json!({"type": "control_request", "request_id": "1", "request": {
        "subtype": "can_use_tool", "tool_name": "mcp__hako__update_bot",
        "input": {"bot": id, "instructions": "二"}}});
    hako.line(&hear, &asks.to_string());
    let Told::Now(State::Asks(question)) = hako.told() else {
        panic!();
    };
    assert_eq!(question.sentence, "Bot「レビュー」の更新を許可しますか？");
}
