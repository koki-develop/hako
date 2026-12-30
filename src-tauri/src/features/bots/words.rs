//! What a Bot asks before it goes on, in words. No Tauri types.

use hako_runner::messages::{Day, When};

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
        About::MakeSchedule(name) => format!("スケジュール「{name}」の作成を許可しますか？"),
        About::ChangeSchedule(name) => format!("スケジュール「{name}」の更新を許可しますか？"),
        About::Use(tool) => spaced(tool, "の使用を許可しますか？"),
        About::Ask(question)
        | About::OfServer {
            message: question, ..
        } => question.clone(),
    }
}

/// When something is to be done, such as `毎週月曜 10:00`.
pub fn when(when: &When) -> String {
    when_in(when, jiff::ZonedDateTime::now().year())
}

/// A date of another year than this one has its year.
fn when_in(when: &When, this_year: i16) -> String {
    use Day::{Fri, Mon, Sat, Sun, Thu, Tue, Wed};
    let short = |number: &str| number.trim_start_matches('0').to_string();
    // As in `9:00`, and `0:30`.
    let clock = |time: &str| time.strip_prefix('0').unwrap_or(time).to_string();
    match when {
        When::Daily { time } => format!("毎日 {}", clock(time)),
        When::Weekly { days, time } => {
            // A Bot can give them in any order.
            let mut days = days.clone();
            days.sort();
            let days = match days.as_slice() {
                [Mon, Tue, Wed, Thu, Fri] => "平日".into(),
                [Mon, Tue, Wed, Thu, Fri, Sat, Sun] => "毎日".into(),
                [day] => format!("毎週{}曜", of_week(*day)),
                days => {
                    let days: String = days.iter().map(|day| of_week(*day)).collect();
                    format!("毎週{days}")
                }
            };
            format!("{days} {}", clock(time))
        }
        When::Monthly { day, time } => format!("毎月{day}日 {}", clock(time)),
        When::Interval { minutes } if minutes % 60 == 0 => format!("{}時間ごと", minutes / 60),
        When::Interval { minutes } => format!("{minutes}分ごと"),
        When::Once { date, time } => {
            let mut parts = date.splitn(3, '-').map(short);
            let mut next = || parts.next().unwrap_or_default();
            let (year, month, day) = (next(), next(), next());
            let is_this = year == this_year.to_string();
            let year = if is_this { String::new() } else { year + "/" };
            format!("{year}{month}/{day} {}", clock(time))
        }
    }
}

fn of_week(day: Day) -> &'static str {
    match day {
        Day::Mon => "月",
        Day::Tue => "火",
        Day::Wed => "水",
        Day::Thu => "木",
        Day::Fri => "金",
        Day::Sat => "土",
        Day::Sun => "日",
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
        About::MakeSchedule(_) => "スケジュールの作成の許可".into(),
        About::ChangeSchedule(_) => "スケジュールの更新の許可".into(),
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
    use serde_json::json;

    use super::*;

    fn server_asks(wants: Wanted) -> About {
        About::OfServer {
            server: "deploy".into(),
            message: "どの環境？".into(),
            wants,
        }
    }

    #[test]
    fn says_when_something_is_to_be_done() {
        for (is, expected) in [
            (json!({"repeat": "daily", "time": "09:00"}), "毎日 9:00"),
            (json!({"repeat": "daily", "time": "00:30"}), "毎日 0:30"),
            (
                json!({"repeat": "weekly", "days": ["mon"], "time": "10:00"}),
                "毎週月曜 10:00",
            ),
            (
                json!({"repeat": "weekly", "days": ["mon", "wed", "sun"], "time": "10:00"}),
                "毎週月水日 10:00",
            ),
            (
                json!({"repeat": "weekly", "days": ["mon", "tue", "wed", "thu", "fri"], "time": "10:00"}),
                "平日 10:00",
            ),
            (
                json!({"repeat": "monthly", "day": 31, "time": "10:00"}),
                "毎月31日 10:00",
            ),
            (json!({"repeat": "interval", "minutes": 90}), "90分ごと"),
            (json!({"repeat": "interval", "minutes": 120}), "2時間ごと"),
            (
                json!({"repeat": "once", "date": "2027-01-05", "time": "09:00"}),
                "1/5 9:00",
            ),
            (
                json!({"repeat": "once", "date": "2028-01-05", "time": "09:00"}),
                "2028/1/5 9:00",
            ),
            (
                json!({"repeat": "weekly", "days": ["fri", "mon"], "time": "10:00"}),
                "毎週月金 10:00",
            ),
        ] {
            let is: When = serde_json::from_value(is).unwrap();
            assert_eq!(when_in(&is, 2027), expected);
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
