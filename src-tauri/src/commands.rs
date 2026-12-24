//! What Hako itself can do from the launcher, as the source of items of kind
//! `command`. They are found by typing: with nothing typed, only the ones used
//! lately are listed.

use std::sync::Arc;

use tauri::AppHandle;

#[cfg(feature = "bots")]
use crate::bots;
use crate::clipboard;
use crate::items::{Item, Listed, Outcome, Source};
use crate::permissions::Permission;
use crate::{logging, settings};

const KIND: &str = "command";

/// Where each of them is, which the launcher shows after its name.
const PLACE: &str = "Hako";

/// A thing Hako can do. One is added to [`COMMANDS`].
struct Command {
    /// What it is known by in what Hako remembers, so it never changes.
    key: &'static str,
    /// The name shown for it.
    name: &'static str,
    /// The name it is found by, which says whose it is, and the others.
    full_name: &'static str,
    other_names: &'static [&'static str],
    /// The address of its icon, a file in `public/`.
    icon: &'static str,
    /// The permissions it cannot do without.
    needed: &'static [Permission],
    /// Whether it opens a window or a screen, or does something at once.
    opens: bool,
    run: fn(&AppHandle) -> Outcome,
}

const COMMANDS: &[Command] = &[
    Command {
        key: "clipboard-history",
        name: "クリップボード履歴",
        full_name: "クリップボード履歴",
        other_names: &["Clipboard History"],
        icon: "/clipboard-history.svg",
        needed: &clipboard::NEEDED,
        opens: true,
        run: open_clipboard_history,
    },
    Command {
        key: "settings",
        name: "設定",
        // With "設定" among the names it is found by, it would come before the
        // settings of the Mac.
        full_name: "Hako の設定",
        // "Hako" puts the settings first when that is typed.
        other_names: &["Hako Settings", "Hako"],
        icon: "/settings.svg",
        needed: &[],
        opens: true,
        run: |app| {
            settings::open(app);
            Outcome::now(Ok(()))
        },
    },
    Command {
        key: "log",
        name: "ログの書き出し",
        full_name: "Hako のログの書き出し",
        // "ログ" and "Log" put it before what only starts so, such as the login
        // items of the Mac.
        other_names: &["ログ", "Log", "Logs", "Hako Logs"],
        icon: "/log.svg",
        needed: &[],
        opens: false,
        run: logging::export::show_file,
    },
    #[cfg(feature = "bots")]
    BOTS,
];

/// It is listed only on a Mac that has the Bots.
#[cfg(feature = "bots")]
const BOTS: Command = Command {
    key: "bots",
    name: "Hako Bots",
    full_name: "Hako Bots",
    other_names: &["Bots"],
    icon: "/bots.svg",
    needed: &[],
    opens: true,
    run: |app| {
        bots::screen::open(app);
        Outcome::now(Ok(()))
    },
};

/// The launcher, which the user is in, turns to it.
fn open_clipboard_history(app: &AppHandle) -> Outcome {
    let handle = app.clone();
    let asked = app.run_on_main_thread(move || clipboard::screen::open_from_launcher(&handle));
    Outcome::now(asked.map_err(|error| {
        let error = format!("failed to open the clipboard history: {error}");
        log::error!("{error}");
        error
    }))
}

pub struct Commands {
    items: Arc<[Item]>,
}

impl Commands {
    pub fn new() -> Commands {
        Commands::of(COMMANDS.iter().filter(|command| {
            #[cfg(feature = "bots")]
            if command.key == BOTS.key {
                return bots::screen::is_on_this_mac();
            }
            let _ = command;
            true
        }))
    }

    fn of(commands: impl Iterator<Item = &'static Command>) -> Commands {
        let items = commands.map(|command| {
            let other_names: Vec<String> = command
                .other_names
                .iter()
                .map(ToString::to_string)
                .collect();
            let item = Item::new(
                KIND,
                command.key,
                command.full_name.to_owned(),
                &other_names,
                command.icon.to_owned(),
            )
            .shown_as(command.name.to_owned())
            .at(PLACE.to_owned())
            .needing(command.needed);
            if command.opens {
                item
            } else {
                item.done_at_once()
            }
        });
        Commands {
            items: items.collect(),
        }
    }
}

impl Source for Commands {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn listed(&self) -> Listed {
        Listed::complete(Arc::clone(&self.items))
    }

    fn run(&self, app: &AppHandle, key: &str) -> Outcome {
        match find(key) {
            Some(command) => (command.run)(app),
            None => {
                let error = format!("Hako has no command {key}");
                log::error!("{error}");
                Outcome::now(Err(error))
            }
        }
    }
}

fn find(key: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|command| command.key == key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::{self, Searchable};

    /// What is found among the commands, and after an app and a pane of the Mac.
    fn found(query: &str) -> Vec<String> {
        let of_the_mac = |kind, name: &str, english: &str| {
            [Item::new(
                kind,
                name,
                name.to_owned(),
                &[english.to_owned()],
                String::new(),
            )]
        };
        let apps = of_the_mac("app", "システム設定", "System Settings");
        let panes = of_the_mac(
            "setting",
            "ログイン項目と機能拡張",
            "Login Items & Extensions",
        );
        let commands = Commands::new();
        search::search([&apps[..], &panes, &commands.items], query, |_| 0.0)
            .into_iter()
            .map(|item| item.name().to_owned())
            .collect()
    }

    #[test]
    fn shows_each_command_with_the_name_of_hako_beside_it() {
        let commands = Commands::new();
        let shown: Vec<_> = commands
            .items
            .iter()
            .map(|item| (item.name(), item.place()))
            .collect();
        assert_eq!(
            shown,
            [
                ("クリップボード履歴", Some("Hako")),
                ("設定", Some("Hako")),
                ("ログの書き出し", Some("Hako")),
            ]
        );
    }

    #[test]
    fn only_writing_out_the_record_opens_nothing_of_hako() {
        let done_at_once: Vec<_> = COMMANDS
            .iter()
            .filter(|command| !command.opens)
            .map(|command| command.key)
            .collect();
        assert_eq!(done_at_once, ["log"]);
    }

    #[test]
    fn finds_the_settings_first_by_the_name_of_hako() {
        for query in ["ha", "hako"] {
            assert_eq!(found(query), ["設定", "ログの書き出し"], "{query}");
        }
        // Also the history of the clipboard, by its name in English.
        assert_eq!(found("h"), ["設定", "ログの書き出し", "クリップボード履歴"]);
        for query in ["Hako の設定", "hako settings", "設定 hako"] {
            assert_eq!(found(query), ["設定"], "{query}");
        }
    }

    #[test]
    fn finds_the_record_first_by_the_names_of_a_log() {
        for query in [
            "ログ",
            "ろぐ",
            "log",
            "logs",
            "Hako のログ",
            "hako logs",
            "ログの書き出し",
            "書き出し",
            "ログの書き出し hako",
        ] {
            assert_eq!(found(query)[0], "ログの書き出し", "{query}");
        }
    }

    #[test]
    fn finds_the_clipboard_history_by_what_it_is_called() {
        for query in ["クリップ", "くりっぷ", "clip", "履歴", "clipboard history"] {
            assert_eq!(found(query), ["クリップボード履歴"], "{query}");
        }
    }

    #[test]
    fn puts_the_settings_of_the_mac_before_those_of_hako() {
        for query in ["設定", "settings"] {
            assert_eq!(found(query), ["システム設定", "設定"], "{query}");
        }
    }

    #[cfg(feature = "bots")]
    #[test]
    fn lists_the_bots_only_on_a_mac_that_has_them() {
        assert!(
            Commands::new()
                .items
                .iter()
                .all(|item| item.name() != BOTS.name)
        );
        let all = Commands::of(COMMANDS.iter());
        for (query, first) in [
            ("bots", "Hako Bots"),
            ("hako b", "Hako Bots"),
            ("hako", "設定"),
        ] {
            let found = search::search([&all.items[..]], query, |_| 0.0);
            assert_eq!(found[0].name(), first, "{query}");
        }
    }

    #[test]
    fn lists_no_command_when_nothing_is_typed() {
        assert!(!Commands::new().listed_when_empty());
    }

    #[test]
    fn runs_every_command_by_the_key_of_its_item() {
        let commands = Commands::new();
        for item in commands.items.iter() {
            let (kind, key) = crate::items::parse(item.id()).expect("an id");
            assert_eq!(kind, commands.kind());
            assert!(find(key).is_some(), "{key}");
        }
        assert!(find("quit").is_none());
    }
}
