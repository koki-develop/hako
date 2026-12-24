//! Makes the worktree of a worker, in the folder of Hako instead of the
//! repository, where it would show up as a new file.
//!
//! Claude Code runs this as a hook (`WorktreeCreate`) and goes there itself, which
//! also has it keep the worker from the folder that the user has open. The hook
//! takes the place of all that Claude Code does to make one, so the rest is as it
//! does it: which commit it begins from, and `.worktreeinclude`. It runs in the
//! folder of the worker, also for a subagent that gets a worktree of its own.
//! <https://code.claude.com/docs/en/worktrees>

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};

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

/// The settings that have Claude Code run this. `program` is Hako Bots.
pub fn settings(program: &Path, worktrees: &Path) -> Value {
    json!({"hooks": {"WorktreeCreate": [{"hooks": [{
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
    let mut parts = Path::new(name).components();
    if !matches!((parts.next(), parts.next()), (Some(Component::Normal(part)), None) if part == name)
    {
        return Err(format!("this cannot be the name of a worktree: {name:?}"));
    }
    // The first one is the repository itself, also from within another one.
    let all = git(&["worktree", "list", "--porcelain", "-z"])?;
    let repository = all
        .split(|byte| *byte == 0)
        .next()
        .and_then(|line| line.strip_prefix(b"worktree "))
        .map(|path| Path::new(OsStr::from_bytes(path)))
        .and_then(Path::file_name)
        .ok_or("git does not say where the repository is")?;
    let path = worktrees.join(repository).join(name);

    let mut add = command(&["-c", "core.hooksPath=/dev/null", "worktree", "add"]);
    add.args(["--quiet", "--no-track", "-b"])
        .arg(format!("worktree-{name}"))
        .arg(&path)
        .arg(newest());
    output(add)?;
    include(&path)?;
    Ok(path)
}

/// The commit to begin from: the default branch of the remote, or the current one
/// where there is no remote.
fn newest() -> &'static str {
    const DEFAULT: &str = "refs/remotes/origin/HEAD";
    let branch = || {
        let name = git(&["symbolic-ref", "--quiet", DEFAULT]).ok()?;
        let name = String::from_utf8(name).ok()?;
        Some(name.trim().strip_prefix("refs/remotes/origin/")?.to_owned())
    };
    // Only a clone knows it from the start.
    let known = branch().or_else(|| {
        reach(&["remote", "set-head", "origin", "--auto"]);
        branch()
    });
    let Some(branch) = known else {
        return "HEAD";
    };
    if !is_new() {
        reach(&["fetch", "--quiet", "origin", &branch]);
    }
    DEFAULT
}

fn is_new() -> bool {
    git(&["rev-parse", "--git-path", "FETCH_HEAD"])
        .ok()
        .and_then(|path| fs::metadata(OsStr::from_bytes(path.trim_ascii_end())).ok())
        .and_then(|fetched| fetched.modified().ok()?.elapsed().ok())
        .is_some_and(|age| age < NEW)
}

/// Asks the remote, for a few seconds at most. What is here is good enough when
/// that does not work, as without a network.
fn reach(arguments: &[&str]) {
    let mut git = command(arguments);
    // With what it starts, such as ssh.
    git.process_group(0)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let Ok(mut git) = git.spawn() else { return };
    let since = Instant::now();
    while matches!(git.try_wait(), Ok(None)) {
        if since.elapsed() > PATIENCE {
            process::kill_group(&git);
            let _ = git.wait();
            return;
        }
        thread::sleep(GLANCE);
    }
}

/// Copies the files that git ignores and `.worktreeinclude` lists, such as `.env`.
fn include(to: &Path) -> Result<(), String> {
    let top = git(&["rev-parse", "--show-toplevel"])?;
    let from = Path::new(OsStr::from_bytes(top.trim_ascii_end()));
    let list = match fs::read_to_string(from.join(INCLUDE)) {
        Ok(list) => list,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("could not read {INCLUDE}: {error}")),
    };
    for file in included(from, &list)? {
        let file = Path::new(OsStr::from_bytes(&file));
        let (one, copy) = (from.join(file), to.join(file));
        // Claude Code leaves links out too.
        if !fs::symlink_metadata(&one).is_ok_and(|kind| kind.is_file()) {
            continue;
        }
        copy.parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::copy(&one, &copy))
            .map_err(|error| format!("could not copy {}: {error}", file.display()))?;
    }
    Ok(())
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
        let mut arguments: Vec<String> = means.map(|line| format!("--exclude={line}")).collect();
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
    // Nobody is there to answer.
    git.args(arguments)
        .env("GIT_TERMINAL_PROMPT", "0")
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
