//! Reading the panes of System Settings from its files: each pane is an extension
//! whose Info.plist says it is one, with its name and the settings inside it in the
//! languages of macOS. No Tauri types.

use std::fs;
use std::path::{Path, PathBuf};

use plist::{Dictionary, Value};

use super::condition::{Condition, Preference};

/// What an extension says it is when it is a pane.
const PANE: &str = "com.apple.Settings.extension.ui";

/// Some text in the language of Hako, and in English when that is another text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    pub own: String,
    pub english: Option<String>,
}

impl Text {
    #[cfg(test)]
    pub fn new(own: &str, english: &str) -> Text {
        Text {
            own: own.to_owned(),
            english: Some(english.to_owned()),
        }
    }

    /// The text in each language, or the English one alone when there is no other.
    fn of(own: Option<String>, english: Option<String>) -> Option<Text> {
        match (own, english) {
            (Some(own), english) => Some(Text { own, english }),
            (None, Some(english)) => Some(Text {
                own: english,
                english: None,
            }),
            (None, None) => None,
        }
    }
}

/// A pane, whether it is there on this Mac or not.
#[derive(Debug, PartialEq, Eq)]
pub struct Pane {
    /// Its identifier, which the address that opens it has.
    pub id: String,
    pub path: PathBuf,
    pub name: Text,
    /// What it is like under some condition: hidden, or with another name.
    pub faces: Vec<Face>,
    pub inside: Vec<Inside>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Face {
    pub when: Condition,
    pub hidden: bool,
    pub name: Option<Text>,
    /// The type whose icon it has.
    pub icon: Option<String>,
}

/// A setting inside a pane.
#[derive(Debug, PartialEq, Eq)]
pub struct Inside {
    /// The part of the pane it is in, which the address has.
    pub anchor: String,
    pub title: Text,
    /// What Apple has it found by besides its title.
    pub words: Vec<String>,
    pub only: Option<Only>,
}

/// The Macs a setting is there on, when it is not on all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Only {
    Portable,
    Desktop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    /// The one Hako is in.
    Own,
    English,
}

/// Whether two names of languages are of the same language, whatever region each
/// says: macOS has some texts in `en_GB` and in no other English.
pub fn is_same(one: &str, other: &str) -> bool {
    let language = |name: &str| name.split(['-', '_']).next().map(str::to_lowercase);
    language(one) == language(other)
}

/// Which of the languages something is in to take for a language, if one will do.
pub type Prefer = dyn Fn(&[String], Language) -> Option<String>;

/// The panes in `folder` that an address can open, by name of their file. A file
/// that cannot be read is recorded, and costs what is in it alone.
pub fn panes(folder: &Path, prefer: &Prefer) -> Vec<Pane> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) => {
            log::error!("failed to look for panes in {}: {error}", folder.display());
            return Vec::new();
        }
    };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "appex")
        })
        .collect();
    paths.sort();
    paths
        .into_iter()
        .filter_map(|path| {
            pane(&path, prefer).unwrap_or_else(|error| {
                log::error!("failed to read a pane of System Settings: {error}");
                None
            })
        })
        .collect()
}

/// The pane at `path`, or nothing when it is another extension or no address opens
/// it.
fn pane(path: &Path, prefer: &Prefer) -> Result<Option<Pane>, String> {
    let info = dictionary(&path.join("Contents/Info.plist"))?;
    let Some(extension) = child(&info, "EXAppExtensionAttributes") else {
        return Ok(None);
    };
    let empty = Dictionary::new();
    let about = child(extension, "SettingsExtensionAttributes").unwrap_or(&empty);
    let opens = is_true(about, "allowsXAppleSystemPreferencesURLScheme");
    if text(extension, "EXExtensionPointIdentifier").as_deref() != Some(PANE) || !opens {
        return Ok(None);
    }
    let id = text(&info, "CFBundleIdentifier")
        .ok_or_else(|| format!("{} has no identifier", path.display()))?;

    let resources = path.join("Contents/Resources");
    let names = table(&resources, "InfoPlist", prefer)?;
    let name = "CFBundleDisplayName";
    // The name in its Info.plist is often one that Apple alone uses, so it comes
    // after every other.
    let name = Text::of(names.own(name), names.english(name))
        .or_else(|| Text::of(None, text(&info, name)))
        .or_else(|| Text::of(None, text(&info, "CFBundleName")))
        .ok_or_else(|| format!("{} has no name", path.display()))?;

    let inside = match text(about, "searchTermsFileName") {
        // A pane with nothing inside can name a file that is not there.
        Some(file) => inside(&resources, &file, prefer).unwrap_or_else(|error| {
            log::error!("failed to read what is in a pane of System Settings: {error}");
            Vec::new()
        }),
        None => Vec::new(),
    };
    Ok(Some(Pane {
        id,
        path: path.to_owned(),
        name,
        faces: faces(about, &resources, prefer)?,
        inside,
    }))
}

fn faces(about: &Dictionary, resources: &Path, prefer: &Prefer) -> Result<Vec<Face>, String> {
    let faces: Vec<&Dictionary> = dictionaries(about, "representations").collect();
    // Few panes have a name in it, and it is a large file.
    let names = if faces.iter().any(|face| face.contains_key("sidebar-name")) {
        table(resources, "Localizable", prefer)?
    } else {
        Table::default()
    };
    let faces = faces.into_iter().map(|face| {
        let preferences: Vec<Preference> = dictionaries(face, "values_from_preferences")
            .filter_map(|value| Some((text(value, "domain")?, text(value, "key")?)))
            .collect();
        Face {
            when: Condition::parse(text(face, "predicate").as_deref(), &preferences),
            hidden: is_true(face, "hidden"),
            name: text(face, "sidebar-name")
                .and_then(|key| Text::of(names.own(&key), names.english(&key))),
            icon: text(face, "sidebar-iconUTTypeIdentifier"),
        }
    });
    Ok(faces.collect())
}

/// The settings in the file that names them for the search of System Settings: by
/// the part of the pane they are in, each with a title and other words. The file is
/// there once for each language, with the same settings in the same order.
fn inside(resources: &Path, file: &str, prefer: &Prefer) -> Result<Vec<Inside>, String> {
    let file = format!("{file}.searchTerms");
    let languages: Vec<String> = match fs::read_dir(resources) {
        Ok(entries) => entries
            .flatten()
            .filter(|entry| entry.path().join(&file).is_file())
            .filter_map(|entry| {
                Some(
                    entry
                        .file_name()
                        .to_str()?
                        .strip_suffix(".lproj")?
                        .to_owned(),
                )
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    let read = |language| match prefer(&languages, language) {
        Some(language) => dictionary(&resources.join(format!("{language}.lproj/{file}"))),
        None => Ok(Dictionary::new()),
    };
    let (own, english) = (read(Language::Own)?, read(Language::English)?);
    let from = if own.is_empty() { &english } else { &own };

    let mut inside = Vec::new();
    for (anchor, group) in from {
        let Some(group) = group.as_dictionary() else {
            continue;
        };
        let in_english: Vec<&Dictionary> = child(&english, anchor)
            .into_iter()
            .flat_map(|group| dictionaries(group, "localizableStrings"))
            .collect();
        for (index, setting) in dictionaries(group, "localizableStrings").enumerate() {
            let english = in_english
                .get(index)
                .and_then(|setting| text(setting, "title"));
            let Some(title) = Text::of(text(setting, "title"), english) else {
                continue;
            };
            inside.push(Inside {
                anchor: anchor.clone(),
                title,
                words: words(&text(setting, "index").unwrap_or_default()),
                only: if is_true(setting, "portableOnly") {
                    Some(Only::Portable)
                } else if is_true(setting, "desktopOnly") {
                    Some(Only::Desktop)
                } else {
                    None
                },
            });
        }
    }
    Ok(inside)
}

/// The words in a list of them, which has a comma or a space between two.
fn words(list: &str) -> Vec<String> {
    list.split(|c: char| c.is_whitespace() || matches!(c, ',' | '、' | '。'))
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Texts by their names, in the language of Hako and in English.
#[derive(Default)]
struct Table {
    own: Dictionary,
    english: Dictionary,
}

impl Table {
    fn own(&self, name: &str) -> Option<String> {
        text(&self.own, name)
    }

    fn english(&self, name: &str) -> Option<String> {
        text(&self.english, name)
    }
}

/// The table `name`, which has every language in one file. One that is not there is
/// empty.
fn table(resources: &Path, name: &str, prefer: &Prefer) -> Result<Table, String> {
    let path = resources.join(format!("{name}.loctable"));
    if !path.is_file() {
        return Ok(Table::default());
    }
    let mut all = dictionary(&path)?;
    // Where the texts came from, which is no language.
    all.remove("LocProvenance");
    let languages: Vec<String> = all.keys().cloned().collect();
    let take = |language| {
        prefer(&languages, language)
            .and_then(|language| child(&all, &language).cloned())
            .unwrap_or_default()
    };
    Ok(Table {
        own: take(Language::Own),
        english: take(Language::English),
    })
}

fn dictionary(path: &Path) -> Result<Dictionary, String> {
    match Value::from_file(path) {
        Ok(Value::Dictionary(dictionary)) => Ok(dictionary),
        Ok(_) => Err(format!("{} holds no dictionary", path.display())),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

fn child<'a>(dictionary: &'a Dictionary, key: &str) -> Option<&'a Dictionary> {
    dictionary.get(key)?.as_dictionary()
}

/// The dictionaries in the list at `key`.
fn dictionaries<'a>(dictionary: &'a Dictionary, key: &str) -> impl Iterator<Item = &'a Dictionary> {
    dictionary
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_dictionary)
}

/// The text at `key`, unless it is blank.
fn text(dictionary: &Dictionary, key: &str) -> Option<String> {
    let text = dictionary.get(key)?.as_string()?.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn is_true(dictionary: &Dictionary, key: &str) -> bool {
    dictionary.get(key).and_then(Value::as_boolean) == Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::system_settings::platform::preferred_in_japanese;
    use crate::testing::Folder;

    /// Writes a plist whose body is `body`.
    fn write(path: PathBuf, body: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            path,
            format!(r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>{body}</dict></plist>"#),
        )
        .unwrap();
    }

    fn string(key: &str, value: &str) -> String {
        format!("<key>{key}</key><string>{value}</string>")
    }

    /// The body of a table: for each language, texts by their names.
    fn languages(languages: &[(&str, &[(&str, &str)])]) -> String {
        languages
            .iter()
            .map(|(language, texts)| {
                let texts: String = texts.iter().map(|(key, text)| string(key, text)).collect();
                format!("<key>{language}</key><dict>{texts}</dict>")
            })
            .collect()
    }

    /// A pane as macOS has one, whose identifier is its name and which says `about`
    /// itself, called `name` in some languages.
    fn make(folder: &Folder, id: &str, about: &str, names: &[(&str, &str)]) {
        let path = folder.join(format!("{id}.appex/Contents"));
        write(
            path.join("Info.plist"),
            &format!(
                "{}{}<key>EXAppExtensionAttributes</key><dict>{}\
                 <key>SettingsExtensionAttributes</key><dict>\
                 <key>allowsXAppleSystemPreferencesURLScheme</key><true/>{about}</dict></dict>",
                string("CFBundleIdentifier", id),
                string("CFBundleDisplayName", "InternalName"),
                string("EXExtensionPointIdentifier", PANE),
            ),
        );
        let names: Vec<(&str, [(&str, &str); 1])> = names
            .iter()
            .map(|(language, name)| (*language, [("CFBundleDisplayName", *name)]))
            .collect();
        let names: Vec<(&str, &[(&str, &str)])> = names
            .iter()
            .map(|(language, texts)| (*language, texts.as_slice()))
            .collect();
        if !names.is_empty() {
            write(
                path.join("Resources/InfoPlist.loctable"),
                &format!("<key>LocProvenance</key><dict/>{}", languages(&names)),
            );
        }
    }

    /// Puts settings in a pane, in a language: by the part of the pane they are
    /// in, each as what the file says of it.
    fn put_inside(folder: &Folder, id: &str, language: &str, settings: &[(&str, &[String])]) {
        let groups: String = settings
            .iter()
            .map(|(anchor, settings)| {
                let settings: String = settings
                    .iter()
                    .map(|setting| format!("<dict>{setting}</dict>"))
                    .collect();
                format!(
                    "<key>{anchor}</key><dict><key>localizableStrings</key><array>{settings}</array></dict>"
                )
            })
            .collect();
        write(
            folder.join(format!(
                "{id}.appex/Contents/Resources/{language}.lproj/Terms.searchTerms"
            )),
            &groups,
        );
    }

    fn read(folder: &Folder) -> Vec<Pane> {
        panes(folder.path(), &preferred_in_japanese)
    }

    #[test]
    fn reads_the_panes_an_address_opens_with_their_names() {
        let folder = Folder::new();
        make(
            &folder,
            "b.sound",
            "",
            &[("ja", "サウンド"), ("en", "Sound"), ("de", "Ton")],
        );
        // Some panes are in the English of a region alone.
        make(
            &folder,
            "c.storage",
            "",
            &[("ja", "ストレージ"), ("en_GB", "Storage")],
        );
        make(
            &folder,
            "d.wallet",
            "",
            &[("en", "Wallet"), ("de", "Wallet DE")],
        );
        make(&folder, "e.nameless", "", &[]);
        // Other extensions, a pane no address opens, and what is no extension.
        write(
            folder.join("widget.appex/Contents/Info.plist"),
            &string("CFBundleIdentifier", "widget"),
        );
        make(&folder, "home", "", &[("en", "Home")]);
        let info = folder.join("home.appex/Contents/Info.plist");
        let closed = fs::read_to_string(&info)
            .unwrap()
            .replace("<true/>", "<false/>");
        fs::write(&info, closed).unwrap();
        fs::write(folder.join("Notes.txt"), "").unwrap();

        let found: Vec<(String, Text)> = read(&folder)
            .into_iter()
            .map(|pane| (pane.id, pane.name))
            .collect();
        let alone = |name: &str| Text {
            own: name.to_owned(),
            english: None,
        };
        assert_eq!(
            found,
            [
                ("b.sound".to_owned(), Text::new("サウンド", "Sound")),
                ("c.storage".to_owned(), Text::new("ストレージ", "Storage")),
                ("d.wallet".to_owned(), alone("Wallet")),
                ("e.nameless".to_owned(), alone("InternalName")),
            ]
        );
    }

    #[test]
    fn reads_what_a_pane_is_like_under_a_condition() {
        let folder = Folder::new();
        make(
            &folder,
            "battery",
            "<key>representations</key><array>\
             <dict><key>predicate</key><string>powersource.battery == YES</string>\
             <key>sidebar-name</key><string>BATTERY</string>\
             <key>sidebar-iconUTTypeIdentifier</key><string>icon.battery</string></dict>\
             <dict><key>predicate</key><string>showPane != YES</string><key>hidden</key><true/>\
             <key>values_from_preferences</key><array><dict>\
             <key>domain</key><string>com.apple.Pane</string>\
             <key>key</key><string>showPane</string></dict></array></dict></array>",
            &[("en_GB", "")],
        );
        write(
            folder.join("battery.appex/Contents/Resources/Localizable.loctable"),
            &languages(&[
                ("en_GB", &[("BATTERY", "Battery")]),
                ("ja", &[("BATTERY", "バッテリー")]),
            ]),
        );

        assert_eq!(
            read(&folder)[0].faces,
            [
                Face {
                    when: Condition::Battery(true),
                    hidden: false,
                    name: Some(Text::new("バッテリー", "Battery")),
                    icon: Some("icon.battery".to_owned()),
                },
                Face {
                    when: Condition::Preference(
                        ("com.apple.Pane".to_owned(), "showPane".to_owned()),
                        false
                    ),
                    hidden: true,
                    name: None,
                    icon: None,
                },
            ]
        );
    }

    #[test]
    fn reads_the_settings_inside_a_pane() {
        let folder = Folder::new();
        let names = [("ja", "サウンド"), ("en", "Sound")];
        make(
            &folder,
            "sound",
            &string("searchTermsFileName", "Terms"),
            &names,
        );
        let title = |title| string("title", title);
        let none = String::new();
        put_inside(
            &folder,
            "sound",
            "ja",
            &[
                (
                    "output",
                    &[
                        title("音量")
                            + &string("index", "ボリューム,大きい 音、小さい音。\nスピーカー"),
                        title("消音"),
                    ],
                ),
                (
                    "lid",
                    &[
                        title("ふた") + "<key>portableOnly</key><true/>",
                        title("外付け") + "<key>desktopOnly</key><true/>",
                    ],
                ),
                // What has no title is no setting.
                ("empty", &[none.clone(), title(" ")]),
                ("nothing", &[]),
            ],
        );
        put_inside(
            &folder,
            "sound",
            "en",
            &[("output", &[title("Volume"), title("Mute")])],
        );

        let setting = |anchor: &str, title, words: &[&str], only| Inside {
            anchor: anchor.to_owned(),
            title,
            words: words.iter().map(ToString::to_string).collect(),
            only,
        };
        let alone = |title: &str| Text {
            own: title.to_owned(),
            english: None,
        };
        let mut inside = read(&folder).remove(0).inside;
        inside.sort_by(|one, other| one.title.own.cmp(&other.title.own));
        assert_eq!(
            inside,
            [
                setting("lid", alone("ふた"), &[], Some(Only::Portable)),
                setting("lid", alone("外付け"), &[], Some(Only::Desktop)),
                setting("output", Text::new("消音", "Mute"), &[], None),
                setting(
                    "output",
                    Text::new("音量", "Volume"),
                    &["ボリューム", "大きい", "音", "小さい音", "スピーカー"],
                    None
                ),
            ]
        );
    }

    #[test]
    fn has_nothing_inside_a_pane_whose_file_of_settings_is_not_there() {
        // As the panes of the family and of the language are on macOS 27.
        let folder = Folder::new();
        make(
            &folder,
            "family",
            &string("searchTermsFileName", "family"),
            &[("en", "Family")],
        );
        let panes = read(&folder);
        assert_eq!(panes.len(), 1);
        assert!(panes[0].inside.is_empty());
    }

    #[test]
    fn leaves_out_only_what_cannot_be_read() {
        let folder = Folder::new();
        let terms = string("searchTermsFileName", "Terms");
        make(&folder, "a.sound", &terms, &[("en", "Sound")]);
        fs::create_dir_all(folder.join("a.sound.appex/Contents/Resources/en.lproj")).unwrap();
        fs::write(
            folder.join("a.sound.appex/Contents/Resources/en.lproj/Terms.searchTerms"),
            "no plist",
        )
        .unwrap();
        make(&folder, "b.broken", "", &[("en", "Broken")]);
        fs::write(
            folder.join("b.broken.appex/Contents/Info.plist"),
            "no plist",
        )
        .unwrap();
        make(&folder, "c.mouse", "", &[("en", "Mouse")]);

        let found: Vec<(String, usize)> = read(&folder)
            .into_iter()
            .map(|pane| (pane.id, pane.inside.len()))
            .collect();
        assert_eq!(
            found,
            [("a.sound".to_owned(), 0), ("c.mouse".to_owned(), 0)]
        );
    }

    #[test]
    fn finds_no_pane_in_a_folder_that_is_not_there() {
        assert!(panes(Path::new("/no/such/folder"), &preferred_in_japanese).is_empty());
    }
}
