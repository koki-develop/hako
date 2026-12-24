//! What the script of an extension answers: the JSON of the screen to show. All of it is
//! right or none of it is shown, as a list that lacks a row looks like one that is whole.
//! What Hako does not know in it is passed over. Pure, no Tauri types.

use serde::{Deserialize, Serialize};
use tauri::Url;

use super::manifest;

/// A screen, as the page gets it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Screen {
    List { rows: Vec<Row> },
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Row {
    title: String,
    subtitle: Option<String>,
    detail: Option<String>,
    /// The first is what Enter does.
    #[serde(default, deserialize_with = "none_when_null")]
    actions: Vec<Action>,
}

/// What can be done with a row.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "Written")]
pub struct Action {
    name: String,
    does: Does,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Does {
    /// Opens this address in the browser.
    Open(String),
    /// Copies this text.
    Copy(String),
    /// Runs another script of the extension, with what it is started with.
    Run(Vec<String>),
}

/// An action as a script writes it.
#[derive(Deserialize)]
struct Written {
    name: String,
    open: Option<String>,
    copy: Option<String>,
    run: Option<Vec<String>>,
}

impl TryFrom<Written> for Action {
    type Error = &'static str;

    fn try_from(written: Written) -> Result<Action, &'static str> {
        let does = match (written.open, written.copy, written.run) {
            (Some(open), None, None) => Does::Open(address(&open).ok_or("no web address")?),
            (None, Some(copy), None) => Does::Copy(copy),
            (None, None, Some(run)) if can_run(&run) => Does::Run(run),
            _ => return Err("not one thing to do"),
        };
        if written.name.trim().is_empty() {
            return Err("no name");
        }
        Ok(Action {
            name: written.name,
            does,
        })
    }
}

/// What was answered is no screen. It says nothing more, as that goes in the record.
#[derive(Debug, PartialEq, Eq)]
pub struct Unreadable;

/// What a script that did not fail answered: nothing at all, or a screen.
pub fn read(written: &[u8]) -> Result<Option<Screen>, Unreadable> {
    if written.trim_ascii().is_empty() {
        return Ok(None);
    }
    let screen: Screen = serde_json::from_slice(written).map_err(|_| Unreadable)?;
    let Screen::List { rows } = &screen;
    if rows.iter().any(|row| row.title.trim().is_empty()) {
        return Err(Unreadable);
    }
    Ok(Some(screen))
}

/// Whether these can start a script: which one of the folder it is comes first, and no
/// program can be handed a zero. Whether the script is there is looked at when it is to run.
fn can_run(run: &[String]) -> bool {
    run.first()
        .is_some_and(|script| manifest::stays_inside(script))
        && !run.iter().any(|part| part.contains('\0'))
}

/// The address as macOS takes it, if it is one of the web.
pub fn address(written: &str) -> Option<String> {
    let address = Url::parse(written).ok()?;
    matches!(address.scheme(), "http" | "https").then(|| address.into())
}

fn none_when_null<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<Action>, D::Error> {
    Ok(Option::deserialize(from)?.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn answer(written: &Value) -> Result<Option<Screen>, Unreadable> {
        read(written.to_string().as_bytes())
    }

    fn list(rows: Value) -> Value {
        json!({ "type": "list", "rows": rows })
    }

    /// What comes of a row with one action.
    fn action(written: Value) -> Result<Option<Screen>, Unreadable> {
        answer(&list(json!([{ "title": "zod", "actions": [written] }])))
    }

    fn row(title: &str) -> Row {
        Row {
            title: title.to_owned(),
            subtitle: None,
            detail: None,
            actions: Vec::new(),
        }
    }

    #[test]
    fn reads_a_list_with_all_there_is() {
        let screen = answer(&list(json!([
            {
                "title": "zod",
                "subtitle": "TypeScript-first schema declaration",
                "detail": "↓ 500M/週",
                "actions": [
                    { "name": "npm で開く", "open": "https://www.npmjs.com/package/zod" },
                    { "name": "名前をコピー", "copy": "zod" },
                    { "name": "README を見る", "run": ["./readme.sh", "zod"] },
                ],
            },
            { "title": "yup" },
        ])));
        let act = |name: &str, does| Action {
            name: name.to_owned(),
            does,
        };
        let zod = Row {
            subtitle: Some("TypeScript-first schema declaration".to_owned()),
            detail: Some("↓ 500M/週".to_owned()),
            actions: vec![
                act(
                    "npm で開く",
                    Does::Open("https://www.npmjs.com/package/zod".to_owned()),
                ),
                act("名前をコピー", Does::Copy("zod".to_owned())),
                act(
                    "README を見る",
                    Does::Run(vec!["./readme.sh".to_owned(), "zod".to_owned()]),
                ),
            ],
            ..row("zod")
        };
        assert_eq!(
            screen,
            Ok(Some(Screen::List {
                rows: vec![zod, row("yup")]
            }))
        );
    }

    #[test]
    fn hands_the_page_what_each_action_does() {
        let screen = action(json!({ "name": "コピー", "copy": "zod" }))
            .unwrap()
            .unwrap();
        assert_eq!(
            serde_json::to_value(screen).unwrap(),
            json!({
                "type": "list",
                "rows": [{
                    "title": "zod",
                    "subtitle": null,
                    "detail": null,
                    "actions": [{ "name": "コピー", "does": { "copy": "zod" } }],
                }],
            })
        );
    }

    #[test]
    fn an_answer_without_rows_is_a_list_that_found_nothing() {
        assert_eq!(
            answer(&list(json!([]))),
            Ok(Some(Screen::List { rows: Vec::new() }))
        );
    }

    #[test]
    fn no_answer_is_no_screen() {
        for written in ["", "\n", " \t\r\n"] {
            assert_eq!(read(written.as_bytes()), Ok(None), "{written:?}");
        }
    }

    /// `jq` writes null for what a package does not have.
    #[test]
    fn null_is_what_is_not_there() {
        assert_eq!(
            answer(&list(json!([
                { "title": "zod", "subtitle": null, "detail": null, "actions": null },
            ]))),
            Ok(Some(Screen::List {
                rows: vec![row("zod")]
            }))
        );
        assert!(
            action(
                json!({ "name": "開く", "open": "https://a.example", "copy": null, "run": null })
            )
            .is_ok()
        );
    }

    #[test]
    fn passes_over_what_it_does_not_know() {
        assert_eq!(
            answer(&json!({
                "type": "list",
                "filter": true,
                "rows": [{ "title": "zod", "color": "red" }],
            })),
            Ok(Some(Screen::List {
                rows: vec![row("zod")]
            }))
        );
    }

    #[test]
    fn one_row_that_is_wrong_makes_all_of_it_wrong() {
        for wrong in [
            json!({}),
            json!({ "title": null }),
            json!({ "title": " " }),
            json!({ "title": 1 }),
            json!({ "title": "yup", "subtitle": 1 }),
            json!({ "title": "yup", "actions": {} }),
            json!("yup"),
        ] {
            assert_eq!(
                answer(&list(json!([{ "title": "zod" }, wrong]))),
                Err(Unreadable),
                "{wrong}"
            );
        }
    }

    #[test]
    fn refuses_what_is_no_screen_it_knows() {
        for wrong in [
            json!({ "type": "grid", "rows": [] }),
            json!({ "rows": [] }),
            json!({ "type": "list" }),
            json!({ "type": "list", "rows": null }),
            json!([]),
            json!(null),
        ] {
            assert_eq!(answer(&wrong), Err(Unreadable), "{wrong}");
        }
        for wrong in [
            &b"{"[..],
            b"npm",
            b"{\"type\":\"list\",\"rows\":[]} more",
            b"\xff",
        ] {
            assert_eq!(read(wrong), Err(Unreadable), "{wrong:?}");
        }
    }

    #[test]
    fn an_action_does_one_thing_and_has_a_name() {
        for wrong in [
            json!({ "name": "何もしない" }),
            json!({ "name": "両方", "open": "https://a.example", "copy": "a" }),
            json!({ "name": "両方", "copy": "a", "run": ["./a.sh"] }),
            json!({ "copy": "a" }),
            json!({ "name": "", "copy": "a" }),
        ] {
            assert_eq!(action(wrong.clone()), Err(Unreadable), "{wrong}");
        }
    }

    #[test]
    fn opens_addresses_of_the_web_alone() {
        for wrong in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "x-apple.systempreferences:",
            "/Applications/Safari.app",
            "example.com",
            "",
        ] {
            assert_eq!(
                action(json!({ "name": "開く", "open": wrong })),
                Err(Unreadable),
                "{wrong}"
            );
        }
        // As macOS takes no address with a letter like these in it.
        assert_eq!(
            address("HTTP://example.com/探す?q=a b").as_deref(),
            Some("http://example.com/%E6%8E%A2%E3%81%99?q=a%20b")
        );
    }

    #[test]
    fn runs_only_what_can_be_started() {
        for wrong in [
            json!([]),
            json!(["./a.sh", 1]),
            json!(["./a.sh", "a\u{0}b"]),
            json!(["../a.sh"]),
            json!(["/bin/echo"]),
            json!("./a.sh"),
        ] {
            assert_eq!(
                action(json!({ "name": "動かす", "run": wrong })),
                Err(Unreadable),
                "{wrong}"
            );
        }
    }
}
