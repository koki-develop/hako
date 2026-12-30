//! What a Bot asks before it goes on, in words. No Tauri types.

use super::conversation::question::{About, Wanted};

pub fn sentence(about: &About) -> String {
    match about {
        About::Run => "このコマンドの実行を許可しますか？".into(),
        About::Edit => "このファイルの編集を許可しますか？".into(),
        About::Plan => "この計画で進めますか？".into(),
        About::MakeBot(name) => format!("Bot「{name}」の作成を許可しますか？"),
        About::ChangeBot(name) => format!("Bot「{name}」の更新を許可しますか？"),
        About::RenameBot(name) => format!("Bot「{name}」の名前の変更を許可しますか？"),
        About::MessageBot(name) => format!("Bot「{name}」へのメッセージの送信を許可しますか？"),
        About::Use(tool) => spaced(tool, "の使用を許可しますか？"),
        About::Ask(question)
        | About::OfServer {
            message: question, ..
        } => question.clone(),
    }
}

/// The notice of it, which is under the name of the Bot. It says only what kind of answer
/// the Bot waits for: the rest is in the conversation.
pub fn notice(about: &About) -> String {
    format!("{}を求めています", kind(about))
}

/// The same when a worker with this title asks.
pub fn notice_of_worker(title: &str, about: &About) -> String {
    of_worker(title, &notice(about))
}

/// The notice of a worker with this title that Hako cut off.
pub fn notice_of_stopped_worker(title: &str) -> String {
    of_worker(title, "作業中に停止しました")
}

fn of_worker(title: &str, says: &str) -> String {
    format!("「{title}」{}", spaced("のワーカーが", says))
}

/// What a worker wants, after its title. The conversation says what it is about.
pub fn wish(about: &About) -> String {
    let what = match about {
        About::Plan => "計画の確認".into(),
        About::Use(tool) => spaced(tool, "の使用の許可"),
        About::OfServer { server, wants, .. } => {
            format!("MCP サーバー「{server}」からの{}", of_server(*wants))
        }
        about => kind(about),
    };
    spaced("のワーカーが", &format!("{what}を求めています"))
}

/// The kind of answer.
fn kind(about: &About) -> String {
    match about {
        About::Run => "コマンドの実行の許可".into(),
        About::Edit => "ファイルの編集の許可".into(),
        About::Use(_) => "ツールの使用の許可".into(),
        About::Plan => "計画の承認".into(),
        About::MakeBot(_) => "Bot の作成の許可".into(),
        About::ChangeBot(_) => "Bot の更新の許可".into(),
        About::RenameBot(_) => "Bot の名前の変更の許可".into(),
        About::MessageBot(_) => "メッセージの送信の許可".into(),
        About::Ask(_) => "質問への回答".into(),
        About::OfServer { wants, .. } => format!("MCP サーバーからの{}", of_server(*wants)),
    }
}

fn of_server(wants: Wanted) -> &'static str {
    match wants {
        Wanted::Answer => "質問への回答",
        Wanted::Confirmation => "確認への回答",
        Wanted::Visit => "リンクの確認",
    }
}

/// One after the other. A space goes only between Japanese and what is not.
fn spaced(before: &str, after: &str) -> String {
    let is_other = |char: Option<char>| char.is_some_and(|char| char.is_ascii_graphic());
    let space = if is_other(before.chars().last()) == is_other(after.chars().next()) {
        ""
    } else {
        " "
    };
    format!("{before}{space}{after}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server_asks(wants: Wanted) -> About {
        About::OfServer {
            server: "deploy".into(),
            message: "どの環境？".into(),
            wants,
        }
    }

    #[test]
    fn says_in_a_notice_what_kind_of_answer_it_waits_for() {
        for (about, expected) in [
            (About::Run, "コマンドの実行の許可を求めています"),
            (About::Edit, "ファイルの編集の許可を求めています"),
            (
                About::Use("WebFetch".into()),
                "ツールの使用の許可を求めています",
            ),
            (About::Plan, "計画の承認を求めています"),
            (About::Ask("色は？".into()), "質問への回答を求めています"),
            (
                About::MakeBot("レビュー".into()),
                "Bot の作成の許可を求めています",
            ),
            (
                About::ChangeBot("レビュー".into()),
                "Bot の更新の許可を求めています",
            ),
            (
                About::RenameBot("レビュー".into()),
                "Bot の名前の変更の許可を求めています",
            ),
            (
                About::MessageBot("レビュー".into()),
                "メッセージの送信の許可を求めています",
            ),
            (
                server_asks(Wanted::Answer),
                "MCP サーバーからの質問への回答を求めています",
            ),
            (
                server_asks(Wanted::Confirmation),
                "MCP サーバーからの確認への回答を求めています",
            ),
            (
                server_asks(Wanted::Visit),
                "MCP サーバーからのリンクの確認を求めています",
            ),
        ] {
            assert_eq!(notice(&about), expected);
            // No space between Japanese and Japanese.
            let space = if expected.starts_with(['B', 'M']) {
                " "
            } else {
                ""
            };
            assert_eq!(
                notice_of_worker("CI の修正", &about),
                format!("「CI の修正」のワーカーが{space}{expected}")
            );
        }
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
                About::Ask("色は？".into()),
                "のワーカーが質問への回答を求めています",
            ),
            (
                About::MakeBot("レビュー".into()),
                "のワーカーが Bot の作成の許可を求めています",
            ),
            (
                About::ChangeBot("レビュー".into()),
                "のワーカーが Bot の更新の許可を求めています",
            ),
            (
                About::RenameBot("レビュー".into()),
                "のワーカーが Bot の名前の変更の許可を求めています",
            ),
            (
                server_asks(Wanted::Answer),
                "のワーカーが MCP サーバー「deploy」からの質問への回答を求めています",
            ),
            (
                server_asks(Wanted::Confirmation),
                "のワーカーが MCP サーバー「deploy」からの確認への回答を求めています",
            ),
            (
                server_asks(Wanted::Visit),
                "のワーカーが MCP サーバー「deploy」からのリンクの確認を求めています",
            ),
            (
                About::Use("WebFetch".into()),
                "のワーカーが WebFetch の使用の許可を求めています",
            ),
            (
                About::Use("検索".into()),
                "のワーカーが検索の使用の許可を求めています",
            ),
        ] {
            assert_eq!(wish(&about), expected);
        }
    }
}
