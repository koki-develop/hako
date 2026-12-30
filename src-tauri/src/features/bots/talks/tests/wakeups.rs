use hako_runner::messages::Due;

use super::*;
use crate::features::bots::schedules::Clock;

/// When the timer is over, and nothing else is due there. It is to come within the hour.
const LATER: i64 = 30;

/// The Bot sets its timer. Gives the time that it says.
fn sets(hako: &Outside, hear: &Hear, prompt: &str) -> u64 {
    let at = Clock::now().now as u64 + 20 * 60_000;
    hako.line(
        hear,
        &json!({
            "type": "assistant",
            "message": {"id": "m", "content": [{
                "type": "tool_use",
                "id": "t",
                "name": "ScheduleWakeup",
                "input": {"delaySeconds": 1200, "reason": "r", "prompt": prompt},
            }]},
        })
        .to_string(),
    );
    hako.line(hear, &set_for(at));
    at
}

/// What Claude Code says of a timer. It is for 0 when there is none any more.
fn set_for(at: u64) -> String {
    json!({
        "type": "user",
        "message": {"content": [{"type": "tool_result", "tool_use_id": "t", "content": "ok"}]},
        "tool_use_result": {"scheduledFor": at},
    })
    .to_string()
}

fn woke(at: u64) -> String {
    json!({
        "type": "command_lifecycle",
        "command_uuid": "w",
        "state": "started",
        "wakeup_source": "loop_wakeup",
        "scheduled_for": at,
    })
    .to_string()
}

fn runs() -> (Outside, Hear) {
    let hako = ready(&["s"]);
    hako.log("s", "");
    hako.open();
    let hear = hako.hears.recv_timeout(LIMIT).unwrap();
    hako.start();
    hako.happens(&hear, Event::Started);
    hako.state(&hear, "idle", "s");
    (hako, hear)
}

impl Outside {
    fn has_timer(&self) -> bool {
        let bot = self.bots.all().unwrap().unwrap().remove(0);
        bot.wakeup.is_some()
    }
}

fn prompts(due: &[Due]) -> Vec<&str> {
    due.iter().map(|due| due.text.as_str()).collect()
}

/// As it made way for one with other settings, or with a new Hako Bots.
#[test]
fn has_a_bot_go_on_when_the_claude_code_with_its_timer_ended() {
    let (hako, hear) = runs();
    sets(&hako, &hear, "/loop 見て");
    hako.happens(&hear, ENDED);
    assert!(hako.after(19), "the clock is needed");
    hako.asks_nothing();

    hako.after(LATER);
    let due = hako.due();
    assert_eq!(prompts(&due), ["/loop 見て"]);
    hako.start();
    assert_eq!(hako.due(), due);
    hako.line(&hear, &began(&due[0].id));
    assert_eq!(hako.due(), []);
    assert!(!hako.has_timer());
    assert!(!hako.after(LATER));
    hako.asks_nothing();
}

#[test]
fn leaves_it_to_the_claude_code_that_has_the_timer() {
    let (hako, hear) = runs();
    let at = sets(&hako, &hear, "見て");
    hako.after(LATER);
    hako.asks_nothing();
    assert!(hako.has_timer());
    hako.line(&hear, &woke(at));
    assert!(!hako.has_timer());
    // It ended in the middle of that, which is not to begin anew.
    hako.happens(&hear, ENDED);
    hako.after(LATER);
    hako.asks_nothing();
}

/// One that comes late does not take the next one with it.
#[test]
fn has_only_the_last_timer() {
    let (hako, hear) = runs();
    let first = sets(&hako, &hear, "一");
    sets(&hako, &hear, "二");
    hako.line(&hear, &woke(first - 1));
    hako.happens(&hear, ENDED);
    hako.after(LATER);
    assert_eq!(prompts(&hako.due()), ["二"]);
}

#[test]
fn forgets_a_timer_that_the_bot_stops() {
    let (hako, hear) = runs();
    sets(&hako, &hear, "見て");
    hako.line(&hear, &set_for(0));
    assert!(!hako.has_timer());
    hako.happens(&hear, ENDED);
    assert!(!hako.after(LATER));
    hako.asks_nothing();
}

/// Claude Code would take it for words of the user, and not know what they mean.
#[test]
fn keeps_no_timer_that_only_claude_code_can_make_something_of() {
    let (hako, hear) = runs();
    sets(&hako, &hear, "<<autonomous-loop-dynamic>>");
    assert!(!hako.has_timer());
}

/// Also when the time came meanwhile.
#[test]
fn has_a_bot_go_on_after_hako_quit() {
    let (hako, hear) = runs();
    sets(&hako, &hear, "見て");
    drop(hear);
    let hako = hako.opened_again();
    hako.after(LATER);
    let (hear, due) = hako.begins();
    assert_eq!(prompts(&due), ["見て"]);
    // It broke off before it got to that.
    hako.happens(&hear, ENDED);
    let hako = hako.opened_again();
    hako.after(LATER);
    assert_eq!(hako.begins().1, due);
}

/// The user has it go on first with what broke off.
#[test]
fn waits_with_a_timer_until_the_bot_goes_on() {
    let hako = ready(&["s"]);
    let (hear, _) = busy(&hako, &["やあ"]);
    sets(&hako, &hear, "見て");
    hako.happens(&hear, cut_off());
    hako.after(LATER);
    assert_eq!(prompts(&hako.due()), ["見て"]);
    hako.asks_nothing();
}

#[test]
fn a_bot_that_is_deleted_does_not_go_on() {
    let hako = ready(&[]);
    let id = &hako.bot.id;
    hako.talks.sets_timer(id, Some(1), Some("見て".into()));
    assert!(hako.has_timer());
    hako.talks.delete(id).unwrap();
    assert!(!hako.after(LATER));
    hako.asks_nothing();
}

/// As it goes on with something else at that time.
#[test]
fn takes_back_what_the_bot_sets_anew_or_stops_before_it_got_to_it() {
    let (hako, hear) = runs();
    sets(&hako, &hear, "一");
    hako.happens(&hear, ENDED);
    hako.after(LATER);
    hako.due();
    hako.start();
    assert_eq!(prompts(&hako.due()), ["一"]);

    sets(&hako, &hear, "二");
    assert_eq!(hako.due(), []);
    hako.happens(&hear, ENDED);
    hako.after(LATER);
    assert_eq!(prompts(&hako.due()), ["二"]);
    hako.start();
    hako.due();
    hako.line(&hear, &set_for(0));
    assert_eq!(hako.due(), []);
}

/// Hako ended before it kept that, and the conversation has it.
#[test]
fn does_not_say_again_what_the_conversation_has() {
    // Also when it is read before Hako looks at the clock.
    for reads_first in [true, false] {
        let (hako, hear) = runs();
        sets(&hako, &hear, "見て");
        let line = json!({
            "type": "user",
            "uuid": hako.talks.of_timer(&hako.bot.id),
            "sessionId": "s",
            "timestamp": "2026-12-30T00:00:00Z",
            "origin": {"kind": "task-notification", "subkind": "scheduled-trigger"},
            "message": {"role": "user", "content": "見て"},
        });
        hako.log("s", &format!("{line}\n"));
        let hako = hako.opened_again();
        if reads_first {
            hako.talks.read_all().unwrap();
        }
        hako.after(LATER);
        hako.asks_nothing();
        assert!(!hako.has_timer());
    }
}
