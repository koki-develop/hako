//! What Hako itself can do from the launcher, as the source of items of kind
//! `command`, besides updating (`updates/offers.rs`). They are found by typing: with nothing typed, only the ones used
//! lately are listed.

use std::sync::Arc;

use tauri::AppHandle;

use crate::app::settings::{self, Page};
use crate::app::{log_file, updates};
use crate::base::items::{self, Action, Item, Listed, Outcome, Source};
use crate::base::permissions::Permission;
#[cfg(feature = "bots")]
use crate::features::bots;
use crate::features::{clipboard, emoji, switcher};

const KIND: &str = "command";

/// The keys of those that have a hotkey.
pub const CLIPBOARD_HISTORY: &str = "clipboard-history";
pub const EMOJI: &str = "emoji";
pub const SWITCH_WINDOWS: &str = "switch-windows";
pub const SETTINGS: &str = "settings";
pub const LOG: &str = "log";
pub const RESTART: &str = "restart";
#[cfg(feature = "bots")]
pub const BOTS: &str = "bots";

/// Where each of them is, which the launcher shows after its name.
pub const PLACE: &str = "Hako";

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
    /// Whether it is of an AI feature.
    ai: bool,
    /// Whether it opens a window or a screen, or does something at once.
    opens: bool,
    /// The page of the settings that has more of it than its hotkey.
    settings: Option<Page>,
    /// Whether this macOS has what it takes.
    is_there: fn() -> bool,
    run: fn(&AppHandle) -> Outcome,
}

const COMMANDS: &[Command] = &[
    Command {
        key: CLIPBOARD_HISTORY,
        name: "クリップボード履歴",
        full_name: "クリップボード履歴",
        other_names: &["Clipboard History"],
        icon: "/clipboard-history.svg",
        needed: &clipboard::NEEDED,
        ai: false,
        settings: Some(Page::ClipboardHistory),
        is_there: || true,
        opens: true,
        // The launcher, which the user is in, turns to it.
        run: |app| on_main_thread(app, clipboard::screen::open_from_launcher),
    },
    Command {
        key: EMOJI,
        name: "絵文字と記号",
        full_name: "絵文字と記号",
        other_names: &["えもじときごう", "Emoji & Symbols"],
        icon: "/emoji.svg",
        // What it pastes takes one, which it asks for then: without it, it can copy.
        needed: &[],
        ai: false,
        settings: Some(Page::Emoji),
        is_there: || true,
        opens: true,
        run: |app| on_main_thread(app, emoji::screen::open_from_launcher),
    },
    Command {
        key: SWITCH_WINDOWS,
        name: "ウィンドウを切り替える",
        full_name: "ウィンドウを切り替える",
        other_names: &["Switch Windows"],
        icon: "/switch-windows.svg",
        needed: &switcher::NEEDED,
        ai: false,
        settings: None,
        is_there: switcher::is_there,
        opens: true,
        run: |app| on_main_thread(app, switcher::open_from_launcher),
    },
    Command {
        key: SETTINGS,
        name: "設定",
        // With "設定" among the names it is found by, it would come before the
        // settings of the Mac.
        full_name: "Hako の設定",
        // "Hako" puts the settings first when that is typed.
        other_names: &["Hako Settings", "Hako"],
        icon: "/settings.svg",
        needed: &[],
        ai: false,
        settings: None,
        is_there: || true,
        opens: true,
        run: |app| {
            settings::open(app);
            Outcome::now(Ok(()))
        },
    },
    Command {
        key: LOG,
        name: "ログの書き出し",
        full_name: "Hako のログの書き出し",
        // "ログ" and "Log" put it before what only starts so, such as the login
        // items of the Mac.
        other_names: &["ログ", "Log", "Logs", "Hako Logs"],
        icon: "/log.svg",
        needed: &[],
        ai: false,
        settings: None,
        is_there: || true,
        opens: false,
        run: log_file::show_file,
    },
    Command {
        key: RESTART,
        name: "Hako を再起動",
        full_name: "Hako を再起動",
        other_names: &["再起動", "Restart Hako", "Restart"],
        icon: "/restart.svg",
        needed: &[],
        ai: false,
        settings: None,
        is_there: || true,
        opens: false,
        run: |app| {
            updates::restart(app);
            Outcome::now(Ok(()))
        },
    },
    #[cfg(feature = "bots")]
    Command {
        key: BOTS,
        name: "Bots",
        full_name: "Hako Bots",
        other_names: &["Bots"],
        icon: "/bots.svg",
        needed: &[],
        ai: true,
        settings: None,
        is_there: || true,
        opens: true,
        run: |app| {
            bots::screen::open(app);
            Outcome::now(Ok(()))
        },
    },
];

/// The id of the item of the command with `key`.
pub fn id(key: &str) -> String {
    items::id(KIND, key)
}

fn on_main_thread(app: &AppHandle, open: fn(&AppHandle)) -> Outcome {
    let handle = app.clone();
    let asked = app.run_on_main_thread(move || open(&handle));
    Outcome::now(asked.map_err(|error| {
        let error = format!("failed to run a command of Hako: {error}");
        log::error!("{error}");
        error
    }))
}

pub struct Commands {
    items: Arc<[Item]>,
}

impl Commands {
    pub fn new() -> Commands {
        Commands::of(COMMANDS.iter().filter(|command| (command.is_there)()))
    }

    /// Those of the newest macOS too, but not the Bots, which not every build has.
    #[cfg(test)]
    pub fn all() -> Commands {
        Commands::of(COMMANDS.iter().filter(|command| command.key != "bots"))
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
            let item = if command.ai { item.of_ai() } else { item };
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

    fn has_actions(&self) -> bool {
        true
    }

    fn actions(&self, key: &str) -> Vec<Action> {
        let settings = find(key).and_then(|command| command.settings);
        settings.map(|_| Action::OpenSettings).into_iter().collect()
    }

    fn act(&self, app: &AppHandle, key: &str, action: Action) -> Outcome {
        match (action, find(key).and_then(|command| command.settings)) {
            (Action::OpenSettings, Some(page)) => {
                settings::open_at(app, page);
                Outcome::now(Ok(()))
            }
            _ => {
                let error = format!("the command {key} has no {action:?}");
                log::error!("{error}");
                Outcome::now(Err(error))
            }
        }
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
    COMMANDS
        .iter()
        .find(|command| command.key == key && (command.is_there)())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::search::{self, Searchable};

    /// What is found among the commands, those of the newest macOS too, and after an app
    /// and a pane of the Mac.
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
        let commands = Commands::all();
        search::search([&apps[..], &panes, &commands.items], query, |_| 0.0)
            .into_iter()
            .map(|item| item.name().to_owned())
            .collect()
    }

    #[test]
    fn shows_each_command_with_the_name_of_hako_beside_it() {
        let commands = Commands::all();
        let shown: Vec<_> = commands
            .items
            .iter()
            .map(|item| (item.name(), item.place()))
            .collect();
        assert_eq!(
            shown,
            [
                ("クリップボード履歴", Some("Hako")),
                ("絵文字と記号", Some("Hako")),
                ("ウィンドウを切り替える", Some("Hako")),
                ("設定", Some("Hako")),
                ("ログの書き出し", Some("Hako")),
                ("Hako を再起動", Some("Hako")),
            ]
        );
    }

    #[test]
    fn all_but_two_open_something_of_hako() {
        let done_at_once: Vec<_> = COMMANDS
            .iter()
            .filter(|command| !command.opens)
            .map(|command| command.key)
            .collect();
        assert_eq!(done_at_once, ["log", "restart"]);
    }

    #[test]
    fn offers_the_settings_of_what_has_more_of_them_than_its_hotkey() {
        let commands = Commands::new();
        assert!(commands.has_actions());
        for command in COMMANDS {
            let actions = commands.actions(command.key);
            let has_more = [CLIPBOARD_HISTORY, EMOJI].contains(&command.key);
            let offered: &[Action] = if has_more {
                &[Action::OpenSettings]
            } else {
                &[]
            };
            assert_eq!(actions, offered, "{}", command.key);
        }
    }

    #[test]
    fn only_what_works_in_claude_code_is_of_the_ai_features() {
        let of_ai: Vec<_> = COMMANDS.iter().filter(|command| command.ai).collect();
        let keys: Vec<_> = of_ai.iter().map(|command| command.key).collect();
        #[cfg(feature = "bots")]
        assert_eq!(keys, ["bots"]);
        #[cfg(not(feature = "bots"))]
        assert_eq!(keys, [""; 0]);
    }

    #[test]
    fn finds_the_settings_first_by_the_name_of_hako() {
        for query in ["ha", "hako"] {
            let of_hako = ["設定", "ログの書き出し", "Hako を再起動"];
            assert_eq!(found(query), of_hako, "{query}");
        }
        // Also those with the letter in their names in English.
        let all = [
            "設定",
            "ログの書き出し",
            "Hako を再起動",
            "クリップボード履歴",
            "ウィンドウを切り替える",
        ];
        assert_eq!(found("h"), all);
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
    fn finds_the_switcher_by_what_it_is_called() {
        for query in [
            "ウィンドウ",
            "うぃんどう",
            "切り替え",
            "window",
            "switch windows",
        ] {
            assert_eq!(found(query), ["ウィンドウを切り替える"], "{query}");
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
    fn shows_the_bots_without_the_name_of_hako_before_them() {
        let all = Commands::new();
        let bots = all.items.iter().find(|item| item.key() == "bots");
        let shown = bots.map(|item| (item.name(), item.place()));
        assert_eq!(shown, Some(("Bots", Some("Hako"))));
    }

    #[cfg(feature = "bots")]
    #[test]
    fn finds_the_bots() {
        let all = Commands::new();
        let found = |query| -> Vec<_> {
            let found = search::search([&all.items[..]], query, |_| 0.0);
            found.into_iter().map(Searchable::name).collect()
        };
        for query in ["bots", "hako b", "hako bots"] {
            assert_eq!(found(query), ["Bots"], "{query}");
        }
        // The shortest name shown comes first among those the name of Hako finds
        // as well, after the settings, which it is a name of.
        let of_hako = ["設定", "Bots", "ログの書き出し", "Hako を再起動"];
        assert_eq!(found("hako"), of_hako);
    }

    #[test]
    fn finds_what_has_hako_restart() {
        for query in ["再起動", "hako を再起動", "restart", "restart hako"] {
            assert_eq!(found(query), ["Hako を再起動"], "{query}");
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
            let (kind, key) = crate::base::items::parse(item.id()).expect("an id");
            assert_eq!(kind, commands.kind());
            assert!(find(key).is_some(), "{key}");
        }
        assert!(find("quit").is_none());
    }
}
