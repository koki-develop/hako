//! What the list of the Bots shows of each, and the notices that come of it.

use std::collections::HashSet;
use std::{io, mem};

use super::super::bot::Bot;
use super::super::conversation::Conversation;
use super::super::news::{self, Came};
use super::super::notices::{self, Notice};
use super::super::words;
use super::workers::{self, bot_of};
use super::{All, FIRST, Listed, Row, SIGN_IN_TIME, SignIn, Stage, State, Talk, Talks, Told};

/// What the list and the notices say of what a hook held back.
const NOT_SENT: &str = "送信できませんでした。";

const NOT_SENT_TO_WORKER: &str = "ワーカーに送信できませんでした。";

impl Talks {
    /// What the list shows of each Bot. The last thing one said comes later, as
    /// [`Told::Row`], when its conversation is yet to be read ([`Talks::read_all`]).
    pub fn rows(&self) -> io::Result<Vec<Row>> {
        let bots = match self.0.bots.all()? {
            Some(bots) => bots,
            None => vec![self.0.bots.make(FIRST, 0, "")?],
        };
        let all = self.lock();
        let row = |bot: Bot| match all.list.get(&bot.id) {
            Some(listed) => listed.row.clone(),
            None => row(&bot),
        };
        let is_there = |bot: &Bot| !all.deleting.contains_key(&bot.id);
        Ok(bots.into_iter().filter(is_there).map(row).collect())
    }

    /// Tells the user of what broke off when Hako ended the last time, without them opening
    /// the window for it. Nothing goes on by itself.
    pub fn tell_of_unfinished(&self) -> io::Result<()> {
        for bot in self.0.bots.all()?.unwrap_or_default() {
            if bot.unfinished.values().any(|knows| !knows)
                && let Err(error) = self.read(&bot.id)
            {
                log::error!("failed to read the conversation of a Bot: {error}");
            }
        }
        Ok(())
    }

    /// Whether the list shows the workers of a Bot, from now on.
    pub fn expand(&self, bot: &str, expanded: bool) {
        // First, as it can be read just now ([`Talks::read`]).
        self.write(bot, |bot| bot.expanded = expanded);
        if let Some(listed) = self.lock().list.get_mut(bot) {
            listed.row.expanded = expanded;
            // The page can have been told something else of it since.
            (self.0.tell)(bot, Told::Row(listed.row.clone()));
        }
    }

    /// The Bots that are at something for the user, or have a worker that is, also while it
    /// waits for an answer. In the order of the list.
    pub fn at_work(&self) -> Vec<Row> {
        let all = self.lock();
        let talks = all.talks.iter();
        let at_work = talks.filter(|(_, talk)| talk.runs_something() || talk.is_at_work());
        let bots: HashSet<_> = at_work.map(|(id, _)| bot_of(id)).collect();
        let listed = bots.into_iter().filter_map(|bot| all.list.get(bot));
        let mut rows: Vec<_> = listed.map(|listed| listed.row.clone()).collect();
        rows.sort_by(|one, other| one.id.cmp(&other.id));
        rows
    }

    pub fn is_any_at_work(&self) -> bool {
        !self.at_work().is_empty()
    }

    /// Whether something is on its way that the next Hako would have to begin anew, or could
    /// not show any more. What a Bot is at goes on there ([`Talks::hand_on`]).
    pub fn is_any_busy(&self) -> bool {
        let all = self.lock();
        let is_preparing = |talk: &Talk| talk.stage == Stage::Preparing;
        let signs_in = |signing_in: &SignIn| signing_in.since.elapsed() < SIGN_IN_TIME;
        !all.deleting.is_empty()
            || all.checking > 0
            || all.signing_in.as_ref().is_some_and(signs_in)
            || all.talks.values().any(is_preparing)
    }

    /// Tells what is different in the list, now that something of a Bot or one of its
    /// workers is, or the user looks at something else.
    pub(super) fn list(&self, all: &mut All, bot: &str) {
        let All {
            talks, list, view, ..
        } = all;
        let left = workers::left(bot, talks);
        let trouble = workers::why_left(&left).cloned();
        let (Some(talk), Some(listed)) = (talks.get_mut(bot), list.get_mut(bot)) else {
            return;
        };
        // What another Hako had it show stays so until its conversation is read.
        if talk.conversation.is_none() {
            return;
        }
        let state = talk.state();
        talk.of_workers = trouble;
        let now = talk.state();
        if now != state && view.shows(bot) && talk.conversation.is_some() {
            (self.0.tell)(bot, Told::Now(now.clone()));
        }

        let talk = &talks[bot];
        let workers = workers::of(bot, talks);
        if workers::ask(&workers, &mut listed.asking) && view.shows(bot) {
            (self.0.tell)(bot, Told::Asking(listed.asking.clone()));
        }
        let known = workers::known(&workers);
        if listed.known != known {
            listed.known = known;
            if view.shows(bot) {
                (self.0.tell)(bot, Told::Known(listed.known.clone()));
            }
        }

        let row = listed.row.clone();
        let conversation = talk.conversation.as_ref();
        let trouble = conversation.and_then(Conversation::trouble);
        let trouble = talk.failure.as_ref().or(trouble);
        let held_up = talk.held_up.as_ref().map(|holdup| &holdup.short);
        let shown = match &now {
            State::Failed(shown) if !shown.short.is_empty() => Some(shown),
            _ => trouble,
        };
        let short = held_up.or(shown.map(|trouble| &trouble.short));
        listed.row.says = match (talk.asks.first(), short) {
            (Some(asks), _) => asks.sentence.clone(),
            (None, Some(short)) => short.to_string(),
            (None, None) => conversation.map_or(String::new(), Conversation::last_words),
        };
        // As its conversation has it, so that the question is there wherever the list says so.
        listed.row.asks = matches!(now, State::Asks(_));
        listed.row.at_work = talk.is_at_work() && talk.asks.is_empty();
        // One that cannot go on does not do so once the reply is there.
        listed.row.awaits = !talk.awaits.is_empty() && talk.failure.is_none();
        listed.row.workers = workers::rows(&workers);
        let sees = |id: &str| view.in_front && view.shows(id);
        let asks = talk.asks.iter().map(|asks| (asks.id.clone(), sees(bot)));
        // The user answers them in either conversation.
        let of_workers = listed.asking.iter().map(|asking| {
            let id = format!("{}/{}", asking.worker, asking.question.id);
            (id, sees(bot) || sees(&asking.worker))
        });
        let held = talk.held.iter().map(|held| (held.id(bot), sees(bot)));
        // It goes back to the conversation with the worker.
        let of_each = workers.iter().filter_map(|(id, _, talk)| {
            // One that is stopped is not in the list any more.
            if talk.is_over() {
                return None;
            }
            let held = talk.held.as_ref()?;
            Some((held.id(id), sees(id)))
        });
        let at_work = talk.is_at_work();
        let words = conversation.map_or(0, Conversation::words);
        let came = listed.news.look(news::Now {
            seen: sees(bot),
            at_work,
            failed: talk.failure.is_some(),
            stopped: talk.stopped || all.is_ending,
            words,
            new: conversation.map_or(0, |of| of.new_among(listed.news.unknown_of(words))),
            asks: asks.chain(of_workers).collect(),
            held: held.chain(of_each).collect(),
        });
        let held = listed.held(talk);
        listed.row.says = match (talk.asks.first(), held.or(short.map(|short| &**short))) {
            (Some(asks), _) => asks.sentence.clone(),
            (None, Some(short)) => short.into(),
            (None, None) => conversation.map_or(String::new(), Conversation::last_words),
        };
        listed.row.unread = listed.news.is_any_but_asks();
        // What keeps it from going on comes as words too.
        let answered = came.said > 0 && !came.broke_off && trouble.is_none();
        for told in listed.notices(&came, talk) {
            (self.0.notify)(told);
        }
        for id in workers::with(bot, talks) {
            if let Some(talk) = talks.get_mut(&id) {
                talk.stopped &= talk.is_at_work();
            }
        }
        let is_kept = listed.news.is_kept();
        if mem::replace(&mut listed.is_kept, is_kept) != is_kept {
            self.write(bot, |bot| bot.unread = is_kept);
        }
        if listed.row != row {
            (self.0.tell)(bot, Told::Row(listed.row.clone()));
        }
        if answered {
            (self.0.tell)(bot, Told::Answered);
        }
    }
}

impl Listed {
    /// What the list says of what a hook held back. The Bot itself is the `talk`. Once the
    /// user saw it, it is not said of one that is at work, which looks as if that failed,
    /// nor of a worker, which has it in its own conversation.
    fn held(&self, talk: &Talk) -> Option<&'static str> {
        let own = talk.held.as_ref().map(|held| held.id(&self.row.id));
        let mut unseen = self.news.held();
        match own {
            Some(own) if !talk.is_at_work() || unseen.any(|id| id == own) => Some(NOT_SENT),
            _ => self.news.held().next().map(|_| NOT_SENT_TO_WORKER),
        }
    }

    /// What the notices say of what came. The Bot itself is the `talk`.
    fn notices(&self, came: &Came, talk: &Talk) -> Vec<notices::Told> {
        let bot = &self.row.id;
        let question = |id: &String| notices::of_question(bot, id);
        let words = came.seen.then(|| notices::of_words(bot));
        let over: Vec<_> = words
            .into_iter()
            .chain(came.over.iter().map(question))
            .collect();
        let mut told = Vec::new();
        if !over.is_empty() {
            told.push(notices::Told::Over(over));
        }
        let mut say = |id, body: String| {
            if !body.is_empty() {
                let title = self.row.name.clone();
                told.push(notices::Told::New(Notice { id, title, body }));
            }
        };
        // When it broke off, what it said was not the end of it.
        let last = match (&talk.failure, &talk.conversation) {
            (Some(trouble), _) if came.broke_off => trouble.short.to_string(),
            (_, Some(conversation)) if came.said > 0 => conversation.last_line(came.said),
            _ => String::new(),
        };
        say(notices::of_words(bot), last);
        let own = talk.asks.iter();
        let own = own.map(|asks| (asks.id.clone(), words::notice(&asks.about)));
        let of_workers = self.asking.iter().map(|asking| {
            let id = format!("{}/{}", asking.worker, asking.question.id);
            let notice = words::notice_of_worker(&asking.title, &asking.question.about);
            (id, notice)
        });
        for (id, notice) in own.chain(of_workers) {
            if came.asks.contains(&id) {
                say(question(&id), notice);
            }
        }
        for id in &came.held {
            let own = talk.held.as_ref().map(|held| held.id(bot));
            let is_own = own.as_ref() == Some(id);
            let body = if is_own { NOT_SENT } else { NOT_SENT_TO_WORKER };
            say(question(id), body.into());
        }
        told
    }
}

/// What there is to show of a Bot whose conversation is not read yet.
pub(super) fn row(bot: &Bot) -> Row {
    Row {
        id: bot.id.clone(),
        name: bot.name.clone(),
        mark: bot.mark,
        says: String::new(),
        asks: false,
        unread: bot.unread,
        at_work: false,
        awaits: false,
        workers: workers::rows_before(&bot.id, &bot.workers),
        expanded: bot.expanded,
    }
}
