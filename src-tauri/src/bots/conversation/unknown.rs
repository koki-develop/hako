//! What Claude says in a form that Hako does not know: what there is to show of it.

use serde_json::Value;
use serde_json::value::RawValue;

/// How much of it is shown, and of each text in it, in characters.
const ALL: usize = 3000;
const TEXT: usize = 300;
/// How long a list or an object can be that is in one line.
const IN_LINE: usize = 40;

/// What to say in the place of the answer where there is room for a few words.
pub const SHORT: &str = "対応していない形式の返答です";

/// All of it as JSON, without the end of what is long, as an image is.
pub fn shown(raw: &RawValue) -> String {
    let text = serde_json::from_str(raw.get()).map(|mut value| {
        shorten(&mut value);
        pretty(&value, 0)
    });
    start(&text.unwrap_or_else(|_| raw.get().into()), ALL)
}

/// With what fits in a line in one, as a list of numbers would be all of what shows else.
fn pretty(value: &Value, depth: usize) -> String {
    let parts: Vec<_> = match value {
        Value::Array(values) => values.iter().map(|value| (None, value)).collect(),
        Value::Object(values) => values
            .iter()
            .map(|(key, value)| (Some(key), value))
            .collect(),
        _ => return value.to_string(),
    };
    let (start, end) = if value.is_array() {
        ("[", "]")
    } else {
        ("{", "}")
    };
    let join = |depth: usize, between: &str| {
        let parts = parts.iter().map(|(key, value)| {
            let key = key.map(|key| format!("{}: ", Value::from(key.as_str())));
            key.unwrap_or_default() + &pretty(value, depth)
        });
        parts.collect::<Vec<_>>().join(between)
    };
    if value.to_string().len() <= IN_LINE {
        return format!("{start}{}{end}", join(depth, ", "));
    }
    let line = format!("\n{}", "  ".repeat(depth + 1));
    let inside = join(depth + 1, &format!(",{line}"));
    format!("{start}{line}{inside}\n{}{end}", "  ".repeat(depth))
}

/// With more of the same after it, and some of both when they are long.
pub fn joined(before: &str, more: &str) -> String {
    format!("{}\n\n{}", start(before, ALL / 2), start(more, ALL / 2))
}

fn shorten(value: &mut Value) {
    match value {
        Value::String(text) => *text = start(text, TEXT),
        Value::Array(values) => values.iter_mut().for_each(shorten),
        Value::Object(values) => values.values_mut().for_each(shorten),
        _ => {}
    }
}

fn start(text: &str, count: usize) -> String {
    match text.char_indices().nth(count) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(json: String) -> Box<RawValue> {
        RawValue::from_string(json).unwrap()
    }

    #[test]
    fn cuts_what_is_long() {
        let json = |text: &str| raw(format!(r#"{{"a":[{{"b":"{text}"}}]}}"#));
        let fits = "あ".repeat(TEXT);
        assert!(shown(&json(&fits)).contains(&format!("\"{fits}\"")));
        assert!(shown(&json(&format!("{fits}い"))).contains(&format!("\"{fits}…\"")));

        let many = raw(format!("[{}0]", "0,".repeat(ALL)));
        let text = shown(&many);
        assert!(text.ends_with('…') && text.chars().count() == ALL + 1);
        // There is some of each.
        let both = joined(&text, "[1]");
        assert!(both.ends_with("…\n\n[1]") && both.chars().count() < ALL);
    }

    #[test]
    fn has_what_is_short_in_one_line() {
        let json = r#"{"type":"chart","points":[["11/1",201],["11/8",{"ms":196}]],"none":[]}"#;
        let expected = r#"{
  "none": [],
  "points": [["11/1", 201], ["11/8", {"ms": 196}]],
  "type": "chart"
}"#;
        assert_eq!(shown(&raw(json.into())), expected);
    }

    #[test]
    fn shows_half_an_emoji_as_it_is_written() {
        let json = r#"{"a":"\ud83d"}"#;
        assert_eq!(shown(&raw(json.into())), json);
    }
}
