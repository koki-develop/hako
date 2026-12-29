//! What the user answers to what a Bot or a worker asks.

use hako_runner::messages::Ask;

use super::super::conversation::question::Answer;
use super::workers::bot_of;
use super::{All, Talks};

impl Talks {
    /// The user answers the question with the ID `question` in the conversation of a Bot
    /// or a worker, unless it was taken back.
    pub fn answer(&self, id: &str, question: &str, answer: &Answer) {
        self.act(id, |talk, ask| {
            if let Some(at) = talk.asks.iter().position(|asks| asks.id == question) {
                let asked = talk.asks.remove(at);
                let line = asked.answer(answer);
                ask(Ask::Send { line });
                talk.stopped |= asked.is_stopped_by(answer);
                return talk.is_over_with(&asked, asked.answered(answer));
            }
            Vec::new()
        });
    }

    /// Keeps what the user filled in so far, for when they come back to it.
    pub fn fill(&self, id: &str, question: &str, filled: &serde_json::Value) {
        let mut all = self.lock();
        let All { talks, list, .. } = &mut *all;
        let own = talks.get_mut(id).map(|talk| talk.asks.iter_mut());
        // The one of a worker is also in the conversation of its Bot.
        let of_worker = list.get_mut(bot_of(id)).map(|listed| {
            let asking = listed.asking.iter_mut();
            let is_it = asking.filter(|asking| asking.worker == id);
            is_it.map(|asking| &mut asking.question)
        });
        let all = own
            .into_iter()
            .flatten()
            .chain(of_worker.into_iter().flatten());
        for asks in all.filter(|asks| asks.id == question) {
            asks.filled = Some(filled.clone());
        }
    }

    /// The page that the question with this ID wants the user to open, while it is asked.
    pub fn page(&self, id: &str, question: &str) -> Option<String> {
        let all = self.lock();
        let mut asks = all.talks.get(id)?.asks.iter();
        let (page, _) = asks.find(|asks| asks.id == question)?.page()?;
        Some(page.url.clone())
    }

    /// The user had it opened.
    pub fn opened(&self, id: &str, question: &str) {
        self.act(id, |talk, _| {
            let mut asks = talk.asks.iter_mut();
            if let Some(asks) = asks.find(|asks| asks.id == question) {
                asks.was_opened();
            }
            Vec::new()
        });
    }
}
