//! What keeps Claude Code from answering, and how Hako says that in every feature. No Tauri
//! types.

/// Why there is no answer, as far as the user can do something about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The user has to sign in to Claude first.
    SignedOut,
    /// The plan of the user is used up.
    UsedUp,
}

impl Refusal {
    /// By the name that Claude Code has for an error. None for any other.
    pub fn of(error: &str) -> Option<Refusal> {
        match error {
            "authentication_failed" | "no_credential" => Some(Refusal::SignedOut),
            "usage_limit_reached" => Some(Refusal::UsedUp),
            _ => None,
        }
    }

    pub fn says(self) -> &'static str {
        match self {
            Refusal::SignedOut => "Claude へのサインインが必要です。",
            Refusal::UsedUp => "Claude のプランの上限に達しました。",
        }
    }
}

/// The words of the button that opens the page to sign in.
pub const SIGN_IN: &str = "サインイン";

/// The words of the button that gets or starts Claude Code again.
pub const TRY_AGAIN: &str = "再試行";

/// The plan is used up, and the user has Claude go on for more.
pub const PAYS: &str = "プランの上限に達しました。追加料金で続けています。";

/// While Claude Code is on its way the first time.
pub const DOWNLOADS: &str = "Claude Code をダウンロードしています";

pub const NOT_DOWNLOADED: &str = "Claude Code のダウンロードに失敗しました。";

pub const NOT_STARTED: &str = "Claude Code の起動に失敗しました。";

/// How far a download is, as the Finder counts. Both are in bytes.
pub fn so_far(got: u64, whole: u64) -> String {
    let of = |bytes: u64| bytes / 1_000_000;
    format!("{} / {} MB", of(got), of(whole))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_the_user_can_do_something_about() {
        for (error, expected) in [
            ("authentication_failed", Some(Refusal::SignedOut)),
            ("no_credential", Some(Refusal::SignedOut)),
            ("usage_limit_reached", Some(Refusal::UsedUp)),
            ("rate_limit", None),
            ("", None),
        ] {
            assert_eq!(Refusal::of(error), expected, "{error}");
        }
    }

    #[test]
    fn counts_as_the_finder_does() {
        assert_eq!(so_far(126_999_999, 332_000_000), "126 / 332 MB");
    }
}
