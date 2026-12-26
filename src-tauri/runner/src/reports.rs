//! What a Bot is told of its workers. It is text in the conversation of the Bot, as
//! that is all there is to say something to Claude Code with, and Hako finds it there
//! again to show it. So how it is written and how it is read are both in here.

use std::fmt::Write;
use std::path::PathBuf;

use crate::messages::Worker;

pub const DONE: &str = "done";
pub const FAILED: &str = "failed";
pub const NOT_STARTED: &str = "not started";

/// How a worker is that was in the middle of its work, or ran into what the Bot
/// would run into too. Neither goes on before the user says so.
pub const CUT_OFF: &str = "cut off";
pub const REFUSED: &str = "usage limit or signed out";
pub const STOPPED: &str = "stopped by the user";
/// Of something it asked for. It does nothing until it is told what else to do.
pub const NOT_ALLOWED: &str = "not allowed by the user";
/// In the middle of its work, or before it answered to something.
pub const HALTED: &str = "stopped by a hook of the user";
/// It did not get what the Bot said, and does whatever it did before.
pub const BLOCKED: &str = "message blocked by a hook of the user";

/// What is before why a Claude Code ended that nobody stopped. A worker is cut off too
/// when Hako is closed, and nothing else tells the two apart.
const BY_ITSELF: &str = "Claude Code ended by itself: ";

const START: &str = "<worker id=\"w";
const END: &str = "\n</worker>";
const ROSTER: (&str, &str) = ("<workers>\n", "</workers>");

/// Something of a worker that is worth a line in the conversation of its Bot.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    /// Which one of the text it is, from 0, with those that are not worth a line.
    pub at: usize,
    pub worker: u64,
    pub how: How,
    /// What the worker said, or what went wrong.
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    Done,
    Failed,
    /// The user did not allow what it asked for, or a hook of theirs stopped it.
    NotAllowed,
}

/// What a Bot is told of a worker.
pub fn write(is: &Worker, state: &str, logs: &[PathBuf], notes: &[String], text: &str) -> String {
    let mut whole = format!(
        "{START}{}\" title=\"{}\" state=\"{state}\" folder=\"{}\">\n",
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
    let _ = write!(whole, "{}{END}", inside(text));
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
    while let Some((_, element)) = rest.split_once(START) {
        let Some((tag, inner)) = split_tag(element) else {
            break;
        };
        let Some((inner, after)) = inner.split_once(END) else {
            break;
        };
        rest = after;
        let worker = tag.split('"').next().and_then(|number| number.parse().ok());
        let text = without_notes(inner);
        if let (Some(worker), Some(how)) = (worker, how(state(tag), text)) {
            let text = text
                .replace("<\\/worker", "</worker")
                .replace("<\\/note", "</note");
            reports.push(Report {
                at,
                worker,
                how,
                text,
            });
        }
        at += 1;
    }
    reports
}

fn how(state: &str, text: &str) -> Option<How> {
    match state {
        DONE => Some(How::Done),
        FAILED | NOT_STARTED | BLOCKED => Some(How::Failed),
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
fn state(tag: &str) -> &str {
    let mut parts = tag.split('"').skip(1);
    while let (Some(name), Some(value)) = (parts.next(), parts.next()) {
        if name == " state=" {
            return value;
        }
    }
    ""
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

/// Text that cannot end the tag it is in.
fn inside(text: &str) -> String {
    text.replace("</worker", "<\\/worker")
        .replace("</note", "<\\/note")
}

fn attribute(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('\n', " ")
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
            worker,
            how,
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
            (BLOCKED, "a", Some(How::Failed)),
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
}
