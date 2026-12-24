//! What an extension comes in: a zip with its folder, made by the Finder or by `zip`. It is
//! unpacked here and not by macOS, whose tools hand on the mark of a download, with which
//! macOS can keep a script from running. Nothing in it is run. Pure, no Tauri types.

use std::ffi::OsStr;
use std::fs::{self, File, Permissions};
use std::io::{self, BufReader, Read, Seek, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

use zip::ZipArchive;

use super::manifest::{self, Extension};

/// What an extension can take on the disk. A small zip can hold far more than there is room
/// for, and it is unpacked before the user is asked.
const LIMIT: u64 = 100 * 1024 * 1024;

/// What a file or a folder takes besides what is in it, so that there cannot be any number of
/// empty ones.
const EACH: u64 = 4096;

/// What the Finder puts in a zip besides what the user chose.
const OF_THE_FINDER: [&str; 2] = ["__MACOSX", ".DS_Store"];

/// Unpacks the extension in the file at `package` into the folder `into`, which is empty. What
/// is wrong with it is said in words that go in the record.
pub fn unpack(package: &Path, into: &Path) -> Result<Extension, String> {
    let file = File::open(package).map_err(|error| format!("it cannot be read: {error}"))?;
    let folder = unpack_from(BufReader::new(file), into, LIMIT)?;
    let extension = manifest::read_as_it_is(&into.join(folder))?;
    fs::set_permissions(&extension.script, Permissions::from_mode(0o755))
        .map_err(|error| format!("its script cannot be made one: {error}"))?;
    Ok(extension)
}

/// Writes what is in the zip, and gives the name of the one folder it is all in.
fn unpack_from(zip: impl Read + Seek, into: &Path, limit: u64) -> Result<PathBuf, String> {
    let mut archive = ZipArchive::new(zip).map_err(|error| format!("it is no zip: {error}"))?;
    let mut folder: Option<PathBuf> = None;
    let mut left = limit;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("something in it cannot be read: {error}"))?;
        let path = entry.enclosed_name().ok_or("a path in it leads outside")?;
        if is_of_the_finder(&path) {
            continue;
        }
        if entry.is_symlink() {
            return Err("it has a link in it".to_owned());
        }
        let top = path.components().next().ok_or("a path in it is empty")?;
        let is_beside = path.components().nth(1).is_none() && !entry.is_dir();
        if is_beside
            || folder
                .as_deref()
                .is_some_and(|folder| folder != top.as_os_str())
        {
            return Err("it has more than one folder in it".to_owned());
        }
        folder = Some(PathBuf::from(top.as_os_str()));
        left = left.checked_sub(EACH).ok_or("there is too much in it")?;

        let place = into.join(&path);
        let written = if entry.is_dir() {
            fs::create_dir_all(&place)
        } else {
            let is_program = entry.unix_mode().is_some_and(|mode| mode & 0o111 != 0);
            write(&mut entry, &place, is_program, &mut left)
        };
        written.map_err(|error| format!("it cannot be unpacked: {error}"))?;
    }
    folder.ok_or_else(|| "there is nothing in it".to_owned())
}

fn is_of_the_finder(path: &Path) -> bool {
    let names = [path.components().next(), path.components().next_back()];
    names.into_iter().flatten().any(|name| {
        matches!(name, Component::Normal(name) if OF_THE_FINDER.iter().any(|of| name == OsStr::new(of)))
    })
}

/// Writes one file, which there cannot be twice, and takes what it is long from what is
/// `left`.
fn write(file: &mut impl Read, place: &Path, is_program: bool, left: &mut u64) -> io::Result<()> {
    if let Some(folder) = place.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut start = [0; 2];
    let read = read_start(file, &mut start)?;
    let mut to = File::create_new(place)?;
    let mut rest = start[..read].chain(file).take(*left + 1);
    let long = io::copy(&mut rest, &mut to)?;
    *left = left
        .checked_sub(long)
        .ok_or_else(|| io::Error::other("it is too large"))?;
    to.flush()?;
    // A zip made elsewhere does not say what can be run.
    let is_script = &start[..read] == b"#!";
    let mode = if is_program || is_script {
        0o755
    } else {
        0o644
    };
    fs::set_permissions(place, Permissions::from_mode(mode))
}

fn read_start(file: &mut impl Read, start: &mut [u8]) -> io::Result<usize> {
    let mut read = 0;
    while read < start.len() {
        match file.read(&mut start[read..])? {
            0 => break,
            more => read += more,
        }
    }
    Ok(read)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::process::Command;

    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    use super::*;
    use crate::testing::Folder;

    const SAYS: &str =
        r#"{ "name": "npm", "title": "npm", "icon": "icon.svg", "run": "search.sh" }"#;

    enum Entry<'a> {
        Folder(&'a str),
        File(&'a str, &'a str, u32),
        Link(&'a str, &'a str),
    }
    use Entry::{File as Written, Folder as Within, Link};

    fn whole() -> Vec<Entry<'static>> {
        vec![
            Within("npm/"),
            Written("npm/extension.json", SAYS, 0o644),
            Written("npm/icon.svg", "<svg/>", 0o644),
            Written("npm/search.sh", "#!/bin/sh\n", 0o755),
            Written("npm/bin/other", "\0", 0o755),
        ]
    }

    fn zip(entries: &[Entry]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default();
        for entry in entries {
            match entry {
                Within(path) => writer.add_directory(*path, options).unwrap(),
                Written(path, text, mode) => {
                    let options = options.unix_permissions(*mode);
                    writer.start_file(*path, options).unwrap();
                    writer.write_all(text.as_bytes()).unwrap();
                }
                Link(path, to) => writer.add_symlink(*path, *to, options).unwrap(),
            }
        }
        writer.finish().unwrap().into_inner()
    }

    /// Unpacks a zip with these in it.
    fn unpacked(folder: &Folder, entries: &[Entry]) -> Result<Extension, String> {
        let package = folder.join("some.hakoext");
        fs::write(&package, zip(entries)).unwrap();
        let into = folder.join("into");
        fs::create_dir(&into).unwrap();
        unpack(&package, &into)
    }

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn unpacks_an_extension_with_what_can_be_run() {
        let folder = Folder::new();
        let extension = unpacked(&folder, &whole()).unwrap();
        assert_eq!(extension.name, "npm");
        assert_eq!(mode(&extension.script), 0o755);
        assert_eq!(mode(&extension.icon), 0o644);
        assert_eq!(mode(&extension.folder.join("bin/other")), 0o755);
        let text = fs::read_to_string(&extension.script).unwrap();
        assert_eq!(text, "#!/bin/sh\n");
    }

    #[test]
    fn unpacks_one_whose_folder_is_called_otherwise() {
        let folder = Folder::new();
        let entries = [
            Written("npm-main/extension.json", SAYS, 0o644),
            Written("npm-main/icon.svg", "<svg/>", 0o644),
            Written("npm-main/search.sh", "#!/bin/sh\n", 0o644),
            Written("npm-main/next.sh", "#!/bin/sh\n", 0o644),
        ];
        let extension = unpacked(&folder, &entries).unwrap();
        assert_eq!(extension.name, "npm");
        assert!(extension.folder.ends_with("into/npm-main"));
        // Though the zip does not say that they are scripts.
        assert_eq!(mode(&extension.script), 0o755);
        assert_eq!(mode(&extension.folder.join("next.sh")), 0o755);
    }

    #[test]
    fn leaves_out_what_the_finder_adds() {
        let folder = Folder::new();
        let mut entries = whole();
        entries.push(Written("npm/.DS_Store", "", 0o644));
        entries.push(Within("__MACOSX/npm/"));
        entries.push(Written("__MACOSX/npm/._search.sh", "", 0o644));
        let extension = unpacked(&folder, &entries).unwrap();
        assert!(!extension.folder.join(".DS_Store").exists());
        assert!(!folder.join("into/__MACOSX").exists());
    }

    #[test]
    fn refuses_what_is_no_extension() {
        let without = |path: &str| {
            let is_other = |entry: &Entry| !matches!(entry, Written(other, ..) if *other == path);
            whole().into_iter().filter(is_other).collect::<Vec<_>>()
        };
        let with = |entry: Entry<'static>| {
            let mut entries = whole();
            entries.push(entry);
            entries
        };
        for (entries, why) in [
            (vec![], "nothing in it"),
            (
                without("npm/extension.json"),
                "extension.json cannot be read",
            ),
            (without("npm/icon.svg"), "its icon is not in its folder"),
            (without("npm/search.sh"), "its script is not in its folder"),
            (
                with(Written("read-me.txt", "", 0o644)),
                "more than one folder",
            ),
            (with(Written("other/a", "", 0o644)), "more than one folder"),
            (with(Written("npm/../../a", "", 0o644)), "leads outside"),
            (with(Written("/tmp/a", "", 0o644)), "more than one folder"),
            (with(Link("npm/link", "/etc/passwd")), "a link in it"),
            (with(Link("npm/link", "search.sh")), "a link in it"),
        ] {
            let folder = Folder::new();
            let error = unpacked(&folder, &entries).unwrap_err();
            assert!(error.contains(why), "{error}, and not: {why}");
            assert!(!folder.join("a").exists());
        }
    }

    #[test]
    fn refuses_a_file_that_is_no_zip_or_not_there() {
        let folder = Folder::new();
        let package = folder.join("npm.hakoext");
        let unpack = || unpack(&package, folder.path()).unwrap_err();
        assert!(unpack().contains("cannot be read"));
        fs::write(&package, "no zip").unwrap();
        assert!(unpack().contains("no zip"));
        let whole = zip(&whole());
        fs::write(&package, &whole[..whole.len() / 2]).unwrap();
        assert!(unpack().contains("no zip"));
    }

    #[test]
    fn stops_at_what_is_too_large() {
        let folder = Folder::new();
        let whole = zip(&[
            Written("npm/a", "12345", 0o644),
            Written("npm/b", "123", 0o644),
        ]);
        let unpack =
            |into: &str, limit| unpack_from(Cursor::new(&whole), &folder.join(into), limit);
        let files = 2 * EACH;
        assert_eq!(unpack("enough", files + 8), Ok(PathBuf::from("npm")));
        assert!(
            unpack("one-less", files + 7)
                .unwrap_err()
                .contains("too large")
        );
        assert!(
            unpack("much-less", EACH + 1)
                .unwrap_err()
                .contains("too large")
        );
        assert!(
            unpack("one-file", files - 1)
                .unwrap_err()
                .contains("too much")
        );
    }

    /// As people make them, with the tools of the Mac or of Linux.
    #[test]
    fn unpacks_what_zip_makes() {
        let folder = Folder::new();
        let made = unpacked(&folder, &whole()).unwrap();
        let npm = folder.join("made/npm");
        fs::create_dir(folder.join("made")).unwrap();
        fs::rename(&made.folder, &npm).unwrap();
        let package = folder.join("made/npm.hakoext");
        let zipped = Command::new("zip")
            .current_dir(folder.join("made"))
            .args(["-qr", "npm.hakoext", "npm"])
            .status()
            .unwrap();
        assert!(zipped.success());

        let into = folder.join("again");
        fs::create_dir(&into).unwrap();
        let extension = unpack(&package, &into).unwrap();
        assert_eq!(mode(&extension.script), 0o755);
        assert_eq!(mode(&extension.icon), 0o644);
    }

    /// What 「圧縮」 in the Finder makes.
    #[cfg(target_os = "macos")]
    #[test]
    fn unpacks_what_the_finder_makes() {
        let folder = Folder::new();
        let made = unpacked(&folder, &whole()).unwrap();
        // It is kept beside the file, in __MACOSX.
        let marked = Command::new("xattr")
            .args(["-w", "com.apple.metadata:hako", "1"])
            .arg(&made.script)
            .status()
            .unwrap();
        assert!(marked.success());
        let package = folder.join("npm.hakoext");
        let zipped = Command::new("ditto")
            .args(["-c", "-k", "--sequesterRsrc", "--keepParent"])
            .args([&made.folder, &package])
            .status()
            .unwrap();
        assert!(zipped.success());

        let into = folder.join("again");
        fs::create_dir(&into).unwrap();
        let extension = unpack(&package, &into).unwrap();
        assert_eq!(mode(&extension.script), 0o755);
        assert!(!into.join("__MACOSX").exists());
    }
}
