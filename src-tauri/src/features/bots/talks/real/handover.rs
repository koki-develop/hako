//! The next Hako takes over in the middle of everything.

use std::os::fd::{AsFd, OwnedFd};

use super::*;

/// The Hako there is hands the Bots on, and the next one has them.
fn next(before: Hako, folder: &Folder, claude_code: &Path) -> Hako {
    let taken = hand_on(&before);
    let bot = before.bot.clone();
    drop(before);
    took(folder, &bot, claude_code, taken)
}

/// All goes through JSON and other descriptors, as it does between two processes.
fn hand_on(hako: &Hako) -> Taken {
    let mut taken = None;
    let given = hako.talks.hand_on(|what, pipes| {
        let what = serde_json::from_str(&what.to_string()).unwrap();
        let own = |file: &std::fs::File| -> OwnedFd { file.as_fd().try_clone_to_owned().unwrap() };
        let pipes = pipes.map(|pipes| pipes.map(own));
        taken = Some(Taken {
            what,
            pipes,
            is_old: false,
        });
        Ok(())
    });
    given.unwrap();
    taken.unwrap()
}

fn took(folder: &Folder, bot: &str, claude_code: &Path, taken: Taken) -> Hako {
    let mut hako = started(folder, bot, claude_code);
    hako.talks.take_over(taken);
    hako.open(bot);
    hako
}

fn pid(folder: &Folder) -> String {
    fs::read_to_string(folder.join("pid")).unwrap()
}

#[test]
#[ignore = "needs Claude Code"]
fn goes_on_in_the_middle_of_an_answer_with_what_waits_twice_in_a_row() {
    let (folder, questions, _, bot, claude_code) = ready();
    let mut hako = hako(&folder, &bot, &claude_code);
    hako.say("やあ");
    let runs = pid(&folder);
    hako.busy(&["待つ"]);

    for _ in 0..2 {
        hako = next(hako, &folder, &claude_code);
        assert_eq!(hako.state, State::Working);
        assert!(hako.is_writing);
        assert_eq!(hako.shown(), ["やあ", "fine", "long"]);
        assert_eq!(hako.queue.len(), 1);
    }
    hako.talks.read_now(&bot).unwrap();
    hako.until_idle();
    assert_eq!(hako.shown(), ["やあ", "fine", "long", "…", "待つ", "fine"]);
    hako.say("次");
    assert_eq!(hako.shown()[6..], ["次", "fine"]);
    assert_eq!(pid(&folder), runs, "it is the same Claude Code");
    let last = questions.lock().unwrap().last().unwrap().clone();
    assert_eq!(last.matches("待つ").count(), 1);
}

/// Claude Code did not say yet that nobody read it.
#[test]
#[ignore = "needs Claude Code"]
fn gives_back_once_what_the_user_did_not_want_read_any_more() {
    let (folder, _, _, bot, claude_code) = ready();
    let mut hako = hako(&folder, &bot, &claude_code);
    hako.busy(&["待つ"]);
    let said = hako.queue[0].id.clone();
    hako.talks.take_out(&bot, &said, true).unwrap();

    let mut hako = next(hako, &folder, &claude_code);
    hako.until(|hako| hako.queue.is_empty());
    let (mut written, _) = hako.talks.written();
    let in_the_box = written.remove(&bot).unwrap_or_default();
    let returned = hako.talks.returned().remove(&bot).unwrap_or_default();
    let returned = returned.into_iter().flat_map(|returned| returned.parts);
    let back: Vec<_> = in_the_box.into_iter().chain(returned).collect();
    assert_eq!(back, ["待つ".into()]);
}

#[test]
#[ignore = "needs Claude Code"]
fn takes_one_answer_to_what_it_asked_the_hako_before() {
    let (folder, _, _, bot, claude_code) = ready();
    settings(&folder, &json!({"permissions": {"ask": ["Bash(touch *)"]}}));
    let mut hako = hako(&folder, &bot, &claude_code);
    let file = folder.join("made");
    let input = json!({"command": format!("touch {}", file.display())});
    hako.send(&format!("use Bash {input}"));
    let asked = hako.until_idle_or_asks().unwrap();

    let mut hako = next(hako, &folder, &claude_code);
    let State::Asks(question) = &hako.state else {
        panic!("{:?}", hako.state);
    };
    assert_eq!(**question, asked);
    assert!(!file.exists());
    hako.talks.answer(&bot, &asked.id, &Answer::Yes);
    hako.until_idle();
    assert!(file.exists());

    // The answer to the Bot is not asked for once more.
    let hako = next(hako, &folder, &claude_code);
    assert_eq!(hako.state, State::Idle);
}

#[test]
#[ignore = "needs Claude Code"]
fn hears_of_a_worker_that_began_with_the_hako_before() {
    let (folder, _, _, bot, claude_code) = ready();
    settings(&folder, &json!({"permissions": {"ask": ["Bash(touch *)"]}}));
    let mut hako = hako(&folder, &bot, &claude_code);
    let file = folder.join("made");
    let input = json!({"command": format!("touch {}", file.display())});
    let task = json!({"title": "題名", "folder": folder.path(), "in_place": true,
        "prompt": format!("use Bash {input}")});
    hako.send(&format!("use mcp__hako__start_worker {task}"));
    hako.until(|hako| !hako.asking.is_empty() && hako.state == State::Idle);
    let before = hako.shown();

    let mut hako = next(hako, &folder, &claude_code);
    assert_eq!(hako.shown(), before);
    // The window asks once more, as the user went elsewhere and came back.
    hako.open(&bot);
    let asks = hako.asking[0].clone();
    hako.talks
        .answer(&asks.worker, &asks.question.id, &Answer::Yes);
    hako.until(|hako| hako.shown().iter().any(|shown| shown == "w1 Done"));
    hako.until_idle();
    assert!(file.exists());
    let done = hako.shown();
    let count = done.iter().filter(|shown| *shown == "w1 Done").count();
    assert_eq!(count, 1);

    let mut hako = next(hako, &folder, &claude_code);
    assert_eq!(hako.shown(), done);
    hako.open(&format!("{bot}/w1"));
    assert!(hako.shown().contains(&"fine".into()));
}

#[test]
#[ignore = "needs Claude Code"]
fn goes_on_with_the_one_there_is_when_no_next_one_takes_over() {
    let (folder, _, _, bot, claude_code) = ready();
    let mut hako = hako(&folder, &bot, &claude_code);
    hako.busy(&["待つ"]);
    let failed = hako.talks.hand_on(|_, pipes| {
        assert!(pipes.is_some());
        Err("it is gone".into())
    });
    assert_eq!(failed, Err("it is gone".into()));
    assert_eq!(hako.state, State::Working);
    hako.talks.read_now(&bot).unwrap();
    hako.until_idle();
    assert_eq!(hako.shown(), ["long", "…", "待つ", "fine"]);

    let mut hako = next(hako, &folder, &claude_code);
    hako.say("次");
    assert_eq!(hako.shown()[4..], ["次", "fine"]);
}

#[test]
#[ignore = "needs Claude Code"]
fn has_its_own_hako_bots_once_nothing_is_at_work_and_something_is_said() {
    let (folder, _, _, bot, claude_code) = ready();
    let mut hako = hako(&folder, &bot, &claude_code);
    hako.busy(&[]);
    let runs = pid(&folder);
    let old = Taken {
        is_old: true,
        ..hand_on(&hako)
    };
    let mut hako = took(&folder, &bot, &claude_code, old);
    hako.send("待つ");
    hako.until(|hako| hako.queue.len() == 1);
    hako.talks.read_now(&bot).unwrap();
    hako.until_idle();
    assert_eq!(pid(&folder), runs, "it was at work");

    hako.say("次");
    assert_ne!(pid(&folder), runs);
    assert_eq!(hako.shown(), ["long", "…", "待つ", "fine", "次", "fine"]);
    let runs = pid(&folder);
    hako.say("また");
    assert_eq!(pid(&folder), runs);
}

/// Has it ask before it uses what is for later, as only the server of Anthropic lets it use
/// that without.
fn asks_before_later(folder: &Folder) {
    let tools = ["ScheduleWakeup", "CronCreate"];
    settings(folder, &json!({"permissions": {"ask": tools}}));
}

/// The user lets it use this tool.
fn uses(hako: &mut Hako, tool: &str, input: &Value) {
    hako.send(&format!("use {tool} {input}"));
    let asked = hako.until_idle_or_asks().unwrap();
    hako.talks.answer(&hako.bot, &asked.id, &Answer::Yes);
    hako.state = State::Working;
    hako.until_idle();
}

fn until_it_runs(hako: &Hako, bot: &str) {
    let since = Instant::now();
    while hako.talks.lock().talks[bot].stage != Stage::On {
        assert!(since.elapsed() < LIMIT, "nobody has it run");
        thread::sleep(Duration::from_millis(50));
    }
}

fn took_old(folder: &Folder, before: Hako, claude_code: &Path, wakes: Option<Value>) -> Hako {
    let mut old = Taken {
        is_old: true,
        ..hand_on(&before)
    };
    let bot = before.bot.clone();
    drop(before);
    if let Some(wakes) = wakes {
        old.what["talks"][&bot]["wakes_at"] = wakes;
    }
    took(folder, &bot, claude_code, old)
}

/// The next Claude Code would not know of it.
#[test]
#[ignore = "needs Claude Code"]
fn has_its_own_hako_bots_once_no_timer_waits() {
    let (folder, _, _, bot, claude_code) = ready();
    asks_before_later(&folder);
    let mut hako = hako(&folder, &bot, &claude_code);
    let timer = json!({"delaySeconds": 600, "reason": "a", "prompt": "b"});
    uses(&mut hako, "ScheduleWakeup", &timer);
    let runs = pid(&folder);
    let mut hako = took_old(&folder, hako, &claude_code, None);
    hako.say("a");
    assert_eq!(pid(&folder), runs, "a timer waits");

    // As if its time was long over.
    let mut hako = took_old(&folder, hako, &claude_code, Some(json!(1)));
    hako.say("b");
    assert_ne!(pid(&folder), runs);
}

#[test]
#[ignore = "needs Claude Code"]
fn has_its_own_hako_bots_once_the_timer_was_stopped() {
    let (folder, _, _, bot, claude_code) = ready();
    asks_before_later(&folder);
    let mut hako = hako(&folder, &bot, &claude_code);
    let timer = json!({"delaySeconds": 600, "reason": "a", "prompt": "b"});
    uses(&mut hako, "ScheduleWakeup", &timer);
    uses(&mut hako, "ScheduleWakeup", &json!({"stop": true}));
    let runs = pid(&folder);
    let mut hako = took_old(&folder, hako, &claude_code, None);
    hako.say("a");
    assert_ne!(pid(&folder), runs);
}

/// The one of a Hako that did not have schedules of its own yet, which let a Bot make those of
/// Claude Code.
fn with_its_own_schedules(folder: &Folder, claude_code: &Path) -> PathBuf {
    let script = format!(
        r#"#!/bin/sh
for each; do
  [ "$each" = CronCreate ] && each=None
  set -- "$@" "$each"
  shift
done
exec '{}' "$@"
"#,
        claude_code.display()
    );
    let file = folder.join("claude-before");
    fs::write(&file, script).unwrap();
    fs::set_permissions(&file, Permissions::from_mode(0o755)).unwrap();
    file
}

/// Whether the user talks to that Bot or to another one.
#[test]
#[ignore = "needs Claude Code"]
fn a_bot_does_what_it_does_at_set_times_with_the_next_hako_bots_too() {
    for is_other in [true, false] {
        let (folder, questions, bots, bot, claude_code) = ready();
        let claude_code = with_its_own_schedules(&folder, &claude_code);
        asks_before_later(&folder);
        let mut hako = hako(&folder, &bot, &claude_code);
        let each_year = json!({"cron": "7 3 1 2 *", "prompt": "a", "recurring": true});
        uses(&mut hako, "CronCreate", &each_year);
        let once = json!({"cron": "8 3 1 2 *", "prompt": "a", "recurring": false});
        uses(&mut hako, "CronCreate", &once);
        let mut hako = took_old(&folder, hako, &claude_code, None);
        if is_other {
            let other = bots.make("Other", 0, "").unwrap().id;
            hako.open(&other);
            until_it_runs(&hako, &other);
        }
        assert!(hako.talks.lock().is_old);
        hako.say("a");
        assert!(!hako.talks.lock().is_old, "it is the one of this Hako");

        until_it_runs(&hako, &bot);
        hako.open(&bot);
        hako.say("use CronList {}");
        let last = questions.lock().unwrap().last().unwrap().clone();
        assert!(last.contains("7 3 1 2 * (recurring)") && last.contains("8 3 1 2 * (one-shot)"));
    }
}

/// The next Claude Code goes on with what was said after that, and would not know of it.
#[test]
#[ignore = "needs Claude Code"]
fn keeps_the_hako_bots_with_what_a_bot_does_at_set_times_since_before_a_clear() {
    let (folder, _, _, bot, claude_code) = ready();
    let claude_code = with_its_own_schedules(&folder, &claude_code);
    asks_before_later(&folder);
    let mut hako = hako(&folder, &bot, &claude_code);
    let each_year = json!({"cron": "7 3 1 2 *", "prompt": "a", "recurring": true});
    uses(&mut hako, "CronCreate", &each_year);
    hako.say("/clear");
    hako.say("a");
    let runs = pid(&folder);
    let mut hako = took_old(&folder, hako, &claude_code, None);
    hako.say("b");
    assert_eq!(pid(&folder), runs);
}

/// Hako Bots and all that runs in it, also when the one that handed it on is still there.
#[test]
#[ignore = "needs Claude Code"]
fn ends_with_the_one_that_took_over() {
    let (folder, _, _, bot, claude_code) = ready();
    let mut before = hako(&folder, &bot, &claude_code);
    before.busy(&[]);
    let taken = hand_on(&before);
    let next = took(&folder, &bot, &claude_code, taken);
    let runs = pid(&folder);
    next.quit();
    let since = Instant::now();
    let is_there = || {
        let of = Command::new("ps").args(["-p", runs.trim()]).output();
        of.unwrap().status.success()
    };
    while is_there() {
        assert!(since.elapsed() < LIMIT);
        thread::sleep(Duration::from_millis(50));
    }
}
