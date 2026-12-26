//! How Hako Bots starts and ends as a process, with a fake Claude Code.

use std::fs;
use std::io::Write;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use hako_runner::Over;
use hako_runner::app::Why;
use hako_runner::messages::{self, Ask, NO_CONVERSATION, Request, What};

use crate::host::{Folder, Host, INSIDE, LIMIT, one_at_a_time, write_executable};

/// A Claude Code that does not stop when it is asked to.
const STAYS: &str = "trap '' TERM; echo $$ >pid; settings; while :; do sleep 0.05; done";

/// The six seconds Hako Bots may take to end, and what a busy Mac takes besides.
const AT_MOST: Duration = Duration::from_secs(15);

/// Whether the Claude Code runs that wrote its ID to the file `pid`.
fn runs(host: &Host) -> bool {
    process_runs(host.written("pid").trim())
}

fn process_runs(id: &str) -> bool {
    kill(id, 0)
}

/// Sends a signal to the process with this ID, and gives whether there is one.
fn kill(id: &str, signal: i32) -> bool {
    // SAFETY: kill reads no memory of this process.
    unsafe { libc::kill(id.parse().unwrap(), signal) == 0 }
}

/// Waits for it to end, and gives the code it ended with.
fn ended(child: &mut Child) -> Option<i32> {
    let since = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status.code();
        }
        if since.elapsed() > LIMIT {
            child.kill().unwrap();
            panic!("it did not end");
        }
        thread::sleep(Duration::from_millis(10));
    }
}

/// Starts `executable` with these arguments and lines, as anyone can, and gives
/// how it ended.
fn started_by_anyone(executable: &Path, arguments: &[&Path], lines: &[u8]) -> Option<i32> {
    let mut child = one_at_a_time(|| {
        Command::new(executable)
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
    })
    .unwrap();
    // It may have ended already.
    let _ = child.stdin.take().unwrap().write_all(lines);
    ended(&mut child)
}

/// A request to start a Claude Code that does what `script` says, as a line.
fn request(host: &Host, script: &str) -> Vec<u8> {
    let mut line = serde_json::to_vec(&Request {
        conversation: "bot".into(),
        ask: Ask::Start(host.fake(script)),
    })
    .unwrap();
    line.push(b'\n');
    line
}

#[test]
fn ends_when_hako_does() {
    let mut host = Host::new();
    host.start("echo $$ >pid; settings; stay");
    host.happens();
    host.close();
    assert_eq!(host.over(), Over::Itself(Why::Closed));
    assert!(!runs(&host));
}

/// Whatever Claude Code does meanwhile.
#[test]
fn ends_in_time_with_a_claude_code_that_does_not() {
    for (what, script) in [
        ("does nothing more", STAYS),
        (
            "says more than anyone reads",
            "trap '' TERM; echo $$ >pid; settings; while :; do say 0123456789012345678901234567890123456789; done",
        ),
        (
            "leaves a command that has its pipes",
            "sleep 60 & echo $! >left; echo $$ >pid; settings; exit",
        ),
        (
            "is asked for its settings",
            "trap '' TERM; echo $$ >pid; while :; do sleep 0.05; done",
        ),
        (
            "is to stop for its settings",
            r#"trap '' TERM; echo $$ >pid; settings '{"file":"/x","path":"y","message":"z"}'; while :; do sleep 0.05; done"#,
        ),
    ] {
        let mut host = Host::new();
        host.start(script);
        host.written("pid");
        let closed = Instant::now();
        host.close();
        assert_eq!(host.over(), Over::Itself(Why::Closed), "{what}");
        assert!(closed.elapsed() < AT_MOST, "{what}: {:?}", closed.elapsed());
        assert!(!runs(&host), "{what}");
        let left = host.read("left");
        if !left.is_empty() {
            kill(left.trim(), libc::SIGTERM);
        }
    }
}

/// What was asked for just before the end is not begun after it.
#[test]
fn leaves_no_claude_code_that_was_to_start_as_it_ended() {
    for _ in 0..20 {
        let mut host = Host::new();
        host.start("echo $$ >pid; settings; stay");
        host.close();
        assert_eq!(host.over(), Over::Itself(Why::Closed));
        // It may not have come as far as to write it.
        let id = host.read("pid");
        assert!(id.is_empty() || !process_runs(id.trim()));
    }
}

/// A Claude Code that is still there for a while after Hako Bots was to end.
const TAKES_LONG: &str = "trap 'sleep 1; echo ended >left; exit' TERM; echo $$ >pid; settings; while :; do sleep 0.05; done";

/// Hako was opened again right after it ended.
#[test]
fn does_nothing_until_the_one_before_it_ended() {
    let mut first = Host::new();
    first.start(TAKES_LONG);
    first.written("pid");
    let next = Host::of(
        Folder::new(),
        &first
            .folder()
            .join("Hako Bots.app/Contents/MacOS/hako-bots"),
    );
    let left = first.folder().join("left");
    next.start(&format!("cat '{}' >found; settings; stay", left.display()));
    first.close();
    next.happens();
    assert_eq!(next.written("found"), "ended\n");
}

#[test]
fn gives_up_when_the_one_before_it_does_not_end() {
    let first = Host::new();
    first.start("settings; stay");
    first.happens();
    let next = Host::of(
        Folder::new(),
        &first
            .folder()
            .join("Hako Bots.app/Contents/MacOS/hako-bots"),
    );
    next.start("echo x >started");
    assert_eq!(next.over(), Over::Itself(Why::NotAlone));
    assert_eq!(next.read("started"), "");
}

/// A command that a Bot left running can be there for long.
#[test]
fn leaves_what_the_next_one_waits_for_to_none_that_it_started() {
    let mut first = Host::new();
    first.start("sleep 60 & echo $! >left; echo $$ >pid; settings; exit");
    let left = first.written("left");
    first.close();
    assert_eq!(first.over(), Over::Itself(Why::Closed));
    assert!(process_runs(left.trim()));
    let next = Host::of(
        Folder::new(),
        &first
            .folder()
            .join("Hako Bots.app/Contents/MacOS/hako-bots"),
    );
    next.start("settings; stay");
    next.happens();
    kill(left.trim(), libc::SIGTERM);
}

/// Started as Hako does it, with its pipes at hand, from a copy in `folder`.
fn started(folder: &Folder) -> Child {
    let copy = folder.copy("Hako Bots.app");
    one_at_a_time(|| {
        Command::new(INSIDE)
            .arg(copy)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
    })
    .unwrap()
}

/// As a Hako that is newer can ask for.
#[test]
fn says_so_when_it_is_asked_for_something_it_does_not_know_and_goes_on() {
    let (host, folder) = (Host::new(), Folder::new());
    let mut bot = started(&folder);
    let mut stdin = bot.stdin.take().unwrap();
    for line in [
        r#"{"conversation":"bot","ask":{"typed":1}}"#,
        r#"{"conversation":"bot","ask":"typed","more":"typed"}"#,
        r#"{"conversation":"bot","ask":{"Start":{"program":"typed"}}}"#,
        r#"{"typed":1}"#,
        "typed",
        "",
    ] {
        writeln!(stdin, "{line}").unwrap();
    }
    stdin
        .write_all(&request(&host, "echo $$ >pid; settings; stay"))
        .unwrap();
    host.written("pid");
    drop(stdin);

    assert_eq!(ended(&mut bot), Some(Why::Closed as i32));
    let said = bot.wait_with_output().unwrap();
    let mut messages = Vec::new();
    messages::read_messages(&said.stdout[..], |message| messages.push(message)).unwrap();
    let unknown = messages.iter().take_while(|is| is.what == What::Unknown);
    let of: Vec<_> = unknown.map(|is| is.conversation.as_str()).collect();
    let none = NO_CONVERSATION;
    assert_eq!(of, ["bot", "bot", "bot", none, none, none]);
    for said in [said.stdout, said.stderr] {
        assert!(!String::from_utf8(said).unwrap().contains("typed"));
    }
}

#[test]
fn ends_when_what_it_is_asked_for_is_cut_off() {
    let (host, folder) = (Host::new(), Folder::new());
    let mut bot = started(&folder);
    let mut stdin = bot.stdin.take().unwrap();
    stdin
        .write_all(&request(&host, "echo $$ >pid; settings; stay"))
        .unwrap();
    host.written("pid");
    stdin.write_all(b"{\"conversation\":\"typed\"").unwrap();
    drop(stdin);

    assert_eq!(ended(&mut bot), Some(Why::CutOff as i32));
    assert!(!runs(&host));
    let said = bot.wait_with_output().unwrap();
    for said in [said.stdout, said.stderr] {
        assert!(!String::from_utf8(said).unwrap().contains("typed"));
    }
}

#[test]
fn ends_in_time_when_nobody_reads_what_it_says() {
    let (host, folder) = (Host::new(), Folder::new());
    let mut bot = started(&folder);
    let mut stdin = bot.stdin.take().unwrap();
    // More than a pipe holds.
    let script = "trap '' TERM; settings; i=0; while [ $i -lt 5000 ]; do say $i; i=$((i + 1)); done; echo $$ >pid; while :; do say more; done";
    stdin.write_all(&request(&host, script)).unwrap();
    host.written("pid");
    let closed = Instant::now();
    drop(stdin);
    assert_eq!(ended(&mut bot), Some(Why::Closed as i32));
    assert!(closed.elapsed() < AT_MOST, "{:?}", closed.elapsed());
    assert!(!runs(&host));
}

#[test]
fn ends_when_nobody_can_read_what_it_says() {
    let (host, folder) = (Host::new(), Folder::new());
    let mut bot = started(&folder);
    drop(bot.stdout.take());
    let script = "echo $$ >pid; settings; stay";
    let mut stdin = bot.stdin.take().unwrap();
    stdin.write_all(&request(&host, script)).unwrap();
    assert_eq!(ended(&mut bot), Some(Why::Unheard as i32));
    let id = host.read("pid");
    assert!(id.is_empty() || !process_runs(id.trim()));
}

/// Hako hears of it however it ends, and can start the next one.
#[test]
fn says_that_all_is_over_when_hako_bots_ended() {
    let request = r#"{"conversation":"bot","what":"NotRunning"}"#;
    for (what, script, expected) in [
        (
            "at once",
            "exit 3",
            Over::Otherwise("exit status: 3".into()),
        ),
        (
            "while it was asked",
            "read -r _; kill -9 $$",
            Over::Otherwise("signal: 9 (SIGKILL)".into()),
        ),
        (
            "in the middle of a line",
            "read -r _; printf '{\"conver'; exit 3",
            Over::Otherwise("exit status: 3".into()),
        ),
        (
            "having said something Hako does not know",
            "read -r _; echo '{\"conversation\":\"typed\"}'; cat >/dev/null",
            Over::UnknownMessage,
        ),
    ] {
        let folder = Folder::new();
        let copy = folder.path().join("copy");
        write_executable(&copy, &format!("#!/bin/sh\necho '{request}'\n{script}\n"));
        let host = Host::of(folder, &copy);
        assert_eq!(host.next(), What::NotRunning, "{what}");
        for _ in 0..100 {
            host.ask(Ask::Stop);
        }
        let over = host.over();
        assert_eq!(over, expected, "{what}");
        assert!(!over.to_string().contains("typed"));
        host.ask(Ask::Stop);
    }
}

#[test]
fn says_that_all_is_over_when_someone_kills_it() {
    let host = Host::new();
    host.start("echo $PPID >bot; settings; stay");
    host.happens();
    assert!(kill(host.written("bot").trim(), libc::SIGKILL));
    assert_eq!(host.over(), Over::Otherwise("signal: 9 (SIGKILL)".into()));
}

#[test]
fn does_no_work_without_a_copy() {
    let folder = Folder::new();
    let broken = folder.path().join("broken");
    write_executable(&broken, "#!/nowhere\n");
    let not_to_run = folder.path().join("not-to-run");
    fs::write(&not_to_run, "#!/bin/sh\n").unwrap();
    for copy in [Path::new("/nowhere/hako-bots"), &broken, &not_to_run] {
        let host = Host::of(Folder::new(), copy);
        assert_eq!(host.over(), Over::Itself(Why::NoCopy), "{copy:?}");
    }
}

/// macOS takes what runs there for Hako, and a command of a Bot can start it.
#[test]
fn does_no_work_inside_another_app() {
    let host = Host::new();
    let folder = Folder::new();
    let hako = folder.path().join("Hako.app/Contents");
    let inside = folder.copy("Hako.app/Contents/Helpers/Hako Bots.app");
    fs::write(hako.join("Info.plist"), "").unwrap();
    symlink(hako.join("Helpers"), folder.path().join("linked")).unwrap();
    let linked = folder
        .path()
        .join("linked/Hako Bots.app/Contents/MacOS/hako-bots");
    symlink(&inside, folder.path().join("hako-bots")).unwrap();

    for inside in [&inside, &linked, &folder.path().join("hako-bots")] {
        for arguments in [&[] as &[&Path], &[inside]] {
            assert_eq!(
                started_by_anyone(inside, arguments, &request(&host, "echo x >started")),
                Some(Why::InsideAnApp as i32),
                "{inside:?} {arguments:?}"
            );
        }
        // As Hako starts it.
        assert_eq!(
            Host::of(Folder::new(), inside).over(),
            Over::Itself(Why::InsideAnApp),
            "{inside:?}"
        );
    }
    assert_eq!(host.read("started"), "");
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;

    unsafe extern "C" {
        /// Not public either (`permissions.rs`).
        safe fn responsibility_get_pid_responsible_for_pid(id: i32) -> i32;
    }

    fn responsible_for(id: &str) -> i32 {
        responsibility_get_pid_responsible_for_pid(id.trim().parse().unwrap())
    }

    fn this() -> i32 {
        responsibility_get_pid_responsible_for_pid(std::process::id().cast_signed())
    }

    /// As it would be when a command of a Bot started it.
    #[test]
    fn does_no_work_with_the_permissions_of_whoever_started_it() {
        let host = Host::new();
        let folder = Folder::new();
        assert_eq!(
            started_by_anyone(
                &folder.copy("Hako Bots.app"),
                &[],
                &request(&host, "echo x >started")
            ),
            Some(Why::NotItsOwn as i32)
        );
        assert_eq!(host.read("started"), "");
    }

    #[test]
    fn claude_code_has_the_permissions_of_hako_bots() {
        let host = Host::new();
        host.start("echo $$ >pid; echo $PPID >bot; settings; stay");
        host.happens();
        let bot = host.written("bot");
        assert_eq!(
            responsible_for(&host.written("pid")).to_string(),
            bot.trim()
        );
        assert_eq!(responsible_for(&bot).to_string(), bot.trim());
        assert_ne!(responsible_for(&bot), this());
    }

    /// A command of a Bot can write there.
    #[test]
    fn a_copy_that_was_changed_has_no_permissions_of_hako() {
        let folder = Folder::new();
        let copy = folder.path().join("copy");
        write_executable(
            &copy,
            &format!(
                "#!/bin/sh\necho $$ >'{}/pid'\ncat >/dev/null\n",
                folder.path().display()
            ),
        );
        let host = Host::of(folder, &copy);
        let id = host.written("pid");
        assert_eq!(responsible_for(&id).to_string(), id.trim());
    }
}
