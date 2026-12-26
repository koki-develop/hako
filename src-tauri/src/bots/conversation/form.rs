//! What an MCP server asks the user while one of its tools runs, which MCP calls an
//! elicitation: values for a form, or to open a page. Only what is asked is read here. The
//! page checks what the user fills in, as Claude Code hands it on unchecked.
//! <https://modelcontextprotocol.io/specification/2026-07-28/client/elicitation>

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use url::Url;

use super::line::Text;

#[derive(Debug, PartialEq)]
pub struct Asked {
    pub server: String,
    pub message: String,
    pub wants: Wants,
}

#[derive(Debug, PartialEq)]
pub enum Wants {
    /// With no fields, only a yes or a no.
    Form(Vec<Field>),
    /// To have the user open this page.
    Link(Page),
}

/// A page on the web that a server has the user open, to sign in for example.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    /// As the browser gets it, so that nothing else is shown.
    pub url: String,
    pub host: String,
    /// The host with the letters in it that are not of the alphabet. It can look like the
    /// one of another site, and one in Japanese has them too.
    pub looks: Option<String>,
    /// What the server calls it, when it is to say that the user is done there.
    #[serde(skip)]
    pub id: Option<String>,
}

/// A value that the server wants.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    /// What the server calls it.
    pub key: String,
    pub label: Option<String>,
    pub description: Option<String>,
    pub required: bool,
    #[serde(flatten)]
    pub takes: Takes,
}

/// What can be filled in. `value` is there from the start.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Takes {
    /// As many characters as this. Those are counted as in Unicode.
    Text {
        format: Option<Format>,
        min: Option<u64>,
        max: Option<u64>,
        value: Option<String>,
    },
    Number {
        whole: bool,
        min: Option<f64>,
        max: Option<f64>,
        value: Option<f64>,
    },
    YesNo {
        value: Option<bool>,
    },
    One {
        options: Vec<Pick>,
        value: Option<String>,
    },
    /// As many of them as this.
    Several {
        options: Vec<Pick>,
        min: Option<u64>,
        max: Option<u64>,
        value: Vec<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    Email,
    Uri,
    Date,
    DateTime,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pick {
    pub value: String,
    pub label: String,
}

/// What the user filled in, in words.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Given {
    pub label: String,
    pub value: String,
}

/// What Hako does not know how to ask.
#[derive(Debug, PartialEq)]
pub struct Unknown {
    /// What about it that is, with no word of the server, as it goes in the record.
    pub why: &'static str,
    /// The server and its message, where there are any.
    pub who: Option<(String, String)>,
}

#[derive(Deserialize)]
struct Line<T> {
    request: T,
}

#[derive(Deserialize)]
struct Who {
    mcp_server_name: Text,
    message: Text,
}

#[derive(Deserialize)]
struct Request {
    mode: String,
    url: Option<String>,
    elicitation_id: Option<String>,
    requested_schema: Option<Schema>,
    /// The names of the fields as the server has them, which JSON does not keep.
    #[serde(default)]
    property_order: Vec<String>,
}

#[derive(Deserialize)]
struct Schema {
    properties: HashMap<String, Property>,
    #[serde(default)]
    required: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Property {
    r#type: String,
    title: Option<Text>,
    description: Option<Text>,
    default: Option<Value>,
    format: Option<String>,
    min_length: Option<u64>,
    max_length: Option<u64>,
    minimum: Option<f64>,
    maximum: Option<f64>,
    min_items: Option<u64>,
    max_items: Option<u64>,
    items: Option<Items>,
    #[serde(flatten)]
    options: Options,
}

#[derive(Deserialize)]
struct Items {
    #[serde(flatten)]
    options: Options,
}

/// The three ways there are to name the options.
#[derive(Deserialize)]
struct Options {
    r#enum: Option<Vec<String>>,
    #[serde(rename = "enumNames")]
    names: Option<Vec<String>>,
    #[serde(rename = "oneOf", alias = "anyOf")]
    titled: Option<Vec<Titled>>,
}

#[derive(Deserialize)]
struct Titled {
    r#const: String,
    title: Option<String>,
}

/// Reads the `elicitation` in this line.
pub fn read(line: &str) -> Result<Asked, Unknown> {
    let who = serde_json::from_str::<Line<Who>>(line).ok();
    let who = who.map(|line| (line.request.mcp_server_name.0, line.request.message.0));
    match (wants(line), who) {
        (Ok(wants), Some((server, message))) => Ok(Asked {
            server,
            message,
            wants,
        }),
        (Ok(_), who) => Err(Unknown {
            why: "who asks",
            who,
        }),
        (Err(why), who) => Err(Unknown { why, who }),
    }
}

fn wants(line: &str) -> Result<Wants, &'static str> {
    let Line::<Request> { request } = serde_json::from_str(line).map_err(|_| "its shape")?;
    match (request.mode.as_str(), request.url, request.requested_schema) {
        ("url", Some(url), _) => {
            let page = page(&url, request.elicitation_id).ok_or("its address")?;
            Ok(Wants::Link(page))
        }
        ("form", _, Some(schema)) => Ok(Wants::Form(fields(schema, request.property_order)?)),
        _ => Err("its mode"),
    }
}

/// None when it is not for a browser: any other address could have an app do something, or
/// open a file. One with a name and a password is made to look like another site.
fn page(url: &str, id: Option<String>) -> Option<Page> {
    let url = Url::parse(url).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let host = url.host_str()?.to_string();
    let (looks, _) = idna::domain_to_unicode(&host);
    Some(Page {
        looks: Some(looks).filter(|looks| *looks != host),
        host,
        url: url.into(),
        id,
    })
}

/// The page that the user is done with, by the name that its server has for it.
#[derive(Debug, PartialEq, Deserialize)]
pub struct Done {
    #[serde(rename = "mcp_server_name")]
    pub server: String,
    #[serde(rename = "elicitation_id")]
    pub id: String,
}

/// Which one that is, when this line says so. Only servers of MCP 2025-11-25 do.
pub fn done(line: &str) -> Option<Done> {
    #[derive(Deserialize)]
    struct Line {
        subtype: String,
        #[serde(flatten)]
        done: Done,
    }

    let line: Line = serde_json::from_str(line).ok()?;
    (line.subtype == "elicitation_complete").then_some(line.done)
}

/// What was filled in, as the user saw it.
pub fn given(fields: &[Field], content: &Map<String, Value>) -> Vec<Given> {
    let given = fields.iter().filter_map(|field| {
        Some(Given {
            label: field.label.clone().unwrap_or_else(|| field.key.clone()),
            value: in_words(&field.takes, content.get(&field.key)?),
        })
    });
    given.collect()
}

fn in_words(takes: &Takes, value: &Value) -> String {
    let label = |options: &[Pick], value: &str| {
        let option = options.iter().find(|option| option.value == value);
        option.map_or(value.into(), |option| option.label.clone())
    };
    match (takes, value) {
        (Takes::YesNo { .. }, Value::Bool(is)) => if *is { "はい" } else { "いいえ" }.into(),
        (Takes::One { options, .. }, Value::String(value)) => label(options, value),
        (Takes::Several { options, .. }, Value::Array(values)) => {
            let values = values.iter().filter_map(Value::as_str);
            let labels: Vec<_> = values.map(|value| label(options, value)).collect();
            if labels.is_empty() {
                "選択なし".into()
            } else {
                labels.join("、")
            }
        }
        // Without the seconds and the time zone, which the page added.
        (
            Takes::Text {
                format: Some(Format::DateTime),
                ..
            },
            Value::String(value),
        ) => value
            .get(..16)
            .map_or(value.clone(), |value| value.replace('T', " ")),
        (_, Value::String(value)) => value.clone(),
        (_, value) => value.to_string(),
    }
}

fn fields(schema: Schema, order: Vec<String>) -> Result<Vec<Field>, &'static str> {
    let Schema {
        mut properties,
        required,
    } = schema;
    let mut fields = Vec::new();
    for key in order {
        let property = properties.remove(&key).ok_or("its order")?;
        let some = |text: Option<Text>| text.map(|text| text.0).filter(|text| !text.is_empty());
        fields.push(Field {
            required: required.contains(&key),
            label: some(property.title.clone()),
            description: some(property.description.clone()),
            takes: takes(property)?,
            key,
        });
    }
    if properties.is_empty() {
        Ok(fields)
    } else {
        Err("its order")
    }
}

fn takes(property: Property) -> Result<Takes, &'static str> {
    let Property {
        default, options, ..
    } = property;
    let text = default.as_ref().and_then(|value| value.as_str());
    let some = |options: Vec<Pick>| match options.len() {
        0 => Err("a field without options"),
        _ => Ok(options),
    };
    Ok(match property.r#type.as_str() {
        "string" => match options.all() {
            Some(options) => {
                let options = some(options)?;
                Takes::One {
                    value: text.filter(|text| has(&options, text)).map(String::from),
                    options,
                }
            }
            None => Takes::Text {
                format: property.format.as_deref().and_then(format),
                min: property.min_length,
                max: property.max_length,
                value: text.map(String::from),
            },
        },
        kind @ ("number" | "integer") => Takes::Number {
            whole: kind == "integer",
            min: property.minimum.filter(is_meant),
            max: property.maximum.filter(is_meant),
            value: default.and_then(|value| value.as_f64()),
        },
        "boolean" => Takes::YesNo {
            value: default.and_then(|value| value.as_bool()),
        },
        "array" => {
            let options = property.items.and_then(|items| items.options.all());
            let options = some(options.ok_or("a list without options")?)?;
            let chosen = default.as_ref().and_then(|value| value.as_array());
            let chosen = chosen.into_iter().flatten().filter_map(|one| one.as_str());
            Takes::Several {
                value: chosen
                    .filter(|one| has(&options, one))
                    .map(String::from)
                    .collect(),
                options,
                min: property.min_items,
                max: property.max_items,
            }
        }
        _ => return Err("the type of a field"),
    })
}

/// Some libraries write the ends of what JavaScript can count to where there are none.
fn is_meant(end: &f64) -> bool {
    const LAST: f64 = 9_007_199_254_740_991.0;
    end.abs() < LAST
}

/// None is one that nothing is known of, and then any text goes.
fn format(name: &str) -> Option<Format> {
    Some(match name {
        "email" => Format::Email,
        "uri" => Format::Uri,
        "date" => Format::Date,
        "date-time" => Format::DateTime,
        _ => return None,
    })
}

fn has(options: &[Pick], value: &str) -> bool {
    options.iter().any(|option| option.value == value)
}

impl Options {
    /// Each of them once.
    fn all(self) -> Option<Vec<Pick>> {
        let mut options: Vec<Pick> = Vec::new();
        for option in self.named()? {
            if !has(&options, &option.value) {
                options.push(option);
            }
        }
        Some(options)
    }

    fn named(self) -> Option<Vec<Pick>> {
        if let Some(titled) = self.titled {
            let option = |Titled { r#const, title }: Titled| Pick {
                label: title.unwrap_or_else(|| r#const.clone()),
                value: r#const,
            };
            return Some(titled.into_iter().map(option).collect());
        }
        let mut names = self.names.unwrap_or_default().into_iter();
        let options = self.r#enum?.into_iter().map(|value| Pick {
            label: names.next().unwrap_or_else(|| value.clone()),
            value,
        });
        Some(options.collect())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The parts of the lines are as Claude Code 2.1.356 wrote them.
    fn asks(mode: &str, more: &str) -> Result<Asked, Unknown> {
        read(&format!(
            r#"{{"type":"control_request","request_id":"1","request":{{"subtype":"elicitation","mcp_server_name":"deploy","message":"どれ？","mode":"{mode}",{more}}}}}"#
        ))
    }

    fn takes(property: &str) -> Value {
        let form = format!(
            r#""requested_schema":{{"type":"object","properties":{{"a":{property}}}}},"property_order":["a"]"#
        );
        let Wants::Form(fields) = asks("form", &form).unwrap().wants else {
            panic!();
        };
        serde_json::to_value(&fields[0].takes).unwrap()
    }

    #[test]
    fn reads_the_fields_in_the_order_of_the_server() {
        let form = r#""requested_schema":{"type":"object","properties":{"b":{"type":"string","title":"環境","description":"デプロイ先"},"a":{"type":"boolean"}},"required":["b"]},"property_order":["b","a"]"#;
        let asked = asks("form", form).unwrap();
        assert_eq!((&*asked.server, &*asked.message), ("deploy", "どれ？"));
        let Wants::Form(fields) = asked.wants else {
            panic!();
        };
        assert_eq!(
            serde_json::to_value(fields).unwrap(),
            json!([
                {
                    "key": "b", "label": "環境", "description": "デプロイ先", "required": true,
                    "type": "text", "format": null, "min": null, "max": null, "value": null,
                },
                {
                    "key": "a", "label": null, "description": null, "required": false,
                    "type": "yesNo", "value": null,
                },
            ])
        );
        let empty = r#""requested_schema":{"type":"object","properties":{}},"property_order":[]"#;
        assert_eq!(asks("form", empty).unwrap().wants, Wants::Form(Vec::new()));
    }

    #[test]
    fn reads_what_each_field_takes() {
        let options = json!([{ "value": "r", "label": "赤" }, { "value": "g", "label": "緑" }]);
        for (property, expected) in [
            (
                r#"{"type":"string","minLength":3,"maxLength":5,"default":"abc"}"#,
                json!({ "type": "text", "format": null, "min": 3, "max": 5, "value": "abc" }),
            ),
            (
                r#"{"type":"string","format":"date-time"}"#,
                json!({ "type": "text", "format": "dateTime", "min": null, "max": null, "value": null }),
            ),
            (
                r#"{"type":"number","minimum":0.5,"maximum":10,"default":1.5}"#,
                json!({ "type": "number", "whole": false, "min": 0.5, "max": 10.0, "value": 1.5 }),
            ),
            (
                r#"{"type":"integer","minimum":1}"#,
                json!({ "type": "number", "whole": true, "min": 1.0, "max": null, "value": null }),
            ),
            (
                r#"{"type":"boolean","default":true}"#,
                json!({ "type": "yesNo", "value": true }),
            ),
            (
                r#"{"type":"string","enum":["r","g"],"enumNames":["赤","緑"]}"#,
                json!({ "type": "one", "options": options, "value": null }),
            ),
            (
                r#"{"type":"string","oneOf":[{"const":"r","title":"赤"},{"const":"g","title":"緑"}],"default":"g"}"#,
                json!({ "type": "one", "options": options, "value": "g" }),
            ),
            (
                r#"{"type":"array","minItems":1,"maxItems":2,"items":{"anyOf":[{"const":"r","title":"赤"},{"const":"g","title":"緑"}]},"default":["g"]}"#,
                json!({ "type": "several", "options": options, "min": 1, "max": 2, "value": ["g"] }),
            ),
            // Zod writes these ends where there are none.
            (
                r#"{"type":"integer","minimum":-9007199254740991,"maximum":9007199254740991}"#,
                json!({ "type": "number", "whole": true, "min": null, "max": null, "value": null }),
            ),
            (
                r#"{"type":"string","enum":["r","r"]}"#,
                json!({ "type": "one", "options": [{ "value": "r", "label": "r" }], "value": null }),
            ),
            // The default is none of the options.
            (
                r#"{"type":"array","items":{"type":"string","enum":["r"]},"default":["g"]}"#,
                json!({
                    "type": "several", "options": [{ "value": "r", "label": "r" }],
                    "min": null, "max": null, "value": [],
                }),
            ),
        ] {
            assert_eq!(takes(property), expected, "{property}");
        }
    }

    #[test]
    fn reads_a_page_that_is_for_a_browser() {
        for (url, shown, host, looks) in [
            ("https://a.com/b?c=d", "https://a.com/b?c=d", "a.com", None),
            (
                "http://localhost:80/a",
                "http://localhost/a",
                "localhost",
                None,
            ),
            (
                "https://gıthub.com",
                "https://xn--gthub-n4a.com/",
                "xn--gthub-n4a.com",
                Some("gıthub.com"),
            ),
            (
                "https://例え.jp/あ",
                "https://xn--r8jz45g.jp/%E3%81%82",
                "xn--r8jz45g.jp",
                Some("例え.jp"),
            ),
            // As a browser reads them: what the user sees is where it goes.
            (
                r"https:\\\\evil.com\\@github.com",
                "https://evil.com/@github.com",
                "evil.com",
                None,
            ),
            (
                r"https://evil\n.com/\ngithub.com",
                "https://evil.com/github.com",
                "evil.com",
                None,
            ),
        ] {
            let asked = asks("url", &format!(r#""url":"{url}","elicitation_id":"e1""#));
            let page = Page {
                url: shown.into(),
                host: host.into(),
                looks: looks.map(String::from),
                id: Some("e1".into()),
            };
            assert_eq!(asked.unwrap().wants, Wants::Link(page));
        }
        for url in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "https://github.com@a.com/",
            "a.com",
        ] {
            let asked = asks("url", &format!(r#""url":"{url}""#));
            assert_eq!(asked.unwrap_err().why, "its address", "{url}");
        }
    }

    #[test]
    fn hears_that_the_user_is_done_with_a_page() {
        // As Claude Code 2.1.356 wrote it.
        let line = r#"{"type":"system","subtype":"elicitation_complete","mcp_server_name":"deploy","elicitation_id":"e1","uuid":"1"}"#;
        let expected = Done {
            server: "deploy".into(),
            id: "e1".into(),
        };
        assert_eq!(done(line), Some(expected));
        assert_eq!(done(&line.replace("_complete", "_new")), None);
    }

    #[test]
    fn says_what_it_does_not_know_and_nothing_of_the_server() {
        let form = |properties: &str, order: &str| {
            format!(
                r#""requested_schema":{{"type":"object","properties":{properties}}},"property_order":{order}"#
            )
        };
        for (mode, more, expected) in [
            ("voice", r#""url":"a""#, "its mode"),
            ("url", r#""a":1"#, "its mode"),
            ("form", r#""requested_schema":[]"#, "its shape"),
            (
                "form",
                &form(r#"{"a":{"type":"object"}}"#, r#"["a"]"#),
                "the type of a field",
            ),
            (
                "form",
                &form(
                    r#"{"a":{"type":"array","items":{"type":"string"}}}"#,
                    r#"["a"]"#,
                ),
                "a list without options",
            ),
            (
                "form",
                &form(r#"{"a":{"type":"string","enum":[]}}"#, r#"["a"]"#),
                "a field without options",
            ),
            (
                "form",
                &form(r#"{"a":{"type":"string"}}"#, "[]"),
                "its order",
            ),
        ] {
            let who = Some(("deploy".into(), "どれ？".into()));
            let expected = Unknown { why: expected, who };
            assert_eq!(asks(mode, more), Err(expected), "{more}");
        }
        assert_eq!(
            read(r#"{"request":{"subtype":"elicitation"}}"#)
                .unwrap_err()
                .who,
            None
        );
    }

    #[test]
    fn says_what_was_filled_in_as_the_user_saw_it() {
        let form = r#""requested_schema":{"properties":{"a":{"type":"boolean","title":"テスト"},"b":{"type":"string","oneOf":[{"const":"r","title":"赤"}]},"c":{"type":"array","items":{"enum":["x","y"],"enumNames":["一","二"]}},"d":{"type":"string","format":"date-time"},"e":{"type":"number"},"f":{"type":"string"}}},"property_order":["f","e","d","c","b","a"]"#;
        let Wants::Form(fields) = asks("form", form).unwrap().wants else {
            panic!();
        };
        let content = json!({
            "a": true, "b": "r", "c": ["x", "y"], "d": "2026-12-31T18:00:00+09:00", "e": 0.5,
        });
        let given = given(&fields, content.as_object().unwrap());
        let given: Vec<_> = given.iter().map(|one| (&*one.label, &*one.value)).collect();
        assert_eq!(
            given,
            [
                ("e", "0.5"),
                ("d", "2026-12-31 18:00"),
                ("c", "一、二"),
                ("b", "赤"),
                ("テスト", "はい"),
            ]
        );
    }
}
