//! The Markdown of what a Bot says, as plain text. It is read as the page draws it
//! (`src/bots/conversation/Markdown.tsx`). No Tauri types.

use comrak::nodes::{AstNode, NodeValue};
use comrak::{Arena, Options, parse_document};

/// How much of a text is read, in characters. What is shown of it is one line.
const READ: usize = 3000;
/// How much there is of the line.
const LINE: usize = 300;

/// The start of the text without its Markdown, in one line.
pub fn line(text: &str) -> String {
    let mut line = String::new();
    for next in lines(text) {
        // These leave room after them already.
        if !line.is_empty() && !line.ends_with(['。', '、', '！', '？', '」', '）']) {
            line.push(' ');
        }
        line.push_str(&next);
    }
    line.chars().take(LINE).collect()
}

/// The first line of the text that has something in it, without its Markdown.
pub fn first_line(text: &str) -> String {
    let first = lines(text).into_iter().next();
    first.unwrap_or_default().chars().take(LINE).collect()
}

/// The lines at the start of the text that have something in them.
fn lines(text: &str) -> Vec<String> {
    // It can be cut in the middle of something, so there is more of it than is shown.
    let start: String = text.chars().take(READ).collect();
    let arena = Arena::new();
    let mut plain = String::new();
    write(parse_document(&arena, &start, &options()), &mut plain);
    let lines = plain.lines().map(|line| {
        let words: Vec<_> = line.split_whitespace().collect();
        words.join(" ")
    });
    lines.filter(|line| !line.is_empty()).collect()
}

fn options() -> Options<'static> {
    let mut options = Options::default();
    // Of what is bold, `**「更新」**を` is too.
    options.extension.cjk_friendly_emphasis = true;
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.tasklist = true;
    options
}

fn write<'a>(node: &'a AstNode<'a>, plain: &mut String) {
    let end = match &node.data.borrow().value {
        NodeValue::Text(text) => {
            plain.push_str(text);
            ""
        }
        NodeValue::Code(code) => {
            plain.push_str(&code.literal);
            ""
        }
        // The page goes on in the same line.
        NodeValue::SoftBreak => " ",
        NodeValue::LineBreak => "\n",
        NodeValue::CodeBlock(code) => {
            plain.push_str(&code.literal);
            "\n"
        }
        NodeValue::TableCell => " ",
        // The one way to have a line break in a table.
        NodeValue::HtmlInline(html) if html.starts_with("<br") => " ",
        // It is shown as it is written, as `Vec<String>` is too.
        NodeValue::HtmlInline(html) => {
            plain.push_str(html);
            ""
        }
        NodeValue::HtmlBlock(html) => {
            plain.push_str(&html.literal);
            "\n"
        }
        value if value.block() => "\n",
        _ => "",
    };
    for child in node.children() {
        write(child, plain);
    }
    plain.push_str(end);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_the_text_without_its_markdown_in_one_line() {
        for (text, expected) in [
            (
                "## 直した所\n\n1. **隠す**前に`a`\n2. [次](https://a.example)\n",
                "直した所 隠す前にa 次",
            ),
            ("```\nls\n```\n終わり", "ls 終わり"),
            ("直しました。\n\n- 「次」\n- a", "直しました。「次」a"),
            ("a < b & `<c>` \\*d", "a < b & <c> *d"),
            (
                "**Tauri（2.12.1）**に上げました。",
                "Tauri（2.12.1）に上げました。",
            ),
            ("**直しました。**次は~~これ~~", "直しました。次はこれ"),
            (
                "| 名前 | 数 |\n| --- | --- |\n| a<br>b | 1 |\n\n終わり",
                "名前 数 a b 1 終わり",
            ),
            ("![絵](a.png)\n\n---\n\n- [x] 済み", "絵 済み"),
            ("Vec<String> を返す", "Vec<String> を返す"),
            ("<details>\na\n</details>", "<details> a </details>"),
            ("一行目\n二行目", "一行目 二行目"),
            ("", ""),
        ] {
            assert_eq!(line(text), expected, "{text}");
        }
    }

    #[test]
    fn has_the_first_line_with_something_in_it() {
        for (text, expected) in [
            ("## 直した所\n\n1. **隠す**前に", "直した所"),
            ("---\n\n![](a.png)\n\n終わり", "終わり"),
            ("| 名前 | 数 |\n| --- | --- |\n| a | 1 |", "名前 数"),
            ("```\n\nls\npwd\n```", "ls"),
            ("一行目  \n二行目", "一行目"),
            ("同じ\n段落", "同じ 段落"),
            ("- **次**を\n- a", "次を"),
            ("", ""),
        ] {
            assert_eq!(first_line(text), expected, "{text}");
        }
    }

    #[test]
    fn leaves_no_markdown_where_it_is_cut() {
        let text = format!("{}**{}**", "あ".repeat(LINE - 2), "い".repeat(9));
        assert_eq!(line(&text), format!("{}いい", "あ".repeat(LINE - 2)));
    }
}
