//! Finding emoji and symbols by what was typed. Not as the items of the launcher are found,
//! by letters that are not next to each other too: one has up to twenty words, of which
//! nearly any letters would find some. No Tauri types.

use super::data::{Emoji, key};

/// How well one is found, the best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Closeness {
    /// It is what was typed.
    Itself,
    Name,
    /// It is in a name, and a word it is found by.
    InANameAndAWord,
    Word,
    /// A name or a word starts with it.
    Start,
    /// It is somewhere in a name or a word.
    Within,
}

/// One that was found, by its place in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub at: usize,
    pub closeness: Closeness,
}

/// What was typed, as it is looked for.
struct Typed {
    text: String,
    key: String,
}

impl Typed {
    fn new(text: &str) -> Typed {
        Typed {
            text: text.to_owned(),
            key: key(text),
        }
    }

    fn finds(&self, emoji: &Emoji) -> Option<Closeness> {
        let key = self.key.as_str();
        let all = || emoji.names.iter().chain(&emoji.words);
        if emoji.is(&self.text) {
            Some(Closeness::Itself)
        } else if emoji.names.iter().any(|name| name == key) {
            Some(Closeness::Name)
        } else if emoji.words.iter().any(|word| word == key) {
            let is_in_a_name = emoji.names.iter().any(|name| name.contains(key));
            Some(if is_in_a_name {
                Closeness::InANameAndAWord
            } else {
                Closeness::Word
            })
        } else if all().any(|word| word.starts_with(key)) {
            Some(Closeness::Start)
        } else {
            all()
                .any(|word| word.contains(key))
                .then_some(Closeness::Within)
        }
    }
}

/// Those that `query` finds, in the order of the list. With spaces in it, each part has to
/// find one, which is then as close as the part that is the least so, or the whole of it
/// has. Nothing when nothing is typed but spaces.
pub fn search(emoji: &[Emoji], query: &str) -> Option<Vec<Hit>> {
    let parts: Vec<Typed> = query.split_whitespace().map(Typed::new).collect();
    if parts.is_empty() {
        return None;
    }
    let whole = Typed::new(&query.split_whitespace().collect::<Vec<_>>().join(" "));
    let hits = emoji.iter().enumerate().filter_map(|(at, emoji)| {
        let by_parts = parts
            .iter()
            .map(|part| part.finds(emoji))
            .collect::<Option<Vec<_>>>()
            .and_then(|all| all.into_iter().max());
        let closeness = match (by_parts, whole.finds(emoji)) {
            (Some(one), Some(other)) => one.min(other),
            (one, other) => one.or(other)?,
        };
        Some(Hit { at, closeness })
    });
    Some(hits.collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::emoji::data::{self, read};

    fn list() -> Vec<Emoji> {
        read(
            r#"[
                {"text":"🐱","group":"nature","names":["猫の顔","ねこのかお","cat face"],"words":["猫","ねこ","ペット"]},
                {"text":"🐈","group":"nature","names":["猫","ねこ","cat"],"words":["動物","どうぶつ","ペット"]},
                {"text":"🎉","group":"activities","names":["クラッカー","party popper"],"words":["お祝い","おいわい","パーティー"]},
                {"text":"👍","group":"people","names":["サムズアップ","thumbs up"],"words":["いいね","OK"],"tones":["👍🏻","👍🏼","👍🏽","👍🏾","👍🏿"]}
            ]"#
            .as_bytes(),
        )
        .unwrap()
    }

    fn found(query: &str) -> Vec<(String, Closeness)> {
        let list = list();
        search(&list, query)
            .unwrap()
            .into_iter()
            .map(|hit| (list[hit.at].text.clone(), hit.closeness))
            .collect()
    }

    fn one(text: &str, closeness: Closeness) -> Vec<(String, Closeness)> {
        vec![(text.to_owned(), closeness)]
    }

    #[test]
    fn says_how_close_each_is() {
        assert_eq!(
            found("ねこ"),
            [
                ("🐱".to_owned(), Closeness::InANameAndAWord),
                ("🐈".to_owned(), Closeness::Name),
            ]
        );
        assert_eq!(found("おいわい"), one("🎉", Closeness::Word));
        assert_eq!(found("おいわ"), one("🎉", Closeness::Start));
        assert_eq!(found("いわ"), one("🎉", Closeness::Within));
        assert_eq!(found("cat f"), one("🐱", Closeness::Start));
        assert_eq!(found("祝"), one("🎉", Closeness::Within));
    }

    #[test]
    fn a_word_is_found_however_it_is_written() {
        for query in [
            "クラッカー",
            "くらっかー",
            "ｸﾗｯｶｰ",
            "PARTY POPPER",
            "ｐａｒｔｙ　ｐｏｐｐｅｒ",
        ] {
            assert_eq!(found(query), one("🎉", Closeness::Name), "{query}");
        }
        assert_eq!(found("ok"), one("👍", Closeness::Word));
    }

    #[test]
    fn each_part_has_to_find_it() {
        // By a name of the one and a word of the other.
        assert_eq!(found("cat ペット"), {
            let mut both = one("🐱", Closeness::Word);
            both[0].1 = Closeness::Start;
            both.push(("🐈".to_owned(), Closeness::Word));
            both
        });
        assert_eq!(found("ねこ おいわい"), []);
    }

    #[test]
    fn finds_what_is_typed_itself() {
        for query in ["👍", "👍🏽", " 👍 "] {
            assert_eq!(found(query), one("👍", Closeness::Itself), "{query}");
        }
    }

    #[test]
    fn spaces_alone_search_nothing() {
        let list = list();
        for query in ["", " ", "　 "] {
            assert!(search(&list, query).is_none());
        }
        assert_eq!(found("ない"), []);
    }

    /// In what comes with Hako.
    #[test]
    fn finds_what_people_look_for() {
        let all = data::tests::all();
        for (query, text) in [
            ("おいわい", "🎉"),
            ("いいね", "👍"),
            ("わらう", "😂"),
            ("やじるし", "→"),
            ("こめじるし", "※"),
            ("コマンド", "⌘"),
            ("command", "⌘"),
            ("check", "✓"),
        ] {
            let hits = search(&all, query).unwrap();
            assert!(hits.iter().any(|hit| all[hit.at].text == text), "{query}");
        }
    }
}
