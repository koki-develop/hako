//! Which folder may use which, as `ARCHITECTURE.md` says. It reads the code as text, so
//! it needs no macOS.

use std::fs;
use std::path::{Path, PathBuf};

/// The folders, each of which may use itself and those before it.
const LAYERS: [&str; 4] = ["support", "base", "features", "app"];

/// What is in `src/` beside the folders.
const AT_THE_ROOT: [&str; 4] = ["layers.rs", "lib.rs", "main.rs", "testing.rs"];

/// What of `lib.rs` everything may use.
const OF_THE_ROOT: [&str; 2] = ["commit", "testing"];

/// What broke the rules before they were there. It only gets shorter: one that is
/// gone from the code fails too, until it is taken out here.
const TO_MEND: &[&str] = &[
    "base/hotkey.rs -> app::commands",
    "base/hotkey.rs -> app::welcome",
    "base/hotkey.rs -> features::apps",
    "base/hotkey.rs -> features::clipboard",
    "base/hotkey.rs -> features::switcher",
    "base/hotkey.rs -> features::window_management",
    "base/hotkey/apps.rs -> features::apps",
    "base/launcher.rs -> features::apps",
    "base/launcher.rs -> features::clipboard",
    "base/launcher.rs -> features::extensions",
    "base/permissions.rs -> features::clipboard",
    "base/permissions.rs -> features::switcher",
    "base/windows.rs -> features::clipboard",
    "base/windows.rs -> features::switcher",
    "features/bots/attach.rs -> features::clipboard",
    "features/bots/screen.rs -> features::clipboard",
];

fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// `code` in one line, without its comments and the modules of tests at its top level.
/// A file of tests alone keeps to the rules.
fn without_tests(code: &str) -> String {
    let mut kept = String::new();
    let mut lines = code.lines();
    let mut is_for_tests = false;
    let mut is_in_a_module = false;
    while let Some(line) = lines.next() {
        let is_a_module = !line.starts_with([' ', '/']) && line.contains("mod ");
        if line.starts_with("#[cfg(test)") || line.starts_with("#[cfg(all(test,") {
            is_for_tests = true;
        } else if !line.starts_with("#[") {
            if is_for_tests && is_a_module {
                if line.ends_with('{') {
                    lines.by_ref().find(|line| *line == "}");
                }
                is_for_tests = false;
                continue;
            }
            is_for_tests = false;
        }
        if line == "}" {
            is_in_a_module = false;
        } else if is_a_module && line.ends_with('{') {
            is_in_a_module = true;
        }
        let line = line.split("//").next().unwrap_or_default().trim();
        if is_in_a_module {
            // One `super` up from there is the module of the file.
            let line = line.replace("super::", "\u{0}super::");
            let line = line.replace("super::\u{0}", "super::");
            let line = line.replace("\u{0}super::super::", "super::");
            kept += &line.replace("\u{0}super::", "self::");
        } else {
            kept += line;
        }
        kept.push(' ');
    }
    kept
}

/// The paths in `code` that start at the root, or above the module `of` that it is in,
/// from the root on, with each `use` of several taken apart.
fn paths(code: &str, of: &[&str]) -> Vec<String> {
    let is_of_a_path = |c: char| c.is_alphanumeric() || c == '_' || c == ':';
    let mut found = Vec::new();
    for start in ["crate::", "super::"] {
        for (at, _) in code.match_indices(start) {
            if code[..at].ends_with(is_of_a_path) {
                continue;
            }
            let mut rest = &code[at..];
            let mut above = of.len();
            while let Some(after) = rest.strip_prefix("super::") {
                rest = after;
                above = above.saturating_sub(1);
            }
            let before = match rest.strip_prefix("crate::") {
                Some(after) => {
                    rest = after;
                    String::new()
                }
                None => of[..above].iter().map(|name| format!("{name}::")).collect(),
            };
            let end = rest.find(|c| !is_of_a_path(c)).unwrap_or(rest.len());
            let before = before + &rest[..end];
            match rest[end..].strip_prefix('{') {
                None => found.push(before),
                Some(inner) => found.extend(taken_apart(&before, inner).0),
            }
        }
    }
    found
}

/// What is in the braces that `rest` is in, each with `before`, and how long that is.
fn taken_apart(before: &str, rest: &str) -> (Vec<String>, usize) {
    let (mut found, mut start, mut at) = (Vec::new(), 0, 0);
    while let Some(byte) = rest.as_bytes().get(at) {
        match byte {
            b'{' => {
                let before = format!("{before}{}", rest[start..at].trim());
                let (inner, length) = taken_apart(&before, &rest[at + 1..]);
                found.extend(inner);
                at += 1 + length;
                start = at;
                continue;
            }
            b',' | b'}' => {
                let name = rest[start..at].trim();
                if !name.is_empty() {
                    found.push(format!("{before}{name}"));
                }
                if *byte == b'}' {
                    return (found, at + 1);
                }
                start = at + 1;
            }
            _ => {}
        }
        at += 1;
    }
    (found, at)
}

/// What the module `of` must not use, of the paths in its `code`.
fn wrong(code: &str, of: &[&str]) -> Vec<String> {
    let place = |name: &str| LAYERS.iter().position(|layer| *layer == name);
    let from = place(of[0]);
    let mut wrong: Vec<_> = paths(&without_tests(code), of)
        .iter()
        .filter_map(|path| {
            let mut names = path
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .filter(|name| !name.is_empty());
            let Some(layer) = names.next() else {
                return Some("all of it".to_owned());
            };
            let module = names.next().unwrap_or("all of it");
            let is_right = match place(layer) {
                None => OF_THE_ROOT.contains(&layer),
                to if to == from => layer != "features" || of.get(1) == Some(&module),
                to => to < from,
            };
            (!is_right).then(|| format!("{layer}::{module}"))
        })
        .collect();
    wrong.sort();
    wrong.dedup();
    wrong
}

#[test]
fn each_folder_uses_only_those_under_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    let mut found = Vec::new();
    for file in files {
        let within = file.strip_prefix(&root).unwrap().to_str().unwrap();
        if AT_THE_ROOT.contains(&within) {
            continue;
        }
        let of: Vec<_> = within.trim_end_matches(".rs").split('/').collect();
        assert!(
            LAYERS.contains(&of[0]),
            "{within} is in none of the folders"
        );
        let code = fs::read_to_string(&file).unwrap();
        found.extend(
            wrong(&code, &of)
                .iter()
                .map(|to| format!("{within} -> {to}")),
        );
    }
    found.sort();
    assert_eq!(found, TO_MEND);
}

#[test]
fn finds_what_a_module_must_not_use() {
    let launcher = ["base", "launcher"];
    let apps = ["features", "apps"];
    for (code, of, found) in [
        (
            "use crate::features::apps;",
            &launcher[..],
            &["features::apps"][..],
        ),
        ("crate::app::quit::ask(app);", &launcher, &["app::quit"]),
        (
            "use super::super::features::apps;",
            &launcher,
            &["features::apps"],
        ),
        ("use crate::apps;", &launcher, &["apps::all of it"]),
        (
            "use crate::{support::{lock, icon::{self, Icon}},\n    features::{apps, bots}};",
            &launcher,
            &["features::apps", "features::bots"],
        ),
        (
            "#[cfg(test)]\nmod testing;\nuse crate::app::menu;",
            &launcher,
            &["app::menu"],
        ),
        (
            "#[cfg(test)]\nmod tests {\n    use crate::app::menu;\n}",
            &launcher,
            &[],
        ),
        ("// crate::app::menu", &launcher, &[]),
        (
            "use super::windows; use crate::support::lock;",
            &launcher,
            &[],
        ),
        (
            "use super::switcher::press;",
            &apps,
            &["features::switcher"],
        ),
        (
            "use crate::features::{apps::uninstall, switcher};",
            &apps,
            &["features::switcher"],
        ),
        (
            "use super::super::apps::scan;",
            &["features", "apps", "catalog"],
            &[],
        ),
        (
            "mod mac {\n    use super::super::running;\n}",
            &["features", "apps", "platform"],
            &[],
        ),
        (
            "mod mac {\n    use super::super::super::switcher;\n}",
            &["features", "apps", "platform"],
            &["features::switcher"],
        ),
        ("use crate::*;", &launcher, &["all of it"]),
        (
            "#[cfg(all(test, target_os = \"macos\"))]\n#[expect(dead_code)]\nmod tests {\n    use crate::app::menu;\n}",
            &launcher,
            &[],
        ),
        (
            "mod mac {\n    use super::super::switcher;\n}",
            &apps,
            &["features::switcher"],
        ),
        (
            "pub use crate::features::apps;",
            &["base"],
            &["features::apps"],
        ),
    ] {
        assert_eq!(wrong(code, of), found, "{code}");
    }
}
