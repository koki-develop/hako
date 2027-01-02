//! What keeps a Bot from going on, in words: in its conversation, where its answer would
//! be, and under its name in the list. No Tauri types.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use hako_runner::messages::Unread;
use serde::{Deserialize, Serialize};

use crate::base::ai::words::{self, Refusal};

/// It can quote what the user has, and is not for the record. The next Hako reads what this
/// one had (`talks/handover.rs`).
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trouble {
    pub says: Cow<'static, str>,
    /// In the list, where the name of the Bot is above it. Empty when that says nothing
    /// of it.
    pub short: Cow<'static, str>,
    /// In the words of Claude Code or of macOS.
    pub why: Option<String>,
    /// The settings that Claude Code cannot read.
    pub files: Vec<File>,
    /// The words of the button that has the Bot go on, once the user can do that.
    pub goes_on: Option<Cow<'static, str>>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct File {
    /// Its path, from the home folder of the user.
    pub name: String,
    pub path: PathBuf,
    pub errors: Vec<Error>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Error {
    /// Empty when it is the file as a whole.
    pub setting: String,
    pub message: String,
}

const HALTED: &str = "Claude Code の hook が処理を停止しました。";

const AGAIN: Option<Cow<'static, str>> = Some(Cow::Borrowed("再試行"));
const GO_ON: Option<Cow<'static, str>> = Some(Cow::Borrowed("再開"));
const SIGN_IN: Option<Cow<'static, str>> = Some(Cow::Borrowed(words::SIGN_IN));

impl Trouble {
    /// There is no Claude Code to run.
    pub fn no_claude_code() -> Trouble {
        Trouble {
            says: words::NOT_DOWNLOADED.into(),
            short: "ダウンロードに失敗しました。".into(),
            goes_on: AGAIN,
            ..Trouble::default()
        }
    }

    pub fn not_started(why: String) -> Trouble {
        Trouble {
            says: words::NOT_STARTED.into(),
            short: "起動に失敗しました。".into(),
            why: said(why),
            goes_on: AGAIN,
            ..Trouble::default()
        }
    }

    pub fn settings(unread: Vec<Unread>, home: &Path) -> Trouble {
        let mut files: Vec<File> = Vec::new();
        for Unread {
            file,
            path: setting,
            message,
        } in unread
        {
            let path = PathBuf::from(file);
            let error = Error { setting, message };
            match files.iter_mut().find(|file| file.path == path) {
                Some(file) => file.errors.push(error),
                None => files.push(File {
                    name: match path.strip_prefix(home) {
                        Ok(rest) => format!("~/{}", rest.display()),
                        Err(_) => path.display().to_string(),
                    },
                    path,
                    errors: vec![error],
                }),
            }
        }
        Trouble {
            says: "Claude Code の設定に誤りがあります。".into(),
            short: "設定に誤りがあります。".into(),
            files,
            goes_on: AGAIN,
            ..Trouble::default()
        }
    }

    /// Claude Code ended while it was at work.
    pub fn broke_off(why: String) -> Trouble {
        Trouble {
            says: "Claude Code が異常終了しました。".into(),
            short: "異常終了しました。".into(),
            why: said(why),
            goes_on: GO_ON,
            ..Trouble::default()
        }
    }

    /// Hako ended while the Bot was at work.
    pub fn stopped() -> Trouble {
        Trouble {
            says: "作業中に停止しました。".into(),
            short: "作業中に停止しました。".into(),
            goes_on: GO_ON,
            ..Trouble::default()
        }
    }

    pub fn no_conversation(why: String) -> Trouble {
        Trouble {
            says: "会話の履歴の読み込みに失敗しました。".into(),
            why: said(why),
            goes_on: AGAIN,
            ..Trouble::default()
        }
    }

    /// A worker cannot go on, as the folder that it worked in is gone.
    pub fn no_folder() -> Trouble {
        Trouble {
            says: "作業フォルダが見つからないため再開できません。".into(),
            ..Trouble::default()
        }
    }

    /// Nor without what Claude Code kept of it, which it deletes after a month.
    pub fn no_log() -> Trouble {
        Trouble {
            says: "会話の履歴が見つからないため再開できません。".into(),
            ..Trouble::default()
        }
    }

    /// Claude Code could not make the conversation shorter. It says why in one text, which
    /// also says that it could not, and has no other sign of a plan that is used up.
    pub fn not_compacted(why: &str) -> Trouble {
        let why = why
            .strip_prefix("Error during compaction: ")
            .or_else(|| why.strip_prefix("Error: "))
            .unwrap_or(why);
        if why.starts_with("You've hit your ") || why.starts_with("You're out of ") {
            return Trouble::used_up();
        }
        Trouble {
            says: "コンテキストの圧縮に失敗しました。".into(),
            short: "コンテキストの圧縮に失敗しました。".into(),
            why: said(why.into()),
            ..Trouble::default()
        }
    }

    /// The plan is used up, and the user has Claude go on for more.
    pub fn pays() -> Trouble {
        Trouble {
            says: words::PAYS.into(),
            ..Trouble::default()
        }
    }

    /// A hook of the user kept something from Claude that the user did not write, or cannot
    /// get back.
    pub fn blocked(whys: &[String]) -> Trouble {
        Trouble {
            says: "Claude Code の hook がメッセージをブロックしました。".into(),
            short: "ブロックされました。".into(),
            why: said(whys.join("\n")),
            ..Trouble::default()
        }
    }

    /// A hook of the user stopped the Bot in the middle of what it did, or before it
    /// answered.
    pub fn halted(whys: &[String]) -> Trouble {
        Trouble {
            says: HALTED.into(),
            short: "処理が停止しました。".into(),
            why: said(whys.join("\n")),
            ..Trouble::default()
        }
    }

    fn used_up() -> Trouble {
        Trouble {
            says: Refusal::UsedUp.says().into(),
            short: "プランの上限に達しました。".into(),
            ..Trouble::default()
        }
    }

    /// Whether the Bot was at something, which it does not go on with by itself.
    pub fn is_in_the_middle(&self) -> bool {
        self.goes_on == GO_ON
    }

    /// Whether a hook of the user stopped the Bot.
    pub fn is_halt(&self) -> bool {
        self.says == HALTED
    }

    /// Whether the user has to sign in to Claude, before what they said gets there.
    pub fn is_signed_out(&self) -> bool {
        self.goes_on == SIGN_IN
    }

    /// What Claude Code says in the place of an answer, with the name that it has for it.
    pub fn answer(error: &str, text: String) -> Trouble {
        match Refusal::of(error) {
            Some(Refusal::SignedOut) => Trouble {
                says: Refusal::SignedOut.says().into(),
                short: "サインインが必要です。".into(),
                goes_on: SIGN_IN,
                ..Trouble::default()
            },
            Some(Refusal::UsedUp) => Trouble::used_up(),
            None => Trouble {
                says: "Claude からエラーが返りました。".into(),
                short: "エラーが返りました。".into(),
                why: said(text),
                ..Trouble::default()
            },
        }
    }
}

fn said(why: String) -> Option<String> {
    let why = why.trim();
    (!why.is_empty()).then(|| why.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_what_is_wrong_in_each_file_together() {
        let unread = |file: &str, path: &str, message: &str| Unread {
            file: file.into(),
            path: path.into(),
            message: message.into(),
        };
        let trouble = Trouble::settings(
            vec![
                unread("/Users/a/.claude/settings.json", "one", "1"),
                unread("/Library/a.json", "", "2"),
                unread("/Users/a/.claude/settings.json", "two", "3"),
            ],
            Path::new("/Users/a"),
        );
        let files = trouble.files.iter().map(|file| {
            let settings = file.errors.iter().map(|error| error.setting.as_str());
            (file.name.as_str(), settings.collect())
        });
        let expected: [(&str, Vec<&str>); 2] = [
            ("~/.claude/settings.json", vec!["one", "two"]),
            ("/Library/a.json", vec![""]),
        ];
        assert_eq!(files.collect::<Vec<_>>(), expected);
    }

    #[test]
    fn says_why_when_there_is_something_to_say() {
        assert_eq!(Trouble::broke_off(" \n".into()).why, None);
        let answer = Trouble::answer("unknown", "API Error: 400 a\n".into());
        assert_eq!(answer.why.as_deref(), Some("API Error: 400 a"));
        assert_eq!(Trouble::answer("no_credential", "a".into()).why, None);
    }
}
