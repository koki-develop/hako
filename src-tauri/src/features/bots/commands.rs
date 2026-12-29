//! What the box of the Bots offers after a `/`: the commands and skills that Claude
//! Code has, in the words that Hako shows of them.

use hako_runner::claude::Command;
use serde::{Deserialize, Serialize};

use crate::support::search::{self, Searchable, contains, letters_of, starts_with};

/// The ones that come with Claude Code and that Hako does not offer. The user can still
/// type them, and Claude Code sees to them.
const HIDDEN: [&str; 10] = [
    // Hako has its own for these.
    "model",
    "effort",
    "rename",
    "color",
    // They do nothing in a Claude Code without its own window.
    "focus",
    "fast",
    "agents",
    // They are not for people.
    "heapdump",
    "__remote-workflow",
    "workflow-launch-exec",
];

/// What Hako says of the ones that come with Claude Code. It shows the others as Claude
/// Code describes them.
const JAPANESE: [(&str, &str); 9] = [
    ("clear", "会話をリセット"),
    ("compact", "会話を要約してコンテキストを圧縮"),
    ("context", "コンテキストの使用量を表示"),
    ("usage", "使用量を表示"),
    ("code-review", "変更をレビュー"),
    ("security-review", "変更をセキュリティレビュー"),
    ("simplify", "変更したコードを整理"),
    ("init", "CLAUDE.md を作成"),
    ("reload-skills", "スキルを再読み込み"),
];

/// All that there are, in the order they show before anything is typed.
#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Commands {
    /// The ones of the user: skills, commands, and those of plugins and MCP servers.
    own: Vec<Entry>,
    builtin: Vec<Entry>,
    /// The names of the [`HIDDEN`] ones, also the other ones they have.
    hidden: Vec<String>,
}

/// What the box shows of one.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Offer {
    /// What goes into the box after the `/`.
    pub name: String,
    description: String,
    /// What to write after it, if there is anything to say.
    hint: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
struct Entry {
    offer: Offer,
    /// What is searched is in the form of [`search::key`].
    name: [String; 1],
    aliases: Vec<String>,
    description: String,
}

/// How well one fits what was typed, the best first.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    Name,
    Alias,
    InName,
    StartOfAlias,
    /// The letters are in the name in this order, with others between them.
    Letters,
    Description,
}

impl Commands {
    pub fn new(commands: Vec<Command>) -> Commands {
        let mut all = Commands::default();
        for command in commands {
            if !command.builtin {
                all.own.push(Entry::new(command));
            } else if HIDDEN.contains(&command.name.as_str()) {
                let names = std::iter::once(&command.name).chain(&command.aliases);
                all.hidden.extend(names.map(|name| search::key(name)));
            } else {
                all.builtin.push(Entry::new(command));
            }
        }
        for entries in [&mut all.own, &mut all.builtin] {
            entries.sort_by_cached_key(|entry| entry.name[0].to_lowercase());
        }
        all
    }

    /// Those to offer for what was typed after a `/`, the best first. Claude Code takes
    /// one that it comes with only when the text starts with it (`first`). Anywhere
    /// else it can also be the start of a path, which is not to become a command.
    pub fn find(&self, typed: &str, first: bool) -> Vec<&Offer> {
        let typed = search::key(typed);
        let letters = letters_of(&typed);
        let entries = if first {
            self.find_first(&typed, &letters)
        } else {
            self.find_inside(&letters)
        };
        entries.into_iter().map(|entry| &entry.offer).collect()
    }

    fn find_inside(&self, letters: &[char]) -> Vec<&Entry> {
        let (mut found, mut by_part) = (Vec::new(), Vec::new());
        // Claude does not find a prompt of an MCP server there, which has a space in it.
        for entry in self.own.iter().filter(|own| !own.offer.name.contains(' ')) {
            let [name] = &entry.name;
            // What is before a colon is the plugin or the folder that it is in.
            let mut parts = name.match_indices(':').map(|(at, _)| &name[at + 1..]);
            if starts_with(name, letters) {
                found.push(entry);
            } else if parts.any(|part| starts_with(part, letters)) {
                by_part.push(entry);
            }
        }
        found.extend(by_part);
        found
    }

    fn find_first(&self, typed: &str, letters: &[char]) -> Vec<&Entry> {
        let all = self.own.iter().chain(&self.builtin);
        if typed.is_empty() {
            return all.collect();
        }
        let is_typed = |name: &String| is_in_full(name, letters);
        // It is to go to Claude Code as it was typed, not as one that is much like it.
        if self.hidden.iter().any(is_typed) && !self.own.iter().any(|own| is_typed(&own.name[0])) {
            return Vec::new();
        }
        let by_letters = search::search([&self.own, &self.builtin], typed, |_| 0.0);
        let mut found: Vec<_> = all
            .filter_map(|entry| {
                let place = by_letters.iter().position(|it| std::ptr::eq(*it, entry));
                let fit = entry.fit(letters, place.is_some())?;
                // Those that only something else than the name found come after them.
                Some((fit, place.unwrap_or(usize::MAX), entry))
            })
            .collect();
        found.sort_by(|(fit, place, _), (other, after, _)| (fit, place).cmp(&(other, after)));
        found.into_iter().map(|(_, _, entry)| entry).collect()
    }
}

impl Entry {
    fn new(command: Command) -> Entry {
        let description = describe(&command);
        // Hako has nowhere to show the name that `/clear` gives to the conversation before.
        let hint = (!command.builtin || command.name != "clear")
            .then_some(command.argument_hint)
            .filter(|hint| !hint.is_empty());
        Entry {
            name: [search::key(&command.name)],
            aliases: command.aliases.iter().map(|it| search::key(it)).collect(),
            description: search::key(&description),
            offer: Offer {
                name: command.name,
                description,
                hint,
            },
        }
    }

    fn fit(&self, typed: &[char], by_letters: bool) -> Option<Fit> {
        let [name] = &self.name;
        let is_alias = |fits: fn(&str, &[char]) -> bool| {
            let mut aliases = self.aliases.iter();
            aliases.any(|alias| fits(alias, typed))
        };
        if is_in_full(name, typed) {
            Some(Fit::Name)
        } else if is_alias(is_in_full) {
            Some(Fit::Alias)
        } else if contains(name, typed) {
            Some(Fit::InName)
        } else if is_alias(starts_with) {
            Some(Fit::StartOfAlias)
        } else if by_letters {
            Some(Fit::Letters)
        } else {
            is_said_in(&self.description, typed).then_some(Fit::Description)
        }
    }
}

/// What Hako shows after the name: what it is for, and not where it is from.
fn describe(command: &Command) -> String {
    let japanese = JAPANESE
        .iter()
        .find(|(name, _)| command.builtin && *name == command.name);
    if let Some((_, japanese)) = japanese {
        return (*japanese).into();
    }
    let short = command.menu_description.as_ref();
    let mut text = short.unwrap_or(&command.description).as_str();
    if let Some(ending) = &command.description_ending {
        text = text.strip_suffix(ending.as_str()).unwrap_or(text);
    }
    if let Some((plugin, _)) = command.name.split_once(':') {
        text = text.strip_prefix(&format!("({plugin}) ")).unwrap_or(text);
    }
    text.into()
}

fn is_in_full(name: &str, typed: &[char]) -> bool {
    name.chars().count() == typed.len() && starts_with(name, typed)
}

/// Whether it is in a description: anywhere in Japanese, which has no spaces, and only at
/// the start of a word in English, where two letters are in almost any text.
fn is_said_in(description: &str, typed: &[char]) -> bool {
    // Such as the second slash of a `//`.
    if !typed.first().is_some_and(|first| first.is_alphanumeric()) {
        return false;
    }
    let is_english = typed[0].is_ascii();
    let mut before = None;
    description.char_indices().any(|(start, letter)| {
        let inside = before
            .replace(letter)
            .is_some_and(|it| it.is_ascii_alphanumeric());
        !(is_english && inside) && starts_with(&description[start..], typed)
    })
}

impl Searchable for Entry {
    fn name(&self) -> &str {
        &self.offer.name
    }

    fn keys(&self) -> &[String] {
        &self.name
    }
}

#[cfg(test)]
impl Commands {
    /// What Hako has something for and Claude Code does not have.
    pub fn missing(&self) -> Vec<&'static str> {
        let has = |name: &str| {
            let mut builtin = self.builtin.iter();
            builtin.any(|it| it.offer.name == name) || self.hidden.iter().any(|it| it == name)
        };
        let names = JAPANESE.iter().map(|(name, _)| *name).chain(HIDDEN);
        names.filter(|name| !has(name)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// What Claude Code 2.1.352 answered in a project with a skill and a command.
    fn real() -> Vec<Command> {
        serde_json::from_str(include_str!("commands/fixture.json")).unwrap()
    }

    fn with(own: serde_json::Value) -> Commands {
        let mut all: Vec<Command> = serde_json::from_value(own).unwrap();
        all.extend(real());
        Commands::new(all)
    }

    fn names<'a>(commands: &'a Commands, typed: &str, first: bool) -> Vec<&'a str> {
        let offers = commands.find(typed, first).into_iter();
        offers.map(|offer| offer.name.as_str()).collect()
    }

    fn said<'a>(commands: &'a Commands, name: &str) -> &'a str {
        let offer = commands.find(name, true)[0];
        assert_eq!(offer.name, name);
        &offer.description
    }

    #[test]
    fn offers_those_of_the_user_and_then_the_others_by_name() {
        let commands = with(json!([{"name": "Zoo"}, {"name": "dev:build"}]));
        let names = names(&commands, "", true);
        assert_eq!(names[..4], ["dev:build", "explain", "release-note", "Zoo"]);
        assert_eq!(names[4..7], ["auto-mode-setup", "autocompact", "batch"]);
        assert_eq!(names.len(), 2 + 46 - HIDDEN.len());
        assert_eq!(commands.missing(), Vec::<&str>::new());
    }

    #[test]
    fn puts_first_what_fits_best() {
        let commands = Commands::new(real());
        for (typed, expected) in [
            // In the name before other names, and the ones of the user first.
            ("re", ["release-note", "recap"]),
            ("rel", ["release-note", "reload-skills"]),
            ("review", ["code-review", "security-review"]),
            ("cont", ["context", "autocompact"]),
        ] {
            assert_eq!(names(&commands, typed, true)[..2], expected, "{typed}");
        }
        for (typed, expected) in [
            // Typed in full, by the other name it has.
            ("reset", "clear"),
            ("cost", "usage"),
            ("CLEAR", "clear"),
            // The start of the other name.
            ("checku", "doctor"),
            ("ctx", "context"),
            // What is said of it.
            ("レビュー", "code-review"),
            ("れびゅ", "code-review"),
            ("整理", "simplify"),
            ("使用量", "context"),
            ("表示", "context"),
            ("圧縮", "compact"),
            ("セキュリティ", "security-review"),
            ("ＣＬＡＵＤＥ．ＭＤ", "init"),
        ] {
            assert_eq!(names(&commands, typed, true)[0], expected, "{typed}");
        }
        for typed in ["Users/a", "/"] {
            assert!(names(&commands, typed, true).is_empty(), "{typed}");
        }
    }

    #[test]
    fn finds_english_only_by_the_start_of_a_word_of_what_is_said() {
        let commands = Commands::new(
            serde_json::from_value(json!([
                {"name": "x", "description": "開発の Workflow"},
            ]))
            .unwrap(),
        );
        for (typed, is_found) in [("work", true), ("flow", false), ("発", true)] {
            assert_eq!(
                !names(&commands, typed, true).is_empty(),
                is_found,
                "{typed}"
            );
        }
    }

    #[test]
    fn leaves_what_it_does_not_offer_to_claude_code() {
        let commands = Commands::new(real());
        for typed in ["model", "Effort", "fast", "name"] {
            assert_eq!(names(&commands, typed, true), Vec::<&str>::new(), "{typed}");
        }
        assert!(!names(&commands, "mo", true).contains(&"model"));
        // Not one of the user with the same name.
        let commands = with(json!([{"name": "model"}]));
        assert_eq!(names(&commands, "model", true)[0], "model");
    }

    #[test]
    fn finds_only_those_of_the_user_by_the_start_of_their_names_inside_a_text() {
        let commands = with(json!([
            {"name": "dev-flow", "description": "var"},
            {"name": "a:dev:deep"},
            {"name": "front:dev"},
            {"name": "visual-explainer"},
            {"name": "srv:dev (MCP)"},
        ]));
        for (typed, expected) in [
            ("dev", &["dev-flow", "a:dev:deep", "front:dev"][..]),
            ("ＤＥＶ", &["dev-flow", "a:dev:deep", "front:dev"]),
            ("front:d", &["front:dev"]),
            ("deep", &["a:dev:deep"]),
            ("var", &[]),
            ("flow", &[]),
            ("clear", &[]),
            (
                "",
                &[
                    "a:dev:deep",
                    "dev-flow",
                    "explain",
                    "front:dev",
                    "release-note",
                    "visual-explainer",
                ],
            ),
        ] {
            assert_eq!(names(&commands, typed, false), expected, "{typed}");
        }
        assert_eq!(names(&commands, "srv", true)[0], "srv:dev (MCP)");
    }

    #[test]
    fn says_what_it_is_for_and_not_where_it_is_from() {
        let commands = with(json!([
            {"name": "front:build", "description": "(front) Build it"},
            {"name": "mine", "description": "(front) Build it (user)", "descriptionEnding": " (user)"},
        ]));
        assert_eq!(said(&commands, "clear"), "会話をリセット");
        assert_eq!(said(&commands, "explain"), "Explain $ARGUMENTS");
        assert_eq!(said(&commands, "front:build"), "Build it");
        assert_eq!(said(&commands, "mine"), "(front) Build it");
        assert_eq!(
            said(&commands, "recap"),
            "Generate a one-line session recap now"
        );
        assert_eq!(
            said(&commands, "batch"),
            "Plan a large change; background agents each open a PR"
        );

        // One of the user is not what Hako knows by that name, and comes before what has
        // it as another name.
        let commands = Commands::new(
            serde_json::from_value(json!([
                {"name": "clear", "description": "My own", "argumentHint": "[name]"},
                {"name": "code-review", "aliases": ["review"], "builtin": true},
                {"name": "review"},
            ]))
            .unwrap(),
        );
        assert_eq!(said(&commands, "clear"), "My own");
        assert_eq!(names(&commands, "review", true), ["review", "code-review"]);
    }

    #[test]
    fn says_what_to_write_after_it() {
        let commands = Commands::new(real());
        let hint = |name: &str| commands.find(name, true)[0].hint.clone();
        assert_eq!(hint("release-note").as_deref(), Some("[バージョン]"));
        assert_eq!((hint("explain"), hint("clear")), (None, None));
    }
}
