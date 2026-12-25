//! What an extension says of itself in its folder: `extension.json`, which names it and
//! the files in the folder that are its icon and its script. It is read each time it is
//! needed, so that whoever writes an extension sees what they changed at once. Pure, no
//! Tauri types.

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde_json::{Map, Value};

/// The file in the folder of an extension.
const FILE_NAME: &str = "extension.json";

/// What the icon can be, by the end of its name.
const PICTURES: [&str; 2] = ["svg", "png"];

/// An extension in its folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extension {
    /// What it is known by.
    pub name: String,
    /// What the user reads.
    pub title: String,
    /// Without links, and so are the files.
    pub folder: PathBuf,
    pub icon: PathBuf,
    /// What it starts with, in its folder.
    pub script: PathBuf,
}

/// Reads the extension in the folder at `place`, which is called like it. What is wrong with
/// it is said in words that go in the record.
pub fn read(place: &Path) -> Result<Extension, String> {
    let extension = read_as_it_is(place)?;
    if place
        .file_name()
        .is_none_or(|called| called != extension.name.as_str())
    {
        return Err("its folder is not called like it".to_owned());
    }
    Ok(extension)
}

/// The same, whatever the folder is called.
pub fn read_as_it_is(place: &Path) -> Result<Extension, String> {
    let folder = place
        .canonicalize()
        .map_err(|error| format!("its folder cannot be read: {error}"))?;
    let written = fs::read(folder.join(FILE_NAME))
        .map_err(|error| format!("{FILE_NAME} cannot be read: {error}"))?;
    let Ok(Value::Object(fields)) = serde_json::from_slice(&written) else {
        return Err(format!("{FILE_NAME} is no JSON object"));
    };

    let name = text(&fields, "name")?;
    if !is_name(name) {
        return Err("its name has more than small letters, digits and hyphens".to_owned());
    }
    let title = text(&fields, "title")?.trim();
    let icon = file(&folder, text(&fields, "icon")?).ok_or("its icon is not in its folder")?;
    if !is_picture(&icon) {
        return Err("its icon is neither an SVG nor a PNG".to_owned());
    }
    let script = file(&folder, text(&fields, "run")?).ok_or("its script is not in its folder")?;
    Ok(Extension {
        name: name.to_owned(),
        title: title.to_owned(),
        folder,
        icon,
        script,
    })
}

/// Whether an extension can be called this. It is the name of its folder, and goes in the
/// record.
pub fn is_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-'))
}

/// The file at `path` in the folder of an extension, or nothing when there is none, or it
/// is outside, wherever a link leads.
pub fn file(folder: &Path, path: &str) -> Option<PathBuf> {
    let file = folder.join(path).canonicalize().ok()?;
    (stays_inside(path) && file.starts_with(folder) && file.is_file()).then_some(file)
}

/// Whether the path leads nowhere else than into the folder it is taken from, links aside.
pub fn stays_inside(path: &str) -> bool {
    Path::new(path)
        .components()
        .all(|part| matches!(part, Component::CurDir | Component::Normal(_)))
}

fn text<'a>(fields: &'a Map<String, Value>, name: &str) -> Result<&'a str, String> {
    fields
        .get(name)
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| format!("{FILE_NAME} has no {name}"))
}

fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            PICTURES
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use serde_json::json;

    use super::*;
    use crate::testing::Folder;

    fn npm() -> Value {
        json!({
            "name": "npm",
            "title": "npm パッケージを検索",
            "icon": "icon.svg",
            "run": "search.sh",
        })
    }

    /// The folder of an extension that says this of itself.
    fn extension(folder: &Folder, says: &Value) -> PathBuf {
        let path = folder.join("npm");
        fs::create_dir_all(path.join("bin")).unwrap();
        for file in [
            "icon.svg",
            "icon.PNG",
            "icon.jpg",
            "search.sh",
            "bin/search.sh",
        ] {
            fs::write(path.join(file), "").unwrap();
        }
        fs::write(path.join(FILE_NAME), says.to_string()).unwrap();
        path
    }

    fn with(field: &str, value: Value) -> Value {
        let mut says = npm();
        says[field] = value;
        says
    }

    #[test]
    fn reads_the_extension_for_npm_of_this_repository() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../extensions/npm");
        assert!(read(&path).unwrap().script.ends_with("npm/search.sh"));
    }

    #[test]
    fn reads_what_an_extension_says_of_itself() {
        let folder = Folder::new();
        let path = extension(&folder, &npm()).canonicalize().unwrap();
        assert_eq!(
            read(&path),
            Ok(Extension {
                name: "npm".to_owned(),
                title: "npm パッケージを検索".to_owned(),
                icon: path.join("icon.svg"),
                script: path.join("search.sh"),
                folder: path,
            })
        );
    }

    #[test]
    fn takes_a_script_further_down_a_png_and_what_it_does_not_know() {
        for (field, value) in [
            ("run", json!("bin/search.sh")),
            ("run", json!("./search.sh")),
            ("icon", json!("icon.PNG")),
            ("author", json!({ "name": "someone" })),
        ] {
            let folder = Folder::new();
            let path = extension(&folder, &with(field, value.clone()));
            assert!(read(&path).is_ok(), "{field}: {value}");
        }
    }

    #[test]
    fn needs_each_of_the_four_as_a_text() {
        for field in ["name", "title", "icon", "run"] {
            let mut lacking = npm();
            lacking.as_object_mut().unwrap().remove(field);
            for says in [
                lacking,
                with(field, Value::Null),
                with(field, json!(" ")),
                with(field, json!(1)),
            ] {
                let folder = Folder::new();
                assert_eq!(
                    read(&extension(&folder, &says)),
                    Err(format!("extension.json has no {field}")),
                    "{says}"
                );
            }
        }
    }

    #[test]
    fn refuses_a_name_that_is_no_name_or_not_that_of_the_folder() {
        for name in ["Npm", "n pm", "../npm", "npm/", "えぬぴーえむ", "npm2"] {
            let folder = Folder::new();
            let path = extension(&folder, &with("name", json!(name)));
            assert!(read(&path).is_err(), "{name}");
        }
    }

    #[test]
    fn refuses_files_that_are_not_there_or_not_what_they_should_be() {
        for (field, value) in [
            ("run", "gone.sh"),
            ("run", "bin"),
            ("run", "/bin/ls"),
            ("run", "../npm/search.sh"),
            ("icon", "gone.svg"),
            ("icon", "icon.jpg"),
            ("icon", "search.sh"),
        ] {
            let folder = Folder::new();
            let path = extension(&folder, &with(field, json!(value)));
            assert!(read(&path).is_err(), "{field}: {value}");
        }
    }

    #[test]
    fn refuses_a_link_that_leads_out_of_the_folder() {
        let folder = Folder::new();
        fs::write(folder.join("outside.sh"), "").unwrap();
        let path = extension(&folder, &with("run", json!("link.sh")));
        symlink(folder.join("outside.sh"), path.join("link.sh")).unwrap();
        assert_eq!(
            read(&path),
            Err("its script is not in its folder".to_owned())
        );
    }

    #[test]
    fn reads_an_extension_whose_folder_is_a_link_to_where_it_is_written() {
        let folder = Folder::new();
        let path = extension(&folder, &npm());
        let written = folder.join("written-here");
        fs::rename(&path, &written).unwrap();
        symlink(&written, &path).unwrap();
        assert_eq!(
            read(&path).unwrap().script,
            written.canonicalize().unwrap().join("search.sh")
        );

        let other = folder.join("other");
        symlink(&written, &other).unwrap();
        assert_eq!(
            read(&other),
            Err("its folder is not called like it".to_owned())
        );
    }

    #[test]
    fn says_so_when_there_is_nothing_to_read() {
        let folder = Folder::new();
        assert!(read(&folder.join("npm")).is_err());

        let path = extension(&folder, &npm());
        for written in ["", "{", "[]", "npm"] {
            fs::write(path.join(FILE_NAME), written).unwrap();
            assert_eq!(
                read(&path),
                Err("extension.json is no JSON object".to_owned()),
                "{written}"
            );
        }
    }
}
