//! What a Bot asks before it goes on, in words. No Tauri types.

use super::conversation::question::{About, Wanted};
use super::markdown;

pub fn sentence(about: &About) -> String {
    match about {
        About::Run => "このコマンドの実行を許可しますか？".into(),
        About::Edit => "このファイルの編集を許可しますか？".into(),
        About::Plan => "この計画で進めますか？".into(),
        About::MakeBot(name) => format!("Bot「{name}」の作成を許可しますか？"),
        About::ChangeBot(name) => format!("Bot「{name}」の更新を許可しますか？"),
        About::RenameBot(name) => format!("Bot「{name}」の名前の変更を許可しますか？"),
        About::Use(tool) => format!("{}の使用を許可しますか？", named(tool)),
        About::Ask(question)
        | About::OfServer {
            message: question, ..
        } => question.clone(),
    }
}

/// The notice of it, in one line. It is under the name of the Bot, so it says when it is
/// not the Bot that asks.
pub fn notice(about: &About) -> String {
    match about {
        About::OfServer {
            server,
            message,
            wants,
        } => {
            let what = match wants {
                Wanted::Answer => "質問",
                Wanted::Confirmation => "確認",
                Wanted::Visit => "リンク",
            };
            let message = message.lines().find(|line| !line.trim().is_empty());
            let message = message.map_or(String::new(), |line| format!(": {}", line.trim()));
            format!("MCP サーバー「{server}」からの{what}{message}")
        }
        about => markdown::first_line(&sentence(about)),
    }
}

/// What a worker wants, after its title.
pub fn wish(about: &About) -> String {
    let what = match about {
        About::Run => "コマンドの実行の許可".into(),
        About::Edit => "ファイルの編集の許可".into(),
        About::Plan => "計画の確認".into(),
        About::MakeBot(_) => "Bot の作成の許可".into(),
        About::ChangeBot(_) => "Bot の更新の許可".into(),
        About::RenameBot(_) => "Bot の名前の変更の許可".into(),
        About::Use(tool) => format!("{}の使用の許可", named(tool)),
        About::Ask(_) => "質問への回答".into(),
        About::OfServer { server, wants, .. } => {
            let what = match wants {
                Wanted::Answer => "質問への回答",
                Wanted::Confirmation => "確認への回答",
                Wanted::Visit => "リンクの確認",
            };
            format!(" MCP サーバー「{server}」からの{what}")
        }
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
    fn says_in_a_notice_when_a_server_asks() {
        let asks = |message: &str| {
            notice(&About::OfServer {
                server: "deploy".into(),
                message: message.into(),
                wants: Wanted::Visit,
            })
        };
        let who = "MCP サーバー「deploy」からのリンク";
        assert_eq!(asks("\n接続して\nね"), format!("{who}: 接続して"));
        assert_eq!(asks(" "), who);
        assert_eq!(notice(&About::Ask("**どれ**？".into())), "どれ？");
    }

    #[test]
    fn asks_in_one_sentence() {
        let uses = |tool: &str| About::Use(tool.into());
        for (about, expected) in [
            (About::Run, "このコマンドの実行を許可しますか？"),
            (About::Edit, "このファイルの編集を許可しますか？"),
            (About::Plan, "この計画で進めますか？"),
            (
                About::MakeBot("レビュー".into()),
                "Bot「レビュー」の作成を許可しますか？",
            ),
            (
                About::ChangeBot("レビュー".into()),
                "Bot「レビュー」の更新を許可しますか？",
            ),
            (
                About::RenameBot("レビュー".into()),
                "Bot「レビュー」の名前の変更を許可しますか？",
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
                About::OfServer {
                    server: "deploy".into(),
                    message: "どれ？".into(),
                    wants: Wanted::Answer,
                },
                "のワーカーが MCP サーバー「deploy」からの質問への回答を求めています",
            ),
            (
                About::Use("WebFetch".into()),
                "のワーカーがWebFetch の使用の許可を求めています",
            ),
        ] {
            assert_eq!(wish(&about), expected);
        }
    }
}
