//! The Claude Code that Hako works with, which it gets from Anthropic and keeps for
//! itself. The one that someone installed on their Mac updates itself, and could
//! change what it says at any time. This one is always of the version that Hako
//! was made and checked with, and neither knows of the other. No Tauri types.
//!
//! Each version is in a folder of its own, in `claude-code` of Hako's data
//! folder:
//!
//! - `<version>/claude`: one that is checked. Nothing changes it, or its
//!   signature would no longer hold.
//! - `new/claude`: one that is on its way, or was when Hako quit.
//! - `lock`: whoever holds it changes the others.

mod platform;

use std::collections::HashMap;
use std::error::Error;
use std::fs::{self, File, Permissions};
use std::io::{self, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use reqwest::blocking::{Client, Response};
use ring::digest;
use serde::Deserialize;

use crate::support::backup;
use crate::support::lock::lock;

/// The version that is worked in. Renovate raises it to the newest one that has been
/// out for two days (`renovate.json`), and does not lower it: that is done here by
/// hand.
///
/// The Bots run it with `--print`, on the Claude plan of the user. Before a new one
/// is merged, read whether that still holds:
///
/// - its release notes, and those of the versions in between and after it, as a later
///   one may be out to mend it:
///   <https://github.com/anthropics/claude-code/blob/main/CHANGELOG.md>
/// - `--print` is not `--bare` unless asked, which signs in to no plan:
///   <https://code.claude.com/docs/en/headless>
/// - `claude -p` counts toward the limits of the plan, which no test can see:
///   <https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan>
///
/// When one of them has changed, do not merge it: the owner decides how the Bots go
/// on.
const VERSION: &str = "2.1.358";

const RELEASES: &str = "https://downloads.claude.ai/claude-code-releases";

/// Hako is for Macs with Apple silicon alone.
const PLATFORM: &str = "darwin-arm64";

/// Signed by Anthropic (Q6L2SF6YDW) with a Developer ID that Apple gave out, as
/// Claude Code. This is the form that Apple has for it (TN3127), and what the
/// signature of Claude Code asks of its own updates.
const REQUIREMENT: &str = r#"identifier "com.anthropic.claude-code" and anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = "Q6L2SF6YDW""#;

/// A connection that takes longer, or sends nothing for as long, has failed.
/// There is no limit on the whole download, which may be slow.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const READ_TIMEOUT: Duration = Duration::from_secs(30);

const EXECUTABLE: &str = "claude";

/// Why one is not there that was to go on no more.
const STOPPED: &str = "nobody wants it any more";

/// The path of the Claude Code to work in, which is there and checked. It takes
/// a moment once it is there, but the first time it is a download of 330 MB, so
/// it is not for the main thread, nor for a task that is not to block. Asked
/// from several threads at once, one gets it and the others wait.
///
/// `data` is Hako's data folder. `got` is told how much of a download is there, and how
/// much there will be, in bytes. It fails soon after `goes_on` says no. What it
/// starts itself, to ask for the version, is over in a moment.
pub fn executable(
    data: &Path,
    got: &dyn Fn(u64, u64),
    goes_on: &dyn Fn() -> bool,
) -> Result<PathBuf, String> {
    Copies {
        folder: data.join("claude-code"),
        releases: RELEASES,
        read_timeout: READ_TIMEOUT,
        goes_on,
        mac: ThisMac,
    }
    .executable(got)
}

/// What is asked of the Mac about a Claude Code.
trait Mac {
    fn check_signature(&self, file: &Path) -> Result<(), String>;
    /// What `file` says when it is asked for its version.
    fn version_of(&self, file: &Path) -> Result<String, String>;
    /// The executable of each process, without symbolic links in its path.
    fn running(&self) -> Result<Vec<PathBuf>, String>;
}

struct ThisMac;

impl Mac for ThisMac {
    fn check_signature(&self, file: &Path) -> Result<(), String> {
        platform::check_signature(file, REQUIREMENT)
    }

    fn version_of(&self, file: &Path) -> Result<String, String> {
        let output = Command::new(file)
            .arg("--version")
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("could not start it: {error}"))?;
        if !output.status.success() {
            return Err(format!("it ended with {}", output.status));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn running(&self) -> Result<Vec<PathBuf>, String> {
        platform::running()
    }
}

/// The copies of Claude Code in `folder`.
struct Copies<'a, M> {
    folder: PathBuf,
    /// Where Anthropic has a folder for each version.
    releases: &'a str,
    read_timeout: Duration,
    goes_on: &'a dyn Fn() -> bool,
    mac: M,
}

impl<M: Mac> Copies<'_, M> {
    fn executable(&self, got: &dyn Fn(u64, u64)) -> Result<PathBuf, String> {
        // It can be got again, and is large.
        backup::make_folder_left_out(&self.folder)?;
        let lock = lock(&self.folder)
            .map_err(|error| format!("could not lock the copies of Claude Code: {error}"))?;
        let path = self.folder.join(VERSION).join(EXECUTABLE);
        if !path.is_file() {
            self.get(got)
                .map_err(|error| format!("could not get Claude Code {VERSION}: {error}"))?;
        }
        if let Err(error) = self.remove_others() {
            log::error!("failed to remove the other versions of Claude Code: {error}");
        }
        drop(lock);
        Ok(path)
    }

    /// Gets the version into a folder that nothing uses, and gives that its name
    /// once all is checked.
    fn get(&self, got: &dyn Fn(u64, u64)) -> Result<(), String> {
        let start = Instant::now();
        let new = self.folder.join("new");
        let kept = self.folder.join(VERSION);
        // One from before is there when Hako quit during a download, and what is
        // left of a version when someone deleted the executable alone.
        remove(&new)?;
        remove(&kept)?;
        self.get_into(&new, got)
            .and_then(|()| {
                fs::rename(&new, &kept)
                    .map_err(|error| format!("could not put it in place: {error}"))
            })
            .inspect_err(|_| {
                // What cannot be removed now is in the way of the next one, which
                // says so.
                let _ = remove(&new);
            })?;
        log::info!(
            "got Claude Code {VERSION} in {:.1} s",
            start.elapsed().as_secs_f64()
        );
        Ok(())
    }

    fn get_into(&self, folder: &Path, got: &dyn Fn(u64, u64)) -> Result<(), String> {
        self.go_on()?;
        let client = client(self.read_timeout)?;
        let release = format!("{}/{VERSION}", self.releases);
        let manifest = ask(&client, &format!("{release}/manifest.json"))?;
        let manifest: Manifest = serde_json::from_reader(manifest)
            .map_err(|error| format!("could not read its manifest: {error}"))?;
        let expected = &manifest
            .platforms
            .get(PLATFORM)
            .ok_or_else(|| format!("its manifest has nothing for {PLATFORM}"))?
            .checksum;

        let file = folder.join(EXECUTABLE);
        let download = ask(&client, &format!("{release}/{PLATFORM}/{EXECUTABLE}"))?;
        let whole = download.content_length();
        let got = |so_far| {
            if let Some(whole) = whole {
                got(so_far, whole);
            }
        };
        let checksum = fs::create_dir(folder)
            .and_then(|()| write_executable(&file, download, got, self.goes_on))
            .map_err(|error| format!("the download failed: {error}"))?;
        if checksum != *expected {
            return Err(format!("its checksum is {checksum}, not {expected}"));
        }
        self.go_on()?;
        // Only what Anthropic signed is started, even to ask for its version.
        self.mac
            .check_signature(&file)
            .map_err(|error| format!("its signature is not the one of Anthropic: {error}"))?;
        self.go_on()?;
        let version = self
            .mac
            .version_of(&file)
            .map_err(|error| format!("could not ask for its version: {error}"))?;
        if version.split_whitespace().next() != Some(VERSION) {
            return Err(format!("it says that it is {:?}", version.trim()));
        }
        Ok(())
    }

    fn go_on(&self) -> Result<(), String> {
        let goes_on = (self.goes_on)();
        goes_on.then_some(()).ok_or_else(|| STOPPED.to_owned())
    }

    /// Removes every version but [`VERSION`] that no process runs: Claude Code
    /// reads its own file for as long as it runs.
    fn remove_others(&self) -> Result<(), String> {
        // As the list of what runs has it.
        let folder = self.folder.canonicalize().map_err(|e| e.to_string())?;
        let mut others = Vec::new();
        for entry in fs::read_dir(&folder).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_dir() && !path.ends_with(VERSION) {
                others.push(path);
            }
        }
        if others.is_empty() {
            return Ok(());
        }
        let running = self.mac.running()?;
        for other in others {
            if running.iter().any(|path| path.starts_with(&other)) {
                continue;
            }
            remove(&other)?;
            log::info!("removed {}", other.display());
        }
        Ok(())
    }
}

/// What Anthropic says of a release.
#[derive(Deserialize)]
struct Manifest {
    platforms: HashMap<String, Build>,
}

#[derive(Deserialize)]
struct Build {
    /// The SHA-256 of the executable, in hexadecimal.
    checksum: String,
}

fn client(read_timeout: Duration) -> Result<Client, String> {
    // The library that encrypts has to be told which ciphers to use, once for the
    // whole process. The updater may have told it already: the same ones.
    #[expect(
        deprecated,
        reason = "they do not hide a download from the computers of the future, and it is public"
    )]
    let _ = rustls::crypto::ring::default_provider().install_default();
    Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        // For the start of an answer and then for each read, not for all of it.
        .timeout(read_timeout)
        .build()
        .map_err(|error| format!("could not prepare to download: {}", whole(&error)))
}

fn ask(client: &Client, url: &str) -> Result<Response, String> {
    client
        .get(url)
        .send()
        .and_then(Response::error_for_status)
        .map_err(|error| whole(&error))
}

/// An error with what caused it, which `reqwest` leaves out of its text.
fn whole(error: &reqwest::Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        text = format!("{text}: {error}");
        cause = error.source();
    }
    text
}

/// Writes `content` to a new `file` that can be run, and gives its SHA-256 in
/// hexadecimal. `got` is told how many bytes are there, and `goes_on` says whether it is to
/// write more.
fn write_executable(
    file: &Path,
    mut content: impl Read,
    got: impl Fn(u64),
    goes_on: impl Fn() -> bool,
) -> io::Result<String> {
    let mut file = File::create_new(file)?;
    let mut digest = digest::Context::new(&digest::SHA256);
    let mut buffer = vec![0; 64 * 1024];
    let mut so_far = 0;
    loop {
        if !goes_on() {
            return Err(io::Error::other(STOPPED));
        }
        got(so_far);
        let length = content.read(&mut buffer)?;
        if length == 0 {
            break;
        }
        digest.update(&buffer[..length]);
        file.write_all(&buffer[..length])?;
        so_far += length as u64;
    }
    file.set_permissions(Permissions::from_mode(0o755))?;
    // On the disk before it gets its name, or a power cut could leave a broken
    // one that looks checked.
    file.sync_all()?;
    Ok(hex(digest.finish().as_ref()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Removes `folder` with all that is in it, when it is there.
fn remove(folder: &Path) -> Result<(), String> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(format!("could not remove {}: {error}", folder.display()))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::io::{BufRead, BufReader};
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};
    use std::thread;

    use super::*;
    use crate::testing::Folder;

    const CONTENT: &[u8] = b"a Claude Code of its own";

    const OLDER: &str = "0.0.1";

    /// How the server answers when it is asked for Claude Code.
    #[derive(Clone, Copy, PartialEq)]
    enum Sends {
        All,
        /// A byte at a time, for longer than the server may be silent
        /// ([`SILENCE`]).
        Slowly,
        /// Half of it, and then ends the connection.
        Half,
        /// Half of it, and then nothing more.
        HalfAndWaits,
        Nothing,
    }

    /// Where the releases are, for a test. It ends with the process.
    struct Server {
        releases: String,
        asked: Arc<Mutex<Vec<String>>>,
        sends: Arc<Mutex<Sends>>,
        manifest: Arc<Mutex<String>>,
    }

    impl Server {
        fn new() -> Server {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let server = Server {
                releases: format!("http://{}/releases", listener.local_addr().unwrap()),
                asked: Arc::default(),
                sends: Arc::new(Mutex::new(Sends::All)),
                manifest: Arc::new(Mutex::new(manifest_of(CONTENT))),
            };
            let (asked, sends, manifest) = (
                Arc::clone(&server.asked),
                Arc::clone(&server.sends),
                Arc::clone(&server.manifest),
            );
            thread::spawn(move || {
                for stream in listener.incoming() {
                    let mut stream = stream.unwrap();
                    let path = path_asked(&stream);
                    asked.lock().unwrap().push(path.clone());
                    let manifest = manifest.lock().unwrap().clone();
                    let sends = *sends.lock().unwrap();
                    thread::spawn(move || {
                        // Whoever asked may be gone.
                        let release = format!("/releases/{VERSION}");
                        let _ = if path == format!("{release}/manifest.json") {
                            answer(&mut stream, manifest.as_bytes(), Sends::All)
                        } else if path == format!("{release}/darwin-arm64/claude") {
                            answer(&mut stream, CONTENT, sends)
                        } else {
                            answer(&mut stream, b"", Sends::Nothing)
                        };
                    });
                }
            });
            server
        }

        fn sending(sends: Sends) -> Server {
            let server = Server::new();
            server.send(sends);
            server
        }

        fn with_manifest(manifest: &str) -> Server {
            let server = Server::new();
            manifest.clone_into(&mut server.manifest.lock().unwrap());
            server
        }

        fn send(&self, sends: Sends) {
            *self.sends.lock().unwrap() = sends;
        }

        fn asked(&self) -> Vec<String> {
            self.asked.lock().unwrap().clone()
        }
    }

    fn path_asked(stream: &TcpStream) -> String {
        let mut lines = BufReader::new(stream).lines().map(Result::unwrap);
        let first = lines.next().unwrap();
        for line in lines {
            if line.is_empty() {
                break;
            }
        }
        first.split(' ').nth(1).unwrap().to_owned()
    }

    fn answer(stream: &mut TcpStream, body: &[u8], sends: Sends) -> std::io::Result<()> {
        if sends == Sends::Nothing {
            return write!(
                stream,
                "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
        }
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )?;
        match sends {
            Sends::Slowly => {
                for byte in body {
                    thread::sleep(SILENCE / 20);
                    stream.write_all(&[*byte])?;
                }
                Ok(())
            }
            Sends::Half | Sends::HalfAndWaits => {
                stream.write_all(&body[..body.len() / 2])?;
                if sends == Sends::HalfAndWaits {
                    thread::sleep(SILENCE * 10);
                }
                Ok(())
            }
            _ => stream.write_all(body),
        }
    }

    fn manifest_of(content: &[u8]) -> String {
        let sum = digest::digest(&digest::SHA256, content);
        format!(
            r#"{{"version": "{VERSION}", "platforms": {{
                "darwin-arm64": {{"binary": "claude", "checksum": "{}", "size": {}}},
                "linux-x64": {{"binary": "claude", "checksum": "0", "size": 1}}
            }}}}"#,
            hex(sum.as_ref()),
            content.len()
        )
    }

    /// How long the server may be silent in most tests.
    const SILENCE: Duration = Duration::from_secs(2);

    /// A Mac on which everything is as it should be, but for what a test says.
    #[derive(Clone)]
    struct FakeMac {
        signature: Result<(), String>,
        version: Result<String, String>,
        running: Result<Vec<PathBuf>, String>,
    }

    impl Default for FakeMac {
        fn default() -> FakeMac {
            FakeMac {
                signature: Ok(()),
                version: Ok(format!("{VERSION} (Claude Code)\n")),
                running: Ok(Vec::new()),
            }
        }
    }

    impl Mac for FakeMac {
        fn check_signature(&self, _file: &Path) -> Result<(), String> {
            self.signature.clone()
        }

        fn version_of(&self, file: &Path) -> Result<String, String> {
            let mode = fs::metadata(file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o755, "it is not one to run");
            self.version.clone()
        }

        fn running(&self) -> Result<Vec<PathBuf>, String> {
            self.running.clone()
        }
    }

    fn copies<'a>(folder: &Folder, server: &'a Server, mac: FakeMac) -> Copies<'a, FakeMac> {
        Copies {
            folder: folder.join("claude-code"),
            releases: &server.releases,
            read_timeout: SILENCE,
            goes_on: &|| true,
            mac,
        }
    }

    /// The names in the folder of the copies, but for the lock.
    fn names(folder: &Folder) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder.join("claude-code"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name != "lock")
            .collect();
        names.sort();
        names
    }

    fn path_of(folder: &Folder, version: &str) -> PathBuf {
        folder.join("claude-code").join(version).join("claude")
    }

    /// Puts an executable there as if Hako had got it.
    fn put(folder: &Folder, version: &str) -> PathBuf {
        let path = path_of(folder, version);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, version).unwrap();
        path.canonicalize().unwrap()
    }

    #[test]
    fn gets_the_version_that_is_not_there() {
        let (folder, server) = (Folder::new(), Server::new());

        let told = RefCell::new(Vec::new());

        let path = copies(&folder, &server, FakeMac::default())
            .executable(&|got, whole| told.borrow_mut().push((got, whole)))
            .unwrap();

        let whole = CONTENT.len() as u64;
        assert_eq!(told.borrow().first(), Some(&(0, whole)));
        assert_eq!(told.borrow().last(), Some(&(whole, whole)));
        assert_eq!(path, path_of(&folder, VERSION));
        assert_eq!(fs::read(path).unwrap(), CONTENT);
        assert_eq!(names(&folder), [VERSION]);
    }

    #[test]
    fn asks_nobody_for_the_version_that_is_there() {
        let (folder, server) = (Folder::new(), Server::new());
        let copies = copies(&folder, &server, FakeMac::default());
        let first = copies.executable(&|_, _| {}).unwrap();
        let asked = server.asked();

        assert_eq!(copies.executable(&|_, _| {}).unwrap(), first);

        assert_eq!(asked.len(), 2, "{asked:?}");
        assert_eq!(server.asked(), asked);
    }

    #[test]
    fn gets_it_once_for_all_who_ask_at_the_same_time() {
        let (folder, server) = (Folder::new(), Server::sending(Sends::Slowly));

        thread::scope(|scope| {
            for _ in 0..3 {
                scope.spawn(|| {
                    copies(&folder, &server, FakeMac::default())
                        .executable(&|_, _| {})
                        .unwrap()
                });
            }
        });

        assert_eq!(server.asked().len(), 2, "{:?}", server.asked());
    }

    #[test]
    fn a_download_that_goes_on_may_take_its_time() {
        let (folder, server) = (Folder::new(), Server::sending(Sends::Slowly));
        let start = Instant::now();

        copies(&folder, &server, FakeMac::default())
            .executable(&|_, _| {})
            .unwrap();

        assert!(start.elapsed() > SILENCE, "it was no slow one");
    }

    #[test]
    fn a_download_that_fails_leaves_nothing_and_the_next_one_works() {
        for sends in [Sends::Half, Sends::HalfAndWaits, Sends::Nothing] {
            let (folder, server) = (Folder::new(), Server::sending(sends));
            let mut copies = copies(&folder, &server, FakeMac::default());
            copies.read_timeout = Duration::from_millis(300);

            copies.executable(&|_, _| {}).unwrap_err();
            assert_eq!(names(&folder), [""; 0]);

            server.send(Sends::All);
            copies.read_timeout = SILENCE;
            copies.executable(&|_, _| {}).unwrap();
        }
    }

    #[test]
    fn nobody_who_answers_is_an_error() {
        let (folder, mut server) = (Folder::new(), Server::new());
        server.releases = "http://127.0.0.1:1/releases".to_owned();

        copies(&folder, &server, FakeMac::default())
            .executable(&|_, _| {})
            .unwrap_err();

        assert_eq!(names(&folder), [""; 0]);
    }

    #[test]
    fn a_manifest_that_says_nothing_of_this_mac_is_an_error() {
        for manifest in [
            "",
            "<html>",
            r#"{"platforms": {}}"#,
            r#"{"platforms": {"linux-x64": {"checksum": "0"}}}"#,
        ] {
            let (folder, server) = (Folder::new(), Server::with_manifest(manifest));

            let error = copies(&folder, &server, FakeMac::default())
                .executable(&|_, _| {})
                .unwrap_err();

            assert!(error.contains("manifest"), "{error}");
            assert_eq!(names(&folder), [""; 0]);
        }
    }

    #[test]
    fn one_with_another_checksum_is_not_kept() {
        let (folder, server) = (
            Folder::new(),
            Server::with_manifest(&manifest_of(b"something else")),
        );

        let error = copies(&folder, &server, FakeMac::default())
            .executable(&|_, _| {})
            .unwrap_err();

        assert!(error.contains("checksum"), "{error}");
        assert_eq!(names(&folder), [""; 0]);
    }

    #[test]
    fn one_that_the_mac_does_not_accept_is_not_kept() {
        let version = |version: String| FakeMac {
            version: Ok(version),
            ..FakeMac::default()
        };
        let cases = [
            (
                FakeMac {
                    signature: Err("signed by someone else".to_owned()),
                    ..FakeMac::default()
                },
                "signed by someone else",
            ),
            (
                FakeMac {
                    version: Err("it does not run".to_owned()),
                    ..FakeMac::default()
                },
                "it does not run",
            ),
            (
                version(format!("{OLDER} (Claude Code)")),
                "it says that it is",
            ),
            (
                version(format!("{VERSION}0 (Claude Code)")),
                "it says that it is",
            ),
            (version(String::new()), "it says that it is"),
        ];
        for (mac, expected) in cases {
            let (folder, server) = (Folder::new(), Server::new());

            let error = copies(&folder, &server, mac)
                .executable(&|_, _| {})
                .unwrap_err();

            assert!(error.contains(expected), "{error}");
            assert_eq!(names(&folder), [""; 0]);
        }
    }

    #[test]
    fn one_that_nobody_wants_any_more_is_not_kept_at_any_point() {
        let server = Server::new();
        // Until all of it is there and checked.
        for asked in 0.. {
            let folder = Folder::new();
            let left = Cell::new(asked);
            let goes_on = || left.replace(left.get().max(1) - 1) > 0;
            let got = Copies {
                goes_on: &goes_on,
                ..copies(&folder, &server, FakeMac::default())
            }
            .executable(&|_, _| {});
            let Err(error) = got else {
                // Before it asks for it, between what comes of it, and before each check.
                assert!(asked >= 5, "{asked}");
                break;
            };
            assert!(error.contains(STOPPED), "{error}");
            assert_eq!(names(&folder), [""; 0]);
        }
    }

    #[test]
    fn starts_again_after_hako_quit_in_a_download() {
        let (folder, server) = (Folder::new(), Server::new());
        put(&folder, "new");
        fs::write(folder.join("claude-code/new/more"), "").unwrap();

        let path = copies(&folder, &server, FakeMac::default())
            .executable(&|_, _| {})
            .unwrap();

        assert_eq!(fs::read(path).unwrap(), CONTENT);
        assert_eq!(names(&folder), [VERSION]);
        assert!(!path_of(&folder, VERSION).with_file_name("more").exists());
    }

    #[test]
    fn gets_it_again_when_only_the_executable_was_deleted() {
        let (folder, server) = (Folder::new(), Server::new());
        let path = put(&folder, VERSION);
        fs::write(path.with_file_name(".DS_Store"), "").unwrap();
        fs::remove_file(&path).unwrap();

        let path = copies(&folder, &server, FakeMac::default())
            .executable(&|_, _| {})
            .unwrap();

        assert_eq!(fs::read(path).unwrap(), CONTENT);
    }

    #[test]
    fn removes_the_other_versions_once_nothing_runs_them() {
        let (folder, server) = (Folder::new(), Server::new());
        let used = put(&folder, OLDER);
        put(&folder, "0.0.0");
        let with = |running| FakeMac {
            running: Ok(running),
            ..FakeMac::default()
        };

        copies(&folder, &server, with(vec!["/bin/sh".into(), used]))
            .executable(&|_, _| {})
            .unwrap();
        assert_eq!(names(&folder), [OLDER, VERSION]);

        copies(&folder, &server, with(vec!["/bin/sh".into()]))
            .executable(&|_, _| {})
            .unwrap();
        assert_eq!(names(&folder), [VERSION]);
    }

    #[test]
    fn keeps_the_other_versions_while_it_is_not_known_what_runs() {
        let (folder, server) = (Folder::new(), Server::new());
        put(&folder, OLDER);
        let mac = FakeMac {
            running: Err("no list".to_owned()),
            ..FakeMac::default()
        };

        copies(&folder, &server, mac)
            .executable(&|_, _| {})
            .unwrap();

        assert_eq!(names(&folder), [OLDER, VERSION]);
    }

    /// With the versions that people have, a real Claude Code.
    #[cfg(target_os = "macos")]
    mod on_this_mac {
        use std::os::unix::fs::FileExt;

        use super::*;

        /// `errSecCSReqFailed` and `errSecCSSignatureFailed`, in an error.
        const REQUIREMENT_FAILED: &str = "(-67050)";
        const CHANGED: &str = "(-67061)";

        /// It gets 330 MB from Anthropic, so CI runs it only for a change to what
        /// gets it, and every morning (`_verify.yml`).
        #[test]
        #[ignore = "gets 330 MB from Anthropic"]
        fn gets_the_real_one_and_keeps_the_one_that_runs() {
            let folder = Folder::new();

            let path = executable(folder.path(), &|_, _| {}, &|| true).unwrap();
            let made = fs::metadata(&path).unwrap().modified().unwrap();
            assert_eq!(
                executable(folder.path(), &|_, _| {}, &|| true).unwrap(),
                path
            );
            assert_eq!(
                fs::metadata(&path).unwrap().modified().unwrap(),
                made,
                "it was got again"
            );

            // The requirement is one that can fail.
            let other_team = REQUIREMENT.replace("Q6L2SF6YDW", "39PPNBH292");
            let error = platform::check_signature(&path, &other_team).unwrap_err();
            assert!(error.contains(REQUIREMENT_FAILED), "{error}");

            // It waits for a client on its standard input.
            let other = put(&folder, OLDER);
            fs::copy(&path, &other).unwrap();
            let mut running = Command::new(&other)
                .args(["mcp", "serve"])
                .env("HOME", folder.path())
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            executable(folder.path(), &|_, _| {}, &|| true).unwrap();
            assert_eq!(names(&folder), [OLDER, VERSION]);
            running.kill().unwrap();
            running.wait().unwrap();
            executable(folder.path(), &|_, _| {}, &|| true).unwrap();
            assert_eq!(names(&folder), [VERSION]);

            // The last test, as it breaks the file.
            let file = File::options().write(true).read(true).open(&path).unwrap();
            let middle = file.metadata().unwrap().len() / 2;
            let mut byte = [0];
            file.read_exact_at(&mut byte, middle).unwrap();
            file.write_all_at(&[!byte[0]], middle).unwrap();
            let error = ThisMac.check_signature(&path).unwrap_err();
            assert!(error.contains(CHANGED), "{error}");
        }

        #[test]
        fn does_not_accept_what_someone_else_signed() {
            let error = ThisMac.check_signature(Path::new("/bin/ls")).unwrap_err();

            assert!(error.contains(REQUIREMENT_FAILED), "{error}");
        }

        /// It looks for the mark itself, as Time Machine may leave out the folder
        /// of the tests without one.
        #[test]
        fn marks_the_folder_as_out_of_the_backups() {
            let (folder, server) = (Folder::new(), Server::new());

            copies(&folder, &server, FakeMac::default())
                .executable(&|_, _| {})
                .unwrap();

            let marks = |path: &Path| {
                let output = Command::new("/usr/bin/xattr").arg(path).output().unwrap();
                String::from_utf8(output.stdout).unwrap()
            };
            let mark = "com.apple.metadata:com_apple_backup_excludeItem";
            assert!(marks(&folder.join("claude-code")).contains(mark));
            assert!(!marks(folder.path()).contains(mark));
        }

        #[test]
        fn sees_what_runs() {
            let this = std::env::current_exe().unwrap().canonicalize().unwrap();

            assert!(platform::running().unwrap().contains(&this));
        }
    }
}
