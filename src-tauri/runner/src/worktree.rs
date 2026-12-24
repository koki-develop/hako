//! Makes the worktree of a worker, in the folder of Hako instead of the
//! repository, where it would show up as a new file.
//!
//! Claude Code runs this as a hook (`WorktreeCreate`) and goes there itself, which
//! also has it keep the worker from the folder that the user has open. The hook
//! takes the place of all that Claude Code does to make one, so the rest is as it
//! does it: which commit it begins from, and `.worktreeinclude`. It runs in the
//! folder of the worker, also for a subagent that gets a worktree of its own.
//! This is to go once the setting `worktree.location` is not for the desktop app of
//! Claude alone.
//! <https://code.claude.com/docs/en/worktrees>

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::keep::KEEPS_ALL;
use crate::process;

/// What Hako Bots is started with to do this. The folder for the worktrees comes
/// after it.
pub const ARGUMENT: &str = "make-worktree";

/// What was fetched within this long is new enough.
const NEW: Duration = Duration::from_secs(24 * 60 * 60);

/// How long to wait for a remote.
const PATIENCE: Duration = Duration::from_secs(5);

const GLANCE: Duration = Duration::from_millis(10);

const INCLUDE: &str = ".worktreeinclude";

#[derive(Deserialize)]
struct Input {
    name: String,
}

/// The settings of the Claude Code of a worker, which have it run this. `program` is Hako
/// Bots.
pub fn settings(program: &Path, worktrees: &Path) -> Value {
    let (keeps_all, days) = KEEPS_ALL;
    json!({keeps_all: days, "hooks": {"WorktreeCreate": [{"hooks": [{
        "type": "command", "command": program, "args": [ARGUMENT, worktrees],
    }]}]}})
}

/// Reads what Claude Code asks for, and says where the worktree is, or why there
/// is none.
pub fn run(worktrees: &Path) -> ExitCode {
    let made = serde_json::from_reader(io::stdin())
        .map_err(|error| format!("Claude Code asked for something else: {error}"))
        .and_then(|input: Input| make(worktrees, &input.name));
    let (said, code) = match made {
        Ok(path) => (
            io::stdout().write_all(&[path.as_os_str().as_bytes(), b"\n"].concat()),
            ExitCode::SUCCESS,
        ),
        Err(why) => (writeln!(io::stderr(), "{why}"), ExitCode::FAILURE),
    };
    if said.is_ok() {
        code
    } else {
        ExitCode::FAILURE
    }
}

fn make(worktrees: &Path, name: &str) -> Result<PathBuf, String> {
    // As Claude Code does it.
    let name = name.replace('/', "+");
    if matches!(&*name, "" | "." | "..") {
        return Err(format!("this cannot be the name of a worktree: {name:?}"));
    }
    let repository = repository()?;
    let folder = repository
        .file_name()
        .ok_or("the repository is in no folder")?;
    let path = worktrees.join(folder).join(&name);

    let mut add = command(&["worktree", "add"]);
    add.args(["--quiet", "--no-track", "-b"])
        .arg(format!("worktree-{name}"))
        .arg(&path)
        .arg(newest());
    output(add)?;
    include(&repository, &path);
    Ok(path)
}

/// The folder that the user has the repository in, also from within a worktree.
fn repository() -> Result<PathBuf, String> {
    let path = |bytes: &[u8]| PathBuf::from(OsStr::from_bytes(bytes.trim_ascii_end()));
    let dirs = git(&[
        "rev-parse",
        "--path-format=absolute",
        "--git-dir",
        "--git-common-dir",
    ])?;
    let mut dirs = dirs.split(|byte| *byte == b'\n');
    if dirs.next() == dirs.next()
        && let Ok(top) = git(&["rev-parse", "--show-toplevel"])
    {
        return Ok(path(&top));
    }
    // The first one is the repository, or where a bare one is. Of a submodule it
    // would be the folder in `.git`.
    git(&["worktree", "list", "--porcelain", "-z"])?
        .split(|byte| *byte == 0)
        .next()
        .and_then(|line| line.strip_prefix(b"worktree "))
        .map(path)
        .ok_or_else(|| "git does not say where the repository is".into())
}

/// The commit to begin from: the default branch of the remote, or the current one
/// where there is no remote.
fn newest() -> &'static str {
    const DEFAULT: &str = "refs/remotes/origin/HEAD";
    let branch = || {
        // It can lead to a branch that is gone.
        git(&["rev-parse", "--verify", "--quiet", DEFAULT]).ok()?;
        let name = git(&["symbolic-ref", "--quiet", DEFAULT]).ok()?;
        let name = String::from_utf8(name).ok()?;
        Some(name.trim().strip_prefix("refs/remotes/origin/")?.to_owned())
    };
    let until = Instant::now() + PATIENCE;
    // Only a clone knows it from the start.
    let known = branch().or_else(|| {
        reach(&["remote", "set-head", "origin", "--auto"], until);
        branch()
    });
    let Some(branch) = known else {
        return "HEAD";
    };
    if !is_new() {
        // In full, as the remote can name it like an option or a tag.
        let branch = format!("+refs/heads/{branch}:refs/remotes/origin/{branch}");
        let fetch = [
            "fetch",
            "--quiet",
            "--no-auto-maintenance",
            "origin",
            &branch,
        ];
        reach(&fetch, until);
    }
    DEFAULT
}

/// One that failed counts as well, and one that is still under way, as with Claude
/// Code.
fn is_new() -> bool {
    git(&["rev-parse", "--git-path", "FETCH_HEAD"])
        .ok()
        .and_then(|path| fs::metadata(OsStr::from_bytes(path.trim_ascii_end())).ok())
        .and_then(|fetched| fetched.modified().ok()?.elapsed().ok())
        .is_some_and(|age| age < NEW)
}

/// Asks the remote. What is here is good enough when that does not work in time,
/// as without a network.
fn reach(arguments: &[&str], until: Instant) {
    let mut git = command(arguments);
    // With what it starts, such as ssh.
    git.process_group(0)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let Ok(mut git) = git.spawn() else { return };
    while matches!(git.try_wait(), Ok(None)) {
        if Instant::now() > until {
            // Not by force: it would leave its locks behind.
            process::stop_group(&git);
            let _ = git.wait();
            return;
        }
        thread::sleep(GLANCE);
    }
}

/// Copies the files that git ignores and `.worktreeinclude` lists, such as `.env`.
/// Like Claude Code, it does without the ones that it cannot copy.
fn include(repository: &Path, worktree: &Path) {
    let Ok(list) = fs::read(repository.join(INCLUDE)) else {
        return;
    };
    let files = included(repository, &String::from_utf8_lossy(&list));
    for file in files.unwrap_or_default() {
        let file = Path::new(OsStr::from_bytes(&file));
        let from = repository.join(file);
        // Claude Code leaves links out too.
        if fs::symlink_metadata(&from).is_ok_and(|kind| kind.is_file())
            && let Some(to) = place(worktree, file)
        {
            let _ = fs::copy(from, to);
        }
    }
}

/// Where a file goes in the worktree, whose folders are made. There is none when
/// something of the commit is there, or on the way: a link could lead anywhere.
fn place(worktree: &Path, file: &Path) -> Option<PathBuf> {
    let mut path = worktree.to_path_buf();
    for folder in file.parent()? {
        path.push(folder);
        match fs::symlink_metadata(&path) {
            Ok(kind) if kind.is_dir() => {}
            Ok(_) => return None,
            Err(_) => fs::create_dir(&path).ok()?,
        }
    }
    path.push(file.file_name()?);
    fs::symlink_metadata(&path).is_err().then_some(path)
}

/// A folder that git ignores as a whole, such as `node_modules`, only has some of
/// its files copied where the list means the folder: `.env` alone does not.
fn included(top: &Path, list: &str) -> Result<Vec<Vec<u8>>, String> {
    let ignored = |more: &[&OsStr]| -> Result<Vec<Vec<u8>>, String> {
        let mut git = command(&["ls-files", "-z", "--others", "--ignored"]);
        git.args(more).current_dir(top);
        Ok(output(git)?
            .split(|byte| *byte == 0)
            .filter(|file| !file.is_empty())
            .map(<[u8]>::to_vec)
            .collect())
    };
    let standard = OsStr::new("--exclude-standard");
    let listed: HashSet<Vec<u8>> = ignored(&[OsStr::new("--exclude-from=.worktreeinclude")])?
        .into_iter()
        .collect();

    let mut files = Vec::new();
    for one in ignored(&[standard, OsStr::new("--directory")])? {
        if !one.ends_with(b"/") {
            files.extend(listed.contains(&one).then_some(one));
            continue;
        }
        if !listed.iter().any(|file| file.starts_with(&one)) {
            continue;
        }
        let folder = OsStr::from_bytes(&one);
        let all = ignored(&[standard, OsStr::new("--"), folder])?;
        if all.iter().all(|file| listed.contains(file)) {
            files.extend(all);
            continue;
        }
        let means = list.lines().filter(|line| means(line, Path::new(folder)));
        let mut arguments: Vec<String> = means
            .map(|line| format!("--exclude={}", line.trim_end()))
            .collect();
        if !arguments.is_empty() {
            arguments.push("--".into());
            let mut arguments: Vec<&OsStr> = arguments.iter().map(OsStr::new).collect();
            arguments.push(folder);
            files.extend(ignored(&arguments)?);
        }
    }
    Ok(files)
}

/// Whether a line of the list says where a file is, and that can be in this folder.
fn means(line: &str, folder: &Path) -> bool {
    let line = line.trim_end().trim_start_matches('!');
    match line.strip_prefix("**/") {
        Some(rest) => rest
            .split_once('/')
            .is_some_and(|(first, _)| folder.iter().any(|part| part == first)),
        None => !line.starts_with('#') && line.trim_end_matches('/').contains('/'),
    }
}

fn git(arguments: &[&str]) -> Result<Vec<u8>, String> {
    output(command(arguments))
}

fn command(arguments: &[&str]) -> Command {
    let mut git = Command::new("git");
    // A command can have put these into the repository, and Claude Code does not
    // run them here either.
    git.args([
        "-c",
        "core.hooksPath=/dev/null",
        "-c",
        "core.fsmonitor=false",
    ])
    .args(arguments)
    // Nobody is there to answer.
    .env("GIT_TERMINAL_PROMPT", "0")
    .env("GIT_ASKPASS", "")
    .env("GCM_INTERACTIVE", "never")
    .stdin(Stdio::null());
    git
}

fn output(mut git: Command) -> Result<Vec<u8>, String> {
    let output = git
        .output()
        .map_err(|error| format!("could not run git: {error}"))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}
