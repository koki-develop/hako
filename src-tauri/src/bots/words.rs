//! What a Bot asks before it goes on, and what went wrong, in words. No Tauri types.

use super::conversation::question::About;

pub fn sentence(about: &About) -> String {
    match about {
        About::Run => "このコマンドの実行を許可しますか？".into(),
        About::Edit => "このファイルの書き換えを許可しますか？".into(),
        About::Plan => "この計画で進めますか？".into(),
        About::Use(tool) => format!("{}の使用を許可しますか？", named(tool)),
        About::Ask(question) => question.clone(),
    }
}

/// What a worker wants, after its title.
pub fn wish(about: &About) -> String {
    let what = match about {
        About::Run => "コマンドの実行の許可".into(),
        About::Edit => "ファイルの書き換えの許可".into(),
        About::Plan => "計画の確認".into(),
        About::Use(tool) => format!("{}の使用の許可", named(tool)),
        About::Ask(_) => "質問への回答".into(),
    };
    format!("のワーカーが{what}を求めています")
}

/// What went wrong, as Claude Code calls it (`src/bots/Trouble.tsx`). Empty for what is
/// not shown.
pub fn trouble(error: &str) -> &'static str {
    match error {
        "compaction_failed" => "コンテキストを圧縮できませんでした。",
        "usage_limit_reached" => "Claude のプランの上限に達しました。",
        _ => "",
    }
}

/// A space goes only between Japanese and what is not.
fn named(name: &str) -> String {
    let space = if name.ends_with(|last: char| last.is_ascii_graphic()) {
        " "
    } else {
        ""
    };
    format!("{name}{space}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_in_one_sentence() {
        let uses = |tool: &str| About::Use(tool.into());
        for (about, expected) in [
            (About::Run, "このコマンドの実行を許可しますか？"),
            (About::Edit, "このファイルの書き換えを許可しますか？"),
            (About::Plan, "この計画で進めますか？"),
            (uses("WebFetch"), "WebFetch の使用を許可しますか？"),
            (uses("検索"), "検索の使用を許可しますか？"),
            (About::Ask("色は？".into()), "色は？"),
        ] {
            assert_eq!(sentence(&about), expected);
        }
    }

    #[test]
    fn says_what_a_worker_wants() {
        for (about, expected) in [
            (About::Run, "のワーカーがコマンドの実行の許可を求めています"),
            (
                About::Edit,
                "のワーカーがファイルの書き換えの許可を求めています",
            ),
            (About::Plan, "のワーカーが計画の確認を求めています"),
            (
                About::Use("WebFetch".into()),
                "のワーカーがWebFetch の使用の許可を求めています",
            ),
        ] {
            assert_eq!(wish(&about), expected);
        }
    }
}
