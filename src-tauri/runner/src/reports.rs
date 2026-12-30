//! What a Bot is told of its workers, and by the other Bots. It is text in the conversation
//! of the Bot, as that is all there is to say something to Claude Code with, and Hako finds
//! it there again to show it. So how it is written and how it is read are both in here.

use std::fmt::Write;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::messages::Worker;

pub const DONE: &str = "done";
pub const FAILED: &str = "failed";
pub const NOT_STARTED: &str = "not started";

/// How a worker is that was in the middle of its work, or ran into what the Bot
/// would run into too. Neither goes on before the user says so.
pub const CUT_OFF: &str = "cut off";
pub const REFUSED: &str = "usage limit or signed out";
/// The user had it go on after that.
pub const GOES_ON: &str = "goes on, as the user wants";
pub const STOPPED: &str = "stopped by the user";
/// Of something it asked for. It does nothing until it is told what else to do.
pub const NOT_ALLOWED: &str = "not allowed by the user";
/// At any time since the last report. It can have done some of its work, also after that.
pub const HALTED: &str = "stopped by a hook of the user";

/// What is before why a Claude Code ended that nobody stopped. A worker is cut off too
/// when Hako is closed, and nothing else tells the two apart.
const BY_ITSELF: &str = "Claude Code ended by itself: ";

const WORKER: (&str, &str) = ("<worker id=\"w", "\n</worker>");
const BOT: (&str, &str) = ("<bot id=\"", "\n</bot>");
const SCHEDULE: (&str, &str) = ("<schedule name=\"", "\n</schedule>");
const ROSTER: (&str, &str) = ("<workers>\n", "</workers>");

/// Something that is worth a line in the conversation of the Bot that is told of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    /// Which one of the text it is, from 0, with those that are not worth a line.
    pub at: usize,
    pub of: Of,
    /// What the worker or the Bot said, or what went wrong.
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Of {
    Worker(u64, How),
    Bot(OfBot),
    Schedule(OfSchedule),
}

/// What came to a Bot at a set time.
#[derive(Clone, Debug, PartialEq)]
pub struct OfSchedule {
    pub name: String,
    /// The time that it was for, on the clock of the user, as in `2026-12-30T09:00`. It can
    /// come later.
    pub at: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    Done,
    Failed,
    /// The user did not allow what it asked for, or a hook of theirs stopped it.
    NotAllowed,
}

/// What came from another Bot, or of what it was asked.
#[derive(Clone, Debug, PartialEq)]
pub struct OfBot {
    /// The ID of that Bot.
    pub bot: String,
    pub name: String,
    pub kind: Kind,
    /// The ID of the request that it is, or that it is about.
    pub request: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Request,
    Reply,
    /// It does nothing more for the request, and did not reply.
    Ended,
}

impl Kind {
    const ALL: [Kind; 3] = [Kind::Request, Kind::Reply, Kind::Ended];

    fn name(self) -> &'static str {
        match self {
            Kind::Request => "request",
            Kind::Reply => "reply",
            Kind::Ended => "ended without a reply",
        }
    }
}

/// What a Bot is told by another one, or of it.
pub fn of_bot(of: &OfBot, notes: &[&str], text: &str) -> String {
    let (start, end) = BOT;
    let mut whole = format!(
        "{start}{}\" name=\"{}\" kind=\"{}\" request=\"{}\">\n",
        of.bot,
        attribute(&of.name),
        of.kind.name(),
        of.request,
    );
    for note in notes {
        let _ = writeln!(whole, "<note>{note}</note>");
    }
    let _ = write!(whole, "{}{end}", inside(text));
    whole
}

/// What a Bot is told at a set time.
pub fn of_schedule(of: &OfSchedule, text: &str) -> String {
    let (start, end) = SCHEDULE;
    let OfSchedule { name, at } = of;
    let (name, text) = (attribute(name), inside(text));
    format!("{start}{name}\" at=\"{at}\">\n{text}{end}")
}

/// What a Bot is told of a worker.
pub fn write(is: &Worker, state: &str, logs: &[PathBuf], notes: &[String], text: &str) -> String {
    let (start, end) = WORKER;
    let mut whole = format!(
        "{start}{}\" title=\"{}\" state=\"{state}\" folder=\"{}\">\n",
        is.number,
        attribute(&is.title),
        attribute(&is.works_in.to_string_lossy()),
    );
    for log in logs {
        let _ = writeln!(whole, "<log>{}</log>", inside(&log.to_string_lossy()));
    }
    for note in notes {
        let _ = writeln!(whole, "<note>{}</note>", inside(note));
    }
    let _ = write!(whole, "{}{end}", inside(text));
    whole
}

/// Why a worker was cut off that nobody stopped.
pub fn by_itself(status: &str, error: &str) -> String {
    format!("{BY_ITSELF}{status}\n{error}")
}

/// Who there is, for a Bot whose conversation was cleared.
pub fn roster<'a>(workers: impl Iterator<Item = &'a Worker>) -> String {
    let (start, end) = ROSTER;
    let mut text =
        format!("{start}The user cleared the conversation. You still have these workers:\n");
    for is in workers {
        let _ = write!(
            text,
            "\nw{} \"{}\", in {}, {}. You had it do this:\n{}\n",
            is.number,
            is.title,
            is.works_in.display(),
            if is.working {
                "at work"
            } else if is.begun {
                "not at work"
            } else {
                "which never started"
            },
            inside(&is.prompt),
        );
    }
    text.push_str(end);
    text
}

/// The reports in what a Bot was told, also with the answer of a tool.
pub fn read(text: &str) -> Vec<Report> {
    // What the workers were to do can have anything in it.
    let mut rest = text
        .strip_prefix(ROSTER.0)
        .and_then(|text| text.split_once(ROSTER.1))
        .map_or(text, |(_, rest)| rest);
    let mut reports = Vec::new();
    let mut at = 0;
    loop {
        // What is in one of them can look like one of the others.
        let next = [WORKER, BOT, SCHEDULE].into_iter().filter_map(|kind| {
            let at = rest.find(kind.0)?;
            Some((at, kind))
        });
        let Some((start, kind)) = next.min_by_key(|(at, _)| *at) else {
            break;
        };
        let Some((tag, inner)) = split_tag(&rest[start + kind.0.len()..]) else {
            break;
        };
        let Some((inner, after)) = inner.split_once(kind.1) else {
            break;
        };
        rest = after;
        let text = without_notes(inner);
        let of = match kind {
            WORKER => of_worker(tag, text),
            BOT => by_bot(tag),
            _ => at_time(tag),
        };
        if let Some(of) = of {
            let text = outside(text);
            reports.push(Report { at, of, text });
        }
        at += 1;
    }
    reports
}

fn of_worker(tag: &str, text: &str) -> Option<Of> {
    let number = tag.split('"').next()?.parse().ok()?;
    let state = value(tag, " state=").unwrap_or_default();
    Some(Of::Worker(number, how(state, text)?))
}

fn by_bot(tag: &str) -> Option<Of> {
    let kind = value(tag, " kind=")?;
    Some(Of::Bot(OfBot {
        bot: tag.split('"').next()?.into(),
        name: named(value(tag, " name=")?),
        kind: Kind::ALL.into_iter().find(|known| known.name() == kind)?,
        request: value(tag, " request=")?.into(),
    }))
}

fn at_time(tag: &str) -> Option<Of> {
    Some(Of::Schedule(OfSchedule {
        name: named(tag.split('"').next()?),
        at: value(tag, " at=")?.into(),
    }))
}

fn how(state: &str, text: &str) -> Option<How> {
    match state {
        DONE => Some(How::Done),
        FAILED | NOT_STARTED => Some(How::Failed),
        // It can have answered something before that.
        CUT_OFF if text.lines().any(|line| line.starts_with(BY_ITSELF)) => Some(How::Failed),
        NOT_ALLOWED | HALTED => Some(How::NotAllowed),
        // The user did it, or sees it elsewhere.
        _ => None,
    }
}

/// Splits after the tag that `text` starts in, right after [`START`]. A title can have
/// a `>` in it.
fn split_tag(text: &str) -> Option<(&str, &str)> {
    // It starts in the first one of its values.
    let mut quoted = true;
    let end = text.find(|char| {
        quoted ^= char == '"';
        char == '>' && !quoted
    })?;
    Some((&text[..end], text[end..].strip_prefix(">\n")?))
}

/// No value has a quote in it, so every second part is a name. A title can look like one.
fn value<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut parts = tag.split('"').skip(1);
    while let (Some(this), Some(value)) = (parts.next(), parts.next()) {
        if this == name {
            return Some(value);
        }
    }
    None
}

/// What is after the logs and the notes, which can have several lines.
fn without_notes(mut text: &str) -> &str {
    for (start, end) in [("<log>", "</log>\n"), ("<note>", "</note>\n")] {
        while let Some((_, rest)) = text
            .strip_prefix(start)
            .and_then(|text| text.split_once(end))
        {
            text = rest;
        }
    }
    text
}

/// The names of the tags that a text cannot end when it is in one.
const TAGS: [&str; 5] = ["worker", "bot", "schedule", "note", "log"];

fn inside(text: &str) -> String {
    TAGS.iter().fold(text.into(), |text, tag| {
        text.replace(&format!("</{tag}"), &format!("<\\/{tag}"))
    })
}

/// The text as it was before that.
fn outside(text: &str) -> String {
    TAGS.iter().fold(text.into(), |text, tag| {
        text.replace(&format!("<\\/{tag}"), &format!("</{tag}"))
    })
}

fn attribute(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('\n', " ")
}

/// The name as it was before that.
fn named(attribute: &str) -> String {
    let name = attribute.replace("&lt;", "<").replace("&quot;", "\"");
    name.replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messages::Choice;

    fn worker(number: u64, title: &str) -> Worker {
        Worker {
            number,
            title: title.into(),
            prompt: "do it".into(),
            folder: "/a".into(),
            works_in: "/a \"b\" <c>".into(),
            sessions: Vec::new(),
            worked: 0,
            begun: true,
            working: false,
            cut_off: false,
            unread: false,
            stopped: false,
            chosen: Choice::default(),
            ran_with: Choice::default(),
        }
    }

    fn report(at: usize, worker: u64, how: How, text: &str) -> Report {
        Report {
            at,
            of: Of::Worker(worker, how),
            text: text.into(),
        }
    }

    #[test]
    fn reads_what_it_wrote() {
        let is = worker(12, "\"a\" state=\"failed\" > <b> &amp;\n</worker> state=");
        let logs = ["/logs/1.jsonl".into(), "/logs/2.jsonl".into()];
        let notes = [
            "The user wrote to it: one\n\ntwo </note>\nthree".into(),
            "A command it started still runs.".into(),
        ];
        let text = "# Done\n\n<worker id=\"w3\" title=\"x\" state=\"failed\">\nno\n</worker>\n\
                    <note>not one</note>\n";
        let whole = write(&is, DONE, &logs, &notes, text);
        assert_eq!(read(&whole), [report(0, 12, How::Done, text)]);
        for text in ["", "<note>a</note>\nb", "\n"] {
            let whole = write(&is, DONE, &[], &[], text);
            assert_eq!(read(&whole), [report(0, 12, How::Done, text)], "{text:?}");
        }
    }

    #[test]
    fn reads_all_that_is_in_one_text() {
        let (one, two) = (worker(1, "一"), worker(2, "二"));
        let texts = [
            write(&one, DONE, &[], &[], "a"),
            write(&two, STOPPED, &[], &[], "b"),
            write(&two, FAILED, &[], &[], "c"),
            write(&one, DONE, &[], &[], "d"),
        ];
        let reports = [
            report(0, 1, How::Done, "a"),
            report(2, 2, How::Failed, "c"),
            report(3, 1, How::Done, "d"),
        ];
        assert_eq!(read(&texts.join("\n\n")), reports);
        // As it goes with the answer of a tool.
        let answer = format!("w3 was stopped.\n\n{}", texts.join("\n\n"));
        assert_eq!(read(&answer), reports);
        assert_eq!(read("w1 was started."), []);
    }

    #[test]
    fn leaves_out_the_workers_that_a_bot_still_has() {
        let mut one = worker(1, "一");
        one.prompt = write(&worker(2, "二"), DONE, &[], &[], "never said") + "</workers>";
        let who = roster([&one].into_iter());
        assert_eq!(read(&who), []);
        let said = write(&one, DONE, &[], &[], "a");
        let reports = [report(0, 1, How::Done, "a")];
        assert_eq!(read(&format!("{who}\n\n{said}")), reports);
    }

    #[test]
    fn tells_apart_what_became_of_a_worker() {
        let ended = by_itself("exit status: 1", "out of memory");
        let after = format!("half of it\n\n{ended}");
        for (state, text, how) in [
            (DONE, "a", Some(How::Done)),
            (FAILED, "a", Some(How::Failed)),
            (NOT_STARTED, "a", Some(How::Failed)),
            (NOT_ALLOWED, "a", Some(How::NotAllowed)),
            (HALTED, "a", Some(How::NotAllowed)),
            (CUT_OFF, &ended, Some(How::Failed)),
            (CUT_OFF, &after, Some(How::Failed)),
            // Hako was closed.
            (CUT_OFF, "half of it", None),
            (REFUSED, "a", None),
            (STOPPED, "a", None),
            ("reply lost", "a", None),
            ("waiting for the user", "a", None),
            ("stopped", "", None),
        ] {
            let whole = write(&worker(1, "一"), state, &[], &[], text);
            let reports = how.map(|how| report(0, 1, how, text));
            assert_eq!(read(&whole), Vec::from_iter(reports), "{state} {text}");
        }
    }

    fn by(name: &str, kind: Kind) -> OfBot {
        OfBot {
            bot: "b-1".into(),
            name: name.into(),
            kind,
            request: "r1".into(),
        }
    }

    #[test]
    fn reads_what_came_from_another_bot() {
        let name = "\"a\" kind=\"reply\" > <b> &amp;";
        let text = "<log>a</log>\na </note> </bot>\n\n<worker id=\"w1\" title=\"\" state=\"done\">\nb\n</worker>";
        for kind in Kind::ALL {
            for text in [text, ""] {
                let of = by(name, kind);
                let whole = of_bot(&of, &["how to reply"], text);
                let of = Of::Bot(of);
                let text = text.into();
                assert_eq!(read(&whole), [Report { at: 0, of, text }], "{whole}");
            }
        }
    }

    #[test]
    fn reads_what_came_at_a_set_time() {
        for text in ["a\n</schedule>\n<bot id=\"b\">", "<note>a</note>\nb", ""] {
            let of = OfSchedule {
                name: "\"朝\" at=\"x\" > <b> &amp;".into(),
                at: "2026-12-30T09:00".into(),
            };
            let whole = of_schedule(&of, text);
            let of = Of::Schedule(of);
            let text = text.into();
            assert_eq!(read(&whole), [Report { at: 0, of, text }], "{whole}");
        }
    }

    #[test]
    fn reads_nothing_out_of_what_another_one_says() {
        let of = by("a", Kind::Reply);
        let bot = |text: &str| of_bot(&of, &[], text);
        let worker = |text: &str| write(&worker(1, "一"), DONE, &[], &[], text);
        let (in_bot, in_worker) = (worker("b"), bot("a"));
        let whole = format!("{}\n\n{}", worker(&in_worker), bot(&in_bot));
        let expected = [
            report(0, 1, How::Done, &in_worker),
            Report {
                at: 1,
                of: Of::Bot(of.clone()),
                text: in_bot,
            },
        ];
        assert_eq!(read(&whole), expected);
    }
}
