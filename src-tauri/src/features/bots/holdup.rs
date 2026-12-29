//! What a Bot waits for that goes on by itself after a while, in words: in the place of
//! what it does, and under its name in the list. No Tauri types.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Holdup {
    pub says: Cow<'static, str>,
    /// In the list, where the name of the Bot is above it.
    pub short: Cow<'static, str>,
    /// How far it is.
    pub so_far: Option<String>,
}

/// Claude Code tries again by itself, and most of the time that is over before anyone
/// notices.
const TRIES: u32 = 3;

/// What Claude Code says before it tries again.
#[derive(Deserialize)]
struct Retry {
    subtype: String,
    attempt: u32,
    /// None when there was no answer at all.
    error_status: Option<u16>,
}

impl Holdup {
    /// `got` and `whole` are in bytes.
    pub fn download(got: u64, whole: u64) -> Holdup {
        let of = |bytes: u64| bytes / 1_000_000;
        Holdup {
            says: "Claude Code をダウンロードしています".into(),
            short: "ダウンロードしています".into(),
            so_far: Some(format!("{} / {} MB", of(got), of(whole))),
        }
    }

    /// Whether this line of Claude Code only comes once it got through.
    pub fn is_over(line: &str) -> bool {
        #[derive(Deserialize)]
        struct Kind {
            r#type: String,
        }
        serde_json::from_str(line).is_ok_and(|kind: Kind| {
            ["stream_event", "assistant", "result"].contains(&kind.r#type.as_str())
        })
    }

    /// What a line of Claude Code says of that, when it does.
    pub fn read(line: &str) -> Option<Holdup> {
        let retry: Retry = serde_json::from_str(line).ok()?;
        if retry.subtype != "api_retry" || retry.attempt < TRIES {
            return None;
        }
        let (says, short) = match retry.error_status {
            None => (
                "Claude に接続できません。接続できたら再開します。",
                "Claude に接続できません。",
            ),
            Some(500..) => (
                "Claude が混み合っています。接続できたら再開します。",
                "Claude が混み合っています。",
            ),
            Some(_) => return None,
        };
        Some(Holdup {
            says: says.into(),
            short: short.into(),
            so_far: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_claude_code_waits_for_once_that_takes_a_while() {
        let read = |attempt: u32, status: &str| {
            let line = format!(
                r#"{{"type":"system","subtype":"api_retry","attempt":{attempt},"error_status":{status}}}"#
            );
            Holdup::read(&line).map(|holdup| holdup.short)
        };
        assert_eq!(read(2, "null"), None);
        assert_eq!(read(3, "null"), Some("Claude に接続できません。".into()));
        assert_eq!(read(9, "529"), Some("Claude が混み合っています。".into()));
        assert_eq!(read(9, "429"), None);
        let other = r#"{"type":"system","subtype":"init","attempt":3}"#;
        assert_eq!(Holdup::read(other), None);
    }

    #[test]
    fn counts_as_the_finder_does() {
        let holdup = Holdup::download(126_999_999, 332_000_000);
        assert_eq!(holdup.so_far.as_deref(), Some("126 / 332 MB"));
    }
}
