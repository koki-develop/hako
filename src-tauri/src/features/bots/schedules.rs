//! What the Bots do at set times: which one is due when, on the clock of the Mac as it is
//! then. There is no next time anywhere that could be out of date after the user traveled.
//! Hako looks once a minute (`talks/schedules.rs`), and the words are in `words.rs`. No Tauri
//! types.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hako_runner::messages::{Day, When};
use jiff::Timestamp;
use jiff::civil::{Date, Time, Weekday};
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};

mod platform;

pub use platform::Awake;

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;

/// More than there are from one time to the next that is not of an interval.
const DAYS: i32 = 40;

/// It is in the file of its Bot, so a new field needs a default.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Schedule {
    pub id: String,
    pub name: String,
    /// What the Bot is to do.
    pub prompt: String,
    pub when: When,
    #[serde(default)]
    pub paused: bool,
    /// Up to when all of its times are done with, in milliseconds since 1970. An interval
    /// counts from there.
    pub since: i64,
    /// The last of its times, while the Bot did not read what came of that.
    #[serde(default)]
    pub due: Option<Came>,
}

/// It is there once at most. When the Bot read it, however that ends, it goes on as with
/// anything else that is said to it.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Came {
    /// The UUID that it is said with.
    pub id: String,
    /// In milliseconds since 1970.
    pub at: i64,
}

impl Schedule {
    /// Looks whether one of its times came, which gets this ID.
    pub fn look(&mut self, clock: &Clock, id: impl FnOnce() -> Option<String>) {
        if self.paused {
            return;
        }
        // The clock was wrong before. After less than that, no time comes twice.
        if self.since > clock.now + HOUR {
            self.since = clock.now;
        }
        let Some(at) = self.last(clock) else {
            return;
        };
        if self.due.as_ref().is_none_or(|due| due.at != at)
            && let Some(id) = id()
        {
            self.due = Some(Came { id, at });
            self.since = at;
        }
    }

    /// The last of its times that came and was not done with. A single one waits until it is
    /// done, whenever that was.
    fn last(&self, clock: &Clock) -> Option<i64> {
        let (now, since) = (clock.now, self.since);
        let at = match &self.when {
            When::Interval { minutes } => {
                let step = i64::from(*minutes) * MINUTE;
                return (now >= since + step).then(|| now - (now - since) % step);
            }
            When::Once { date, time } => {
                return clock.at(date.parse().ok()?, time).filter(|at| *at <= now);
            }
            when => (0..DAYS).find_map(|days| clock.on(when, -days).filter(|at| *at <= now)),
        };
        at.filter(|at| *at > since)
    }

    /// The next of its times.
    pub fn next(&self, clock: &Clock) -> Option<i64> {
        let now = clock.now;
        match &self.when {
            When::Interval { minutes } => {
                let step = i64::from(*minutes) * MINUTE;
                Some(now - (now - self.since) % step + step)
            }
            When::Once { date, time } => clock.at(date.parse().ok()?, time).filter(|at| *at > now),
            when => (0..DAYS).find_map(|days| clock.on(when, days).filter(|at| *at > now)),
        }
    }
}

pub fn to_next_minute() -> Duration {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let since = since.unwrap_or_default().as_millis() as i64;
    Duration::from_millis((MINUTE - since % MINUTE) as u64)
}

/// What time it is, and where.
pub struct Clock {
    /// In milliseconds since 1970.
    pub now: i64,
    zone: TimeZone,
}

impl Clock {
    /// jiff looks every five minutes whether the user is in another time zone.
    pub fn now() -> Clock {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        Clock {
            now: since.map_or(0, |since| since.as_millis() as i64),
            zone: TimeZone::system(),
        }
    }

    #[cfg(test)]
    pub fn of(at: &str, zone: &str) -> Clock {
        let zone = TimeZone::get(zone).unwrap();
        let at: jiff::civil::DateTime = at.parse().unwrap();
        let now = at.to_zoned_datetime(zone.clone()).unwrap().timestamp();
        Clock {
            now: now.as_millisecond(),
            zone,
        }
    }

    /// The time on this day. One that the clocks skip that day is as much later, and of one
    /// that is there twice it is the first, as calendars have it (RFC 5545).
    fn at(&self, date: Date, time: &str) -> Option<i64> {
        let at = date
            .to_datetime(read(time)?)
            .to_zoned_datetime(self.zone.clone());
        Some(at.ok()?.timestamp().as_millisecond())
    }

    /// When it is to be done this many days from now, if it is on that day.
    fn on(&self, when: &When, days: i32) -> Option<i64> {
        let today = self.here(self.now)?.date();
        let date = today.checked_add(jiff::Span::new().days(days)).ok()?;
        let time = match when {
            When::Daily { time } => time,
            When::Weekly { days, time } if days.contains(&day(date.weekday())) => time,
            When::Monthly { day, time } if date.day() == (*day).min(date.days_in_month()) => time,
            _ => return None,
        };
        self.at(date, time)
    }

    fn here(&self, at: i64) -> Option<jiff::ZonedDateTime> {
        Some(
            Timestamp::from_millisecond(at)
                .ok()?
                .to_zoned_datetime(self.zone.clone()),
        )
    }

    /// As in `2026-12-30T09:00`.
    pub fn written(&self, at: i64) -> String {
        let here = self.here(at);
        here.map_or(String::new(), |at| {
            at.strftime("%Y-%m-%dT%H:%M").to_string()
        })
    }

    /// The same as it is kept, or why it cannot be done then, for the Bot.
    pub fn check(&self, when: When) -> Result<When, String> {
        let time = |time: &str| {
            let read = read(time).ok_or(format!("{time} is not a time. It is as in 09:00."))?;
            Ok::<_, String>(read.strftime("%H:%M").to_string())
        };
        Ok(match when {
            When::Daily { time: at } => When::Daily { time: time(&at)? },
            When::Weekly { mut days, time: at } => {
                if days.is_empty() {
                    return Err("There is no day in days.".into());
                }
                days.sort();
                days.dedup();
                let time = time(&at)?;
                When::Weekly { days, time }
            }
            When::Monthly { day, time: at } => {
                if !(1..=31).contains(&day) {
                    return Err(format!("There is no day {day} in a month."));
                }
                let time = time(&at)?;
                When::Monthly { day, time }
            }
            When::Interval { minutes: 0 } => return Err("minutes is 1 or more.".into()),
            When::Interval { minutes } => When::Interval { minutes },
            When::Once { date, time: at } => {
                let time = time(&at)?;
                let read: Date = date
                    .parse()
                    .map_err(|_| format!("{date} is not a date. It is as in 2026-12-30."))?;
                if self.at(read, &time).is_none_or(|at| at <= self.now) {
                    let now = self.written(self.now);
                    return Err(format!("That is over. It is {now} now."));
                }
                let date = read.to_string();
                When::Once { date, time }
            }
        })
    }
}

fn read(time: &str) -> Option<Time> {
    Time::strptime("%H:%M", time).ok()
}

fn day(of: Weekday) -> Day {
    match of {
        Weekday::Monday => Day::Mon,
        Weekday::Tuesday => Day::Tue,
        Weekday::Wednesday => Day::Wed,
        Weekday::Thursday => Day::Thu,
        Weekday::Friday => Day::Fri,
        Weekday::Saturday => Day::Sat,
        Weekday::Sunday => Day::Sun,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKYO: &str = "Asia/Tokyo";
    const NEW_YORK: &str = "America/New_York";

    fn daily(time: &str) -> When {
        When::Daily { time: time.into() }
    }

    fn weekly(days: &[Day], time: &str) -> When {
        When::Weekly {
            days: days.into(),
            time: time.into(),
        }
    }

    fn monthly(day: i8) -> When {
        When::Monthly {
            day,
            time: "09:00".into(),
        }
    }

    fn once(date: &str, time: &str) -> When {
        When::Once {
            date: date.into(),
            time: time.into(),
        }
    }

    fn made(when: When, at: &Clock) -> Schedule {
        Schedule {
            id: "s".into(),
            name: "a".into(),
            prompt: "b".into(),
            when,
            paused: false,
            since: at.now,
            due: None,
        }
    }

    /// Which time came, on the clock there.
    fn looks(schedule: &mut Schedule, clock: &Clock) -> Option<String> {
        schedule.due = None;
        schedule.look(clock, || Some("u".into()));
        Some(clock.written(schedule.due.as_ref()?.at))
    }

    #[test]
    fn comes_at_each_of_its_times() {
        // A Wednesday.
        let start = "2026-12-30T10:00";
        for (when, times) in [
            (daily("09:00"), ["2026-12-31T09:00", "2027-01-01T09:00"]),
            (daily("10:30"), ["2026-12-30T10:30", "2026-12-31T10:30"]),
            (
                weekly(&[Day::Mon, Day::Wed], "09:00"),
                ["2027-01-04T09:00", "2027-01-06T09:00"],
            ),
            (monthly(30), ["2027-01-30T09:00", "2027-02-28T09:00"]),
            (monthly(31), ["2026-12-31T09:00", "2027-01-31T09:00"]),
            (monthly(1), ["2027-01-01T09:00", "2027-02-01T09:00"]),
            (
                When::Interval { minutes: 90 },
                ["2026-12-30T11:30", "2026-12-30T13:00"],
            ),
        ] {
            let mut clock = Clock::of(start, TOKYO);
            let mut schedule = made(when, &clock);
            assert_eq!(looks(&mut schedule, &clock), None);
            for time in times {
                let next = schedule.next(&clock).unwrap();
                assert_eq!(clock.written(next), time);
                clock.now = next - 1;
                assert_eq!(looks(&mut schedule, &clock), None, "{time}");
                clock.now = next;
                assert_eq!(looks(&mut schedule, &clock).as_deref(), Some(time));
                clock.now = next + MINUTE;
                assert_eq!(looks(&mut schedule, &clock), None, "{time}");
            }
        }
    }

    /// Hako was closed, or the Mac slept. Only the last one is to be made up for.
    #[test]
    fn comes_once_after_several_of_its_times() {
        for (when, last) in [
            (daily("09:00"), "2027-01-03T09:00"),
            (weekly(&[Day::Thu, Day::Fri], "09:00"), "2027-01-01T09:00"),
            (When::Interval { minutes: 45 }, "2027-01-03T10:45"),
        ] {
            let mut schedule = made(when, &Clock::of("2026-12-30T10:00", TOKYO));
            let clock = Clock::of("2027-01-03T11:00", TOKYO);
            assert_eq!(looks(&mut schedule, &clock).as_deref(), Some(last));
            assert_eq!(looks(&mut schedule, &clock), None);
        }
    }

    #[test]
    fn has_the_last_one_alone_while_the_bot_did_not_read_it() {
        let mut clock = Clock::of("2026-12-30T10:00", TOKYO);
        let mut schedule = made(When::Interval { minutes: 10 }, &clock);
        let mut look = |after: i64, id: &str| {
            clock.now += after * MINUTE;
            schedule.look(&clock, || Some(id.into()));
            let due = schedule.due.clone().unwrap();
            (due.id, clock.written(due.at))
        };
        let is = |id: &str, at: &str| (id.to_string(), at.to_string());
        assert_eq!(look(10, "1"), is("1", "2026-12-30T10:10"));
        assert_eq!(look(1, "2"), is("1", "2026-12-30T10:10"));
        assert_eq!(look(9, "3"), is("3", "2026-12-30T10:20"));
    }

    #[test]
    fn a_single_one_waits_until_it_is_done() {
        let mut clock = Clock::of("2026-12-30T10:00", TOKYO);
        let mut schedule = made(once("2026-12-31", "09:00"), &clock);
        assert_eq!(looks(&mut schedule, &clock), None);
        clock.now += 5 * 24 * HOUR;
        schedule.paused = true;
        assert_eq!(looks(&mut schedule, &clock), None);
        // The user has it go on once it is over.
        schedule.paused = false;
        schedule.since = clock.now;
        let at = Some("2026-12-31T09:00".into());
        assert_eq!(looks(&mut schedule, &clock), at);
        // It has the same ID as long as it waits.
        schedule.look(&clock, || panic!());
        assert_eq!(schedule.next(&clock), None);
    }

    #[test]
    fn goes_by_where_the_user_is() {
        let mut schedule = made(daily("09:00"), &Clock::of("2026-12-30T10:00", TOKYO));
        let mut clock = Clock::of("2026-12-30T08:59", NEW_YORK);
        assert_eq!(looks(&mut schedule, &clock), None);
        clock.now += MINUTE;
        let at = Some("2026-12-30T09:00".into());
        assert_eq!(looks(&mut schedule, &clock), at);
    }

    /// At 2:00 it is 3:00 on 2027-03-14, and at 2:00 it is 1:00 again on 2027-11-07.
    #[test]
    fn comes_once_on_the_days_that_the_clocks_change() {
        let mut schedule = made(daily("02:30"), &Clock::of("2027-03-13T12:00", NEW_YORK));
        let mut clock = Clock::of("2027-03-14T01:59", NEW_YORK);
        assert_eq!(looks(&mut schedule, &clock), None);
        clock.now += 31 * MINUTE;
        let at = Some("2027-03-14T03:30".into());
        assert_eq!(looks(&mut schedule, &clock), at);
        clock.now += 23 * HOUR - MINUTE;
        assert_eq!(looks(&mut schedule, &clock), None);

        let mut schedule = made(daily("01:30"), &Clock::of("2027-11-06T12:00", NEW_YORK));
        let mut clock = Clock::of("2027-11-07T01:30", NEW_YORK);
        let at = Some("2027-11-07T01:30".into());
        assert_eq!(looks(&mut schedule, &clock), at);
        clock.now += HOUR;
        assert_eq!(looks(&mut schedule, &clock), None);
    }

    #[test]
    fn comes_neither_twice_nor_never_when_the_clock_goes_back() {
        let mut clock = Clock::of("2026-12-30T09:00", TOKYO);
        let mut schedule = made(daily("09:00"), &Clock::of("2026-12-29T10:00", TOKYO));
        assert!(looks(&mut schedule, &clock).is_some());
        clock.now -= MINUTE;
        assert_eq!(looks(&mut schedule, &clock), None);
        clock.now += MINUTE;
        assert_eq!(looks(&mut schedule, &clock), None);

        // It was wrong by years.
        clock.now -= 3 * 365 * 24 * HOUR;
        assert_eq!(looks(&mut schedule, &clock), None);
        clock.now += 24 * HOUR;
        assert!(looks(&mut schedule, &clock).is_some());
    }

    #[test]
    fn takes_only_what_can_be_done() {
        let clock = Clock::of("2026-12-30T10:00", TOKYO);
        for when in [
            daily("25:00"),
            daily("9"),
            daily(""),
            weekly(&[], "09:00"),
            weekly(&[Day::Mon], "x"),
            monthly(0),
            monthly(32),
            When::Interval { minutes: 0 },
            once("2026-02-30", "09:00"),
            once("12/31", "09:00"),
            once("2026-12-30", "10:00"),
            once("2026-12-29", "11:00"),
        ] {
            assert!(clock.check(when.clone()).is_err(), "{when:?}");
        }
        for (when, kept) in [
            (daily("9:05"), daily("09:05")),
            (
                weekly(&[Day::Sun, Day::Mon, Day::Sun], "00:00"),
                weekly(&[Day::Mon, Day::Sun], "00:00"),
            ),
            (monthly(31), monthly(31)),
            (When::Interval { minutes: 1 }, When::Interval { minutes: 1 }),
            (once("2026-12-30", "10:01"), once("2026-12-30", "10:01")),
        ] {
            assert_eq!(clock.check(when), Ok(kept));
        }
    }
}
