//! What the Bots say to each other. One asks something of another, which replies with the
//! same tool, once or more, whenever it has something to say to that. Which request a reply
//! is to is never guessed: each has an ID, which the Bot that replies gives back.
//!
//! What comes at set times waits here too, after all else ([`crate::due`]).
//!
//! What a Bot is to hear is kept here until it is done with what it is at, and then has it
//! answer. Requests come one by one, so that none is answered in the place of another. When
//! the Bot does nothing more for a request and never replied to it, the one that asked is
//! told, or it would wait for good.
//!
//! What a Bot is told of all this is written here, besides the names of what it hears
//! ([`Kind`]), the description of the tool, and why Hako cannot reach another one.

use std::collections::{HashMap, HashSet};
use std::mem;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::claude::{self, Answered, Says};
use crate::conversation::{Conversation, News};
use crate::conversations::Conversations;
use crate::due::Dues;
use crate::mcp::Letter;
use crate::messages::{Awaited, Due, Event, Names, OfBots, ToBot, What};
use crate::reports::{self, Kind, OfBot};
use crate::workers::{Team, uuid};

/// How many messages all of the Bots get to send until the user says something, besides the
/// first reply to each request. Two that go on answering each other use up the plan of the
/// user, and nothing else ends that. What a Bot does as its time came has as many of its own,
/// or that would stop when the user says nothing for days.
const MOST: usize = 10;

const NO_REPLY: &str = "It is done with this and did not reply. Its conversation with the \
                        user may say why.";
const NOT_READ: &str = "It did not read this, as it was stopped or could not go on.";
const RUNS: &str = "A command it started still runs.";

/// What a Bot said to another, as it is kept for Hako with the answer of the tool
/// ([`crate::META`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sent {
    /// The ID of the one that gets it.
    pub bot: String,
    pub name: String,
    /// Whether it is a reply.
    pub reply: bool,
    /// The ID of the request that it is, or that it replies to.
    pub request: String,
}

type Teams = HashMap<String, Team>;

#[derive(Default)]
pub struct Between {
    /// What Hako is asked about first, by the question of the tool.
    asked: HashMap<String, (String, Letter)>,
    /// All that there were, the oldest first, as a reply can come long after.
    requests: Vec<Request>,
    /// What each Bot is to hear, in the order it came.
    waiting: HashMap<String, Vec<Item>>,
    letters: Vec<Written>,
    /// How many were sent since the user said something.
    count: usize,
    /// The Bots that cannot be started, until they are.
    stuck: HashSet<String>,
    due: Dues,
    /// What was told of each Bot last.
    told: HashMap<String, (Vec<Awaited>, bool)>,
}

struct Request {
    id: String,
    from: String,
    to: String,
    /// The names, as the Bots have them when it is sent.
    names: Names,
    since: u64,
    is_read: bool,
    /// Whether the one that asked waits for it.
    waits: bool,
    is_replied: bool,
    /// Whether the one that asked knows nothing of it any more.
    is_cleared: bool,
}

/// Something that a Bot is to hear. When and with what it comes depends on nothing but
/// what is in here.
struct Item {
    kind: Kind,
    /// The request that it is, or that it is about.
    request: String,
    text: String,
    /// Whether the Bot is to answer to it, or only to know.
    wakes: bool,
}

/// What was said to a Bot, until it gets to it.
struct Written {
    bot: String,
    id: String,
    items: Vec<Item>,
}

impl Between {
    /// Whether there is nothing to look at after something happened.
    fn is_empty(&self) -> bool {
        self.told.is_empty()
            && self.due.is_empty()
            && self.waiting.values().all(Vec::is_empty)
            && !self.requests.iter().any(|request| request.waits)
    }

    /// The user said something to a Bot or a worker, wherever that was.
    pub fn is_seen(&mut self) {
        self.count = 0;
    }

    /// A Bot has something for another. Hako says whether that one is there.
    pub fn ask(
        &mut self,
        teams: &mut Teams,
        conversations: &mut Conversations,
        from: &str,
        question: String,
        letter: Letter,
    ) {
        if let Err(why) = self.may_send(from, &letter) {
            answer(teams, conversations, from, &question, Err(why), None);
            return;
        }
        let what = OfBots::Message(ToBot {
            bot: letter.bot.clone(),
            reply: letter.reply_to.is_some(),
        });
        let asks = What::Asks {
            question: question.clone(),
            what,
        };
        conversations.tell(from, asks);
        self.asked.insert(question, (from.into(), letter));
    }

    /// How many the Bot sent, or all of them did, which there is a limit to.
    fn count(&mut self, from: &str) -> &mut usize {
        self.due.sent(from).unwrap_or(&mut self.count)
    }

    fn may_send(&mut self, from: &str, letter: &Letter) -> Result<(), String> {
        let mut counts = true;
        if letter.message.trim().is_empty() {
            return Err("The message is empty.".into());
        }
        if letter.bot == from {
            return Err("This is your own ID.".into());
        }
        if let Some(reply_to) = &letter.reply_to {
            let is_it = |request: &&Request| request.id == *reply_to && request.to == from;
            let request = self.requests.iter().find(is_it);
            let Some(request) = request.filter(|request| request.is_read) else {
                return Err(format!("Nobody asked you anything with the ID {reply_to}."));
            };
            if request.from != letter.bot {
                return Err(format!("{reply_to} is from {}.", request.from));
            }
            counts = request.is_replied;
        }
        if counts && *self.count(from) >= MOST {
            return Err(format!(
                "Not sent. The Bots sent each other {MOST} messages since the user last wrote, \
                 which is the most there can be. Tell the user how it stands."
            ));
        }
        Ok(())
    }

    /// Hako said whether what waits with this question can get there.
    pub fn may_message(
        &mut self,
        teams: &mut Teams,
        conversations: &mut Conversations,
        question: &str,
        names: Result<Names, String>,
    ) {
        let Some((from, letter)) = self.asked.remove(question) else {
            return;
        };
        // The Bot was stopped, and does not want it sent any more.
        let is_open = conversations.get(&from).is_some_and(Conversation::is_open);
        let team = teams.get(&from).filter(|_| is_open);
        if !team.is_some_and(|team| team.waits_for(question)) {
            return;
        }
        // Another one can have been sent meanwhile.
        let names = names.and_then(|names| self.may_send(&from, &letter).map(|()| names));
        let (done, meta) = match names {
            Ok(names) => {
                let sent = self.send(teams, from.clone(), letter, names);
                let done = if sent.reply {
                    "Sent."
                } else {
                    "Sent. Its reply comes to you as a message after your turn."
                };
                (Ok(done.into()), Some(sent))
            }
            Err(why) => (Err(why), None),
        };
        answer(teams, conversations, &from, question, done, meta);
    }

    fn send(&mut self, teams: &mut Teams, from: String, letter: Letter, names: Names) -> Sent {
        let name = names.to.clone();
        let Letter {
            bot,
            message: text,
            reply_to,
        } = letter;
        let is_it = |request: &&mut Request| Some(&request.id) == reply_to.as_ref();
        let Some(request) = self.requests.iter_mut().find(is_it) else {
            *self.count(&from) += 1;
            let id = uuid()[..8].to_string();
            self.requests.push(Request {
                id: id.clone(),
                from,
                to: bot.clone(),
                names,
                since: now(),
                is_read: false,
                waits: true,
                is_replied: false,
                is_cleared: false,
            });
            // What kept it from answering can be over.
            if let Some(team) = teams.get_mut(&bot) {
                team.tries_again();
            }
            self.is_to_hear(&bot, Kind::Request, id.clone(), text, true);
            return Sent {
                bot,
                name,
                reply: false,
                request: id,
            };
        };
        let counts = mem::replace(&mut request.is_replied, true);
        request.waits = false;
        request.names.to = names.from;
        let id = request.id.clone();
        let wakes = !request.is_cleared && !is_refused(teams, &bot);
        *self.count(&from) += usize::from(counts);
        self.is_to_hear(&bot, Kind::Reply, id.clone(), text, wakes);
        Sent {
            bot,
            name,
            reply: true,
            request: id,
        }
    }

    fn is_to_hear(&mut self, bot: &str, kind: Kind, request: String, text: String, wakes: bool) {
        self.waiting.entry(bot.into()).or_default().push(Item {
            kind,
            request,
            text,
            wakes,
        });
    }

    /// The user says something to the Bot, and what it is only to know comes before that.
    pub fn write_quiet(&mut self, conversations: &mut Conversations, bot: &str) {
        let Some(waiting) = self.waiting.get_mut(bot) else {
            return;
        };
        let items = waiting.extract_if(.., |item| !item.wakes).collect();
        self.write(conversations, bot, items, false);
    }

    pub fn hear(&mut self, teams: &Teams, conversations: &Conversations, bot: &str, news: &News) {
        self.due.hear(bot, news);
        match news {
            News::Says(Says::Began(id)) => {
                let is_it = |letter: &mut Written| letter.id == *id;
                for Written { items, .. } in self.letters.extract_if(.., is_it) {
                    for item in items.iter().filter(|item| item.kind == Kind::Request) {
                        let mut requests = self.requests.iter_mut();
                        if let Some(request) = requests.find(|is| is.id == item.request) {
                            request.is_read = true;
                        }
                    }
                }
            }
            News::Says(Says::Dropped(id)) => {
                // It can be of something that the user said.
                if self.take_back(|letter| letter.id == *id) {
                    self.quiet(teams, conversations, bot);
                }
            }
            // The user wants it to be quiet, or it would run into the same again. What comes
            // from now on is new.
            News::Says(Says::Answered(Answered::Stopped | Answered::Refused(_))) => {
                self.quiet(teams, conversations, bot);
            }
            // It gets to it when it runs again.
            News::Over(_) => {
                self.take_back(|letter| letter.bot == bot);
            }
            _ => {}
        }
    }

    /// What was said to a Bot, and it did not get to, waits again, if there was anything.
    fn take_back(&mut self, are: impl Fn(&Written) -> bool) -> bool {
        let letters = self.letters.extract_if(.., |letter| are(letter));
        let letters: Vec<_> = letters.collect();
        let is_any = !letters.is_empty();
        for Written { bot, items, .. } in letters.into_iter().rev() {
            self.waiting.entry(bot).or_default().splice(0..0, items);
        }
        is_any
    }

    /// The Bot is not to go on by itself with what waits for it. Nobody reads the requests
    /// any more, and the rest comes with what the user says next.
    pub fn quiet(&mut self, teams: &Teams, conversations: &Conversations, bot: &str) {
        let Some(waiting) = self.waiting.get_mut(bot) else {
            return;
        };
        for item in waiting.iter_mut() {
            item.wakes = false;
        }
        self.end_all(teams, conversations, bot);
    }

    /// The Bot cannot be started until the user sees to it. Nobody waits for it until then,
    /// and what it was to hear waits.
    pub fn is_stuck(&mut self, teams: &Teams, conversations: &Conversations, bot: &str) {
        self.stuck.insert(bot.into());
        self.end_all(teams, conversations, bot);
    }

    pub fn starts(&mut self, bot: &str) {
        self.stuck.remove(bot);
    }

    /// The Bot does not get to any of the requests that wait.
    fn end_all(&mut self, teams: &Teams, conversations: &Conversations, bot: &str) {
        let Some(waiting) = self.waiting.get_mut(bot) else {
            return;
        };
        let requests = waiting.extract_if(.., |item| item.kind == Kind::Request);
        for request in requests.map(|item| item.request).collect::<Vec<_>>() {
            self.end(teams, conversations, &request);
        }
    }

    /// The conversation of a Bot was cleared, and it waits for nothing any more.
    pub fn clear(&mut self, bot: &str) {
        for request in self.requests.iter_mut().filter(|is| is.from == bot) {
            request.waits = false;
            request.is_cleared = true;
        }
        for item in self.waiting.entry(bot.into()).or_default() {
            item.wakes &= item.kind == Kind::Request;
        }
    }

    /// The user deletes a Bot. Nobody is to do what it asked for and nobody began with.
    pub fn delete(&mut self, teams: &Teams, conversations: &Conversations, bot: &str) {
        self.take_back(|letter| letter.bot == bot);
        let of = self.requests.iter().filter(|request| request.from == bot);
        let of: HashSet<_> = of.map(|request| request.id.clone()).collect();
        for waiting in self.waiting.values_mut() {
            waiting.retain(|item| item.kind != Kind::Request || !of.contains(&item.request));
        }
        self.quiet(teams, conversations, bot);
        self.due.delete(bot);
        self.waiting.remove(bot);
        self.stuck.remove(bot);
        self.requests.retain(|request| request.from != bot);
    }

    /// Hands on what waits, as long as any Bot gets to something by that, and tells what
    /// changed.
    pub fn settle(&mut self, teams: &mut Teams, conversations: &mut Conversations) {
        if self.is_empty() {
            return;
        }
        loop {
            self.hand_on(conversations);
            let is_done = |request: &&Request| {
                let is_waiting = self.awaits(&request.to).next().is_some();
                request.waits
                    && request.is_read
                    && !is_waiting
                    && self.is_at_rest(teams, conversations, &request.to)
            };
            let done = self.requests.iter().find(is_done);
            let ended = done.or_else(|| self.in_a_circle(teams, conversations));
            let Some(id) = ended.map(|request| request.id.clone()) else {
                break;
            };
            self.end(teams, conversations, &id);
        }
        self.hand_on_due(teams, conversations);
        self.tell(teams, conversations);
    }

    /// Each Bot that is free gets the next request, or all else there is before that.
    fn hand_on(&mut self, conversations: &mut Conversations) {
        let is_free = |bot: &str| conversations.get(bot).is_some_and(Conversation::is_free);
        let bots = self.waiting.iter();
        let bots = bots.filter(|(bot, items)| is_next(items) && is_free(bot));
        let bots: Vec<_> = bots.map(|(bot, _)| bot.clone()).collect();
        for bot in bots {
            let Some(waiting) = self.waiting.get_mut(&bot) else {
                continue;
            };
            let first = waiting.iter().position(|item| item.wakes);
            let items = match first {
                Some(at) if waiting[at].kind == Kind::Request => vec![waiting.remove(at)],
                _ => {
                    let rest = waiting.extract_if(.., |item| item.kind != Kind::Request);
                    rest.collect()
                }
            };
            self.write(conversations, &bot, items, true);
        }
    }

    /// Each Bot that is free now gets the next of what is due.
    fn hand_on_due(&mut self, teams: &mut Teams, conversations: &mut Conversations) {
        let is_free = |bot: &&String| conversations.get(bot).is_some_and(Conversation::is_free);
        let bots: Vec<_> = self.due.bots().filter(is_free).cloned().collect();
        for bot in bots {
            let Some(Due { id, text }) = self.due.next(&bot) else {
                continue;
            };
            // What kept it from answering can be over, and it is to hear of the workers that it
            // starts for this.
            if let Some(team) = teams.get_mut(&bot) {
                team.tries_again();
            }
            conversations.send(&bot, claude::say_at_time(&id, &text));
            conversations.happened(&bot, Event::Said { id, text });
        }
    }

    /// What came due for a Bot, all of it.
    pub fn are_due(&mut self, bot: &str, all: Vec<Due>) {
        self.due.are(bot, all);
    }

    fn write(
        &mut self,
        conversations: &mut Conversations,
        bot: &str,
        items: Vec<Item>,
        wakes: bool,
    ) {
        let texts: Vec<_> = items.iter().filter_map(|item| self.text(item)).collect();
        if texts.is_empty() {
            return;
        }
        let (id, text) = (uuid(), texts.join("\n\n"));
        conversations.send(bot, claude::say(&id, &text, wakes));
        let said = Event::Said {
            id: id.clone(),
            text,
        };
        conversations.happened(bot, said);
        self.letters.push(Written {
            bot: bot.into(),
            id,
            items,
        });
    }

    /// What the Bot is told.
    fn text(&self, item: &Item) -> Option<String> {
        let mut requests = self.requests.iter();
        let request = requests.find(|request| request.id == item.request)?;
        let (bot, name) = match item.kind {
            Kind::Request => (&request.from, &request.names.from),
            Kind::Reply | Kind::Ended => (&request.to, &request.names.to),
        };
        let of = OfBot {
            bot: bot.clone(),
            name: name.clone(),
            kind: item.kind,
            request: item.request.clone(),
        };
        let how = "Reply with message_bot, and give it this request as reply_to.";
        let notes = [how];
        let notes = &notes[..usize::from(item.kind == Kind::Request)];
        Some(reports::of_bot(&of, notes, &item.text))
    }

    /// There will be no reply, unless the Bot thinks of it later.
    fn end(&mut self, teams: &Teams, conversations: &Conversations, id: &str) {
        let mut requests = self.requests.iter_mut();
        let Some(request) = requests.find(|request| request.id == id) else {
            return;
        };
        if !mem::take(&mut request.waits) {
            return;
        }
        let mut text = String::from(if request.is_read { NO_REPLY } else { NOT_READ });
        let of = conversations.get(&request.to);
        if request.is_read && of.is_some_and(Conversation::has_background) {
            text = format!("{text} {RUNS}");
        }
        let (from, id) = (request.from.clone(), request.id.clone());
        let wakes = !is_refused(teams, &from);
        self.is_to_hear(&from, Kind::Ended, id, text, wakes);
    }

    /// What this Bot waits for.
    fn awaits(&self, bot: &str) -> impl Iterator<Item = &Request> {
        let is_of = move |request: &&Request| request.waits && request.from == bot;
        self.requests.iter().filter(is_of)
    }

    /// Whether the Bot does nothing more by itself, but for what it waits for of others. A
    /// command or a timer that it left does not count: a server that it started runs for
    /// days.
    fn is_at_rest(&self, teams: &Teams, conversations: &Conversations, bot: &str) -> bool {
        if self.stuck.contains(bot) {
            return true;
        }
        let conversation = conversations.get(bot).filter(|at| at.is_running());
        conversation.is_none_or(Conversation::is_free)
            && !self.waiting.get(bot).is_some_and(|items| is_next(items))
            && !teams
                .get(bot)
                .is_some_and(|team| team.goes_on(conversations))
    }

    /// The last request of Bots that all wait for each other. One that waits for them, and
    /// that none of them waits for, is not one of these.
    fn in_a_circle(&self, teams: &Teams, conversations: &Conversations) -> Option<&Request> {
        let mut last_first = self.requests.iter().rev();
        last_first.find(|request| {
            if !request.waits {
                return false;
            }
            // All that the one it was asked of waits for, and whatever that waits for.
            let mut all = vec![request.to.as_str()];
            let mut at = 0;
            while let Some(bot) = all.get(at).copied() {
                if !self.is_at_rest(teams, conversations, bot) {
                    return false;
                }
                for next in self.awaits(bot) {
                    if !all.contains(&next.to.as_str()) {
                        all.push(&next.to);
                    }
                }
                at += 1;
            }
            all.contains(&request.from.as_str())
        })
    }

    /// Whether the Bot is to run for what is here. Also for what a worker said, as another
    /// Bot may wait for what comes of that.
    fn is_to_run(&self, teams: &Teams, conversations: &Conversations, bot: &str) -> bool {
        let waiting = self.waiting.get(bot);
        if self.stuck.contains(bot) {
            // That came after all others were ended, and waits for Hako to say that again.
            return waiting.is_some_and(|items| items.iter().any(|is| is.kind == Kind::Request));
        }
        let is_asked = || (self.requests.iter()).any(|request| request.waits && request.to == bot);
        let is_woken = || teams.get(bot).is_some_and(Team::wakes);
        waiting.is_some_and(|items| is_next(items))
            || self.due.is_any(bot)
            // It would be lost if this ended now.
            || self.letters.iter().any(|letter| letter.bot == bot)
            || !conversations.is_running(bot) && is_asked() && is_woken()
    }

    fn tell(&mut self, teams: &Teams, conversations: &mut Conversations) {
        let known = self.told.keys().chain(self.waiting.keys());
        let known = known.chain(self.due.bots()).cloned();
        let ask = self.requests.iter().filter(|request| request.waits);
        let both = ask.flat_map(|is| [is.from.clone(), is.to.clone()]);
        let bots: HashSet<_> = known.chain(both).collect();
        for bot in bots {
            let awaits = self.awaits(&bot).map(|request| Awaited {
                request: request.id.clone(),
                since: request.since,
            });
            let awaits: Vec<_> = awaits.collect();
            let next = self.is_to_run(teams, conversations, &bot);
            let is_any = next || !awaits.is_empty();
            let now = (awaits, next);
            if self.told.get(&bot).map_or(!is_any, |told| *told == now) {
                continue;
            }
            let (awaits, next) = now.clone();
            conversations.happened(&bot, Event::WithBots { awaits, next });
            if is_any {
                self.told.insert(bot, now);
            } else {
                self.told.remove(&bot);
            }
        }
    }
}

/// Whether there is something for the Bot to begin with.
fn is_next(items: &[Item]) -> bool {
    items.iter().any(|item| item.wakes)
}

fn is_refused(teams: &Teams, bot: &str) -> bool {
    teams.get(bot).is_some_and(Team::is_refused)
}

fn answer(
    teams: &mut Teams,
    conversations: &mut Conversations,
    bot: &str,
    question: &str,
    done: Result<String, String>,
    sent: Option<Sent>,
) {
    if let Some(team) = teams.get_mut(bot) {
        let meta = sent.map(|sent| json!(sent));
        team.did(conversations, question, done, meta);
    }
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}
