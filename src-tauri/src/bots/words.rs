//! What a Bot asks before it goes on, in words. No Tauri types.

use super::conversation::question::About;

pub fn sentence(about: &About) -> String {
    match about {
        About::Run => "このコマンドの実行を許可しますか？".into(),
        About::Edit => "このファイルの編集を許可しますか？".into(),
        About::Plan => "この計画で進めますか？".into(),
        About::MakeBot(name) => format!("Bot「{name}」の作成を許可しますか？"),
        About::ChangeBot { name, new: None } => format!("Bot「{name}」の更新を許可しますか？"),
        About::ChangeBot {
            name,
            new: Some(new),
        } => format!("Bot「{name}」の名前を「{new}」に変更することを許可しますか？"),
        About::Use(tool) => format!("{}の使用を許可しますか？", named(tool)),
        About::Ask(question) => question.clone(),
    }
}

/// What a worker wants, after its title.
pub fn wish(about: &About) -> String {
    let what = match about {
        About::Run => "コマンドの実行の許可".into(),
        About::Edit => "ファイルの編集の許可".into(),
        About::Plan => "計画の確認".into(),
        About::MakeBot(_) => "Bot の作成の許可".into(),
        About::ChangeBot { .. } => "Bot の更新の許可".into(),
        About::Use(tool) => format!("{}の使用の許可", named(tool)),
        About::Ask(_) => "質問への回答".into(),
    };
    format!("のワーカーが{what}を求めています")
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
        let changes = |new: Option<&str>| About::ChangeBot {
            name: "レビュー".into(),
            new: new.map(String::from),
        };
        for (about, expected) in [
            (About::Run, "このコマンドの実行を許可しますか？"),
            (About::Edit, "このファイルの編集を許可しますか？"),
            (About::Plan, "この計画で進めますか？"),
            (
                About::MakeBot("レビュー".into()),
                "Bot「レビュー」の作成を許可しますか？",
            ),
            (changes(None), "Bot「レビュー」の更新を許可しますか？"),
            (
                changes(Some("調べもの")),
                "Bot「レビュー」の名前を「調べもの」に変更することを許可しますか？",
            ),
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
                "のワーカーがファイルの編集の許可を求めています",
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
