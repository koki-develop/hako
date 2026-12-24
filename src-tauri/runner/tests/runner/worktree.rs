//! What makes the worktrees, as Claude Code runs it: in a folder of a repository,
//! with the name on its input.

use std::ffi::OsStr;
use std::fs::{self, Permissions};
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant, SystemTime};

use serde_json::json;

use crate::host::{Folder, INSIDE, one_at_a_time};

/// A clone, `hako`, of the repository `origin`, whose branch is `trunk`.
struct Clone(Folder);

impl Clone {
    fn new() -> Clone {
        let clone = Clone(Folder::new());
        clone.git(".", &["init", "-q", "-b", "trunk", "origin"]);
        clone.commit("origin", "one");
        clone.git(".", &["clone", "-q", "origin", "hako"]);
        clone
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.path().join(path)
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.at(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn git(&self, folder: &str, arguments: &[&str]) -> String {
        let mut git = Command::new("git");
        git.args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(arguments)
            .current_dir(self.at(folder));
        let output = one_at_a_time(|| git.output()).unwrap();
        assert!(output.status.success(), "{arguments:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim().into()
    }

    /// Commits a file of this name.
    fn commit(&self, folder: &str, file: &str) {
        self.write(&format!("{folder}/{file}"), "");
        self.git(folder, &["add", "-A"]);
        self.git(folder, &["commit", "-q", "-m", file]);
    }

    fn try_to_make(&self, folder: &str, name: &str) -> Output {
        let mut hook = Command::new(INSIDE);
        hook.args([
            OsStr::new("make-worktree"),
            self.at("worktrees").as_os_str(),
        ])
        .current_dir(self.at(folder))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        let mut hook = one_at_a_time(|| hook.spawn()).unwrap();
        let input = json!({"hook_event_name": "WorktreeCreate", "cwd": "/", "name": name});
        let mut stdin = hook.stdin.take().unwrap();
        stdin.write_all(input.to_string().as_bytes()).unwrap();
        drop(stdin);
        hook.wait_with_output().unwrap()
    }

    /// Makes one, and gives where it is, in here.
    fn make(&self, folder: &str, name: &str) -> String {
        let output = self.try_to_make(folder, name);
        assert!(output.status.success(), "{output:?}");
        let path = String::from_utf8(output.stdout).unwrap();
        let path = Path::new(path.strip_suffix('\n').unwrap());
        path.strip_prefix(self.0.path())
            .unwrap()
            .to_str()
            .unwrap()
            .into()
    }

    /// Why it could not.
    fn fail(&self, folder: &str, name: &str) -> String {
        let output = self.try_to_make(folder, name);
        assert!(!output.status.success(), "{output:?}");
        assert!(output.stdout.is_empty(), "{output:?}");
        String::from_utf8(output.stderr).unwrap()
    }

    fn subject(&self, folder: &str) -> String {
        self.git(folder, &["log", "-1", "--format=%s"])
    }
}

#[test]
fn makes_it_in_the_folder_of_hako_and_of_the_repository() {
    let clone = Clone::new();
    clone.write("hako/sub/x", "");
    symlink("hako/sub", clone.at("link")).unwrap();

    assert_eq!(clone.make("hako", "a1"), "worktrees/hako/a1");
    assert_eq!(clone.make("hako/sub", "a2"), "worktrees/hako/a2");
    assert_eq!(clone.make("link", "a3"), "worktrees/hako/a3");
    assert_eq!(clone.make("worktrees/hako/a1", "a4"), "worktrees/hako/a4");
    let branch = clone.git("worktrees/hako/a4", &["branch", "--show-current"]);
    assert_eq!(branch, "worktree-a4");
    assert_eq!(clone.git("hako", &["status", "--short"]), "?? sub/");
}

#[test]
fn begins_from_the_default_branch_of_the_remote() {
    let clone = Clone::new();
    clone.git("hako", &["switch", "-q", "-c", "other"]);
    clone.commit("hako", "mine");
    clone.commit("origin", "two");
    let first = clone.make("hako", "a1");
    assert_eq!(clone.subject(&first), "two");
    // It pushes nowhere by itself.
    let config = clone.git("hako", &["config", "--list"]);
    assert!(!config.contains("branch.worktree-a1"), "{config}");

    // What was fetched within a day is new enough.
    clone.commit("origin", "three");
    let second = clone.make("hako", "a2");
    assert_eq!(clone.subject(&second), "two");

    let day = Duration::from_secs(24 * 60 * 60 + 60);
    let fetched = fs::File::options()
        .write(true)
        .open(clone.at("hako/.git/FETCH_HEAD"))
        .unwrap();
    fetched.set_modified(SystemTime::now() - day).unwrap();
    let third = clone.make("hako", "a3");
    assert_eq!(clone.subject(&third), "three");
}

/// As in a repository that was made here and pushed.
#[test]
fn finds_out_which_branch_is_the_default() {
    let clone = Clone::new();
    clone.git("hako", &["remote", "set-head", "origin", "--delete"]);
    clone.commit("hako", "mine");
    let made = clone.make("hako", "a1");
    assert_eq!(clone.subject(&made), "one");
}

#[test]
fn begins_from_what_is_here_when_the_remote_is_out_of_reach() {
    let clone = Clone::new();
    clone.commit("hako", "mine");
    clone.git("hako", &["remote", "set-url", "origin", "/nowhere"]);
    let made = clone.make("hako", "a1");
    assert_eq!(clone.subject(&made), "one");

    clone.git("hako", &["remote", "remove", "origin"]);
    let made = clone.make("hako", "a2");
    assert_eq!(clone.subject(&made), "mine");
}

/// Nor what it started, such as ssh.
#[test]
fn does_not_wait_long_for_the_remote() {
    let clone = Clone::new();
    clone.write("slow", "#!/bin/sh\nsleep 60\n");
    fs::set_permissions(clone.at("slow"), Permissions::from_mode(0o755)).unwrap();
    let slow = clone.at("slow");
    clone.git(
        "hako",
        &["config", "remote.origin.uploadpack", slow.to_str().unwrap()],
    );
    let since = Instant::now();
    let made = clone.make("hako", "a1");
    assert!(since.elapsed() < Duration::from_secs(20));
    assert_eq!(clone.subject(&made), "one");
}

/// As Claude Code does where it makes the worktree itself.
#[test]
fn copies_what_git_ignores_and_the_repository_lists() {
    let clone = Clone::new();
    for file in [
        ".env",
        "sub/.env",
        "あ b.local",
        "whole/a",
        "whole/b/c",
        "part/x.json",
        "part/y.json",
        "part/.env",
        "node_modules/p/.env",
        "node_modules/p/x",
        "tools/.claude/skills/s.md",
        "tools/.claude/z",
        "not-ignored",
    ] {
        clone.write(&format!("hako/{file}"), file);
    }
    clone.write("hako/sub/tracked", "");
    clone.write(
        "hako/.gitignore",
        ".env\n*.local\nwhole\npart/\nnode_modules\n.claude\nlink\n",
    );
    clone.write(
        "hako/.worktreeinclude",
        "# These\n.env\n*.local\nwhole/\npart/*.json  \n!part/y.json\n**/.claude/skills/*.md\n\
         link\nnot-ignored\n",
    );
    symlink("/etc/hosts", clone.at("hako/link")).unwrap();
    fs::set_permissions(clone.at("hako/whole/a"), Permissions::from_mode(0o755)).unwrap();
    // The default branch need not have the list, nor the worktree of a worker, which
    // is where a subagent gets one.
    let made = clone.make("hako/sub", "a1");
    let made_there = clone.make(&made, "a2");
    assert!(clone.at(&made_there).join(".env").exists());

    let all = clone.git(&made, &["-c", "core.quotePath=false", "ls-files", "-o"]);
    let mut all: Vec<&str> = all.lines().collect();
    all.sort_unstable();
    let mut wanted = [
        ".env",
        "part/x.json",
        "sub/.env",
        "tools/.claude/skills/s.md",
        "whole/a",
        "whole/b/c",
        "あ b.local",
    ];
    wanted.sort_unstable();
    assert_eq!(all, wanted);
    let copy = clone.at(&made).join("whole/a");
    assert_eq!(fs::read_to_string(&copy).unwrap(), "whole/a");
    assert_eq!(
        fs::metadata(&copy).unwrap().permissions().mode() & 0o111,
        0o111
    );
}

#[test]
fn says_why_it_could_not_and_leaves_what_is_there() {
    let clone = Clone::new();
    for name in ["", ".", ".."] {
        let why = clone.fail("hako", name);
        assert!(why.contains("name"), "{name}: {why}");
    }

    clone.write("worktrees/hako/a1/mine", "");
    let why = clone.fail("hako", "a1");
    assert!(why.contains("already exists"), "{why}");
    assert!(clone.at("worktrees/hako/a1/mine").exists());

    clone.git(".", &["init", "-q", "empty"]);
    let why = clone.fail("empty", "a2");
    assert!(why.contains("HEAD"), "{why}");
    fs::create_dir(clone.at("plain")).unwrap();
    let why = clone.fail("plain", "a3");
    assert!(why.contains("not a git repository"), "{why}");
}

/// What the user has here can be something else in the commit that it begins from.
#[test]
fn copies_nothing_over_what_is_there_or_through_a_link() {
    let clone = Clone::new();
    clone.write("mine/x", "mine");
    clone.write("origin/file", "of the commit");
    clone.write("origin/folder", "of the commit");
    symlink(clone.at("mine/x"), clone.at("origin/link")).unwrap();
    symlink(clone.at("mine"), clone.at("origin/linked")).unwrap();
    clone.commit("origin", "two");

    // The last one is not UTF-8.
    let files = "file\nfolder/\nlink\nlinked/\nother\n";
    clone.write("hako/.gitignore", files);
    let list = [files.as_bytes(), b"# \xff\n"].concat();
    fs::write(clone.at("hako/.worktreeinclude"), list).unwrap();
    for file in [
        "file",
        "folder/x",
        "link",
        "linked/x",
        "linked/new/x",
        "other",
    ] {
        clone.write(&format!("hako/{file}"), "changed");
    }
    let made = clone.make("hako", "a1");
    assert_eq!(clone.git(&made, &["status", "--short"]), "?? other");
    assert_eq!(fs::read_to_string(clone.at("mine/x")).unwrap(), "mine");
    assert_eq!(fs::read_dir(clone.at("mine")).unwrap().count(), 1);
}

/// It renamed its branch.
#[test]
fn finds_the_default_branch_again_when_the_one_it_knew_is_gone() {
    let clone = Clone::new();
    clone.git("origin", &["branch", "-m", "main"]);
    clone.git("hako", &["fetch", "-q", "--prune"]);
    clone.commit("hako", "mine");
    let made = clone.make("hako", "a1");
    assert_eq!(clone.subject(&made), "one");
}

/// Its name is what the remote says, and could be an option of git.
#[test]
fn takes_the_name_of_the_branch_for_nothing_else() {
    let clone = Clone::new();
    let ran = clone.at("ran");
    clone.write("run", &format!("#!/bin/sh\ntouch {}\n", ran.display()));
    fs::set_permissions(clone.at("run"), Permissions::from_mode(0o755)).unwrap();
    let name = format!("--upload-pack={}", clone.at("run").display());
    let branch = format!("refs/heads/{name}");
    clone.git("origin", &["update-ref", &branch, "HEAD"]);
    clone.git("origin", &["symbolic-ref", "HEAD", &branch]);
    clone.git(".", &["clone", "-q", "origin", "other"]);
    clone.git("origin", &["switch", "-q", "trunk"]);
    clone.make("other", "a1");
    assert!(!ran.exists());

    // Nor for a tag.
    clone.git("origin", &["tag", "trunk"]);
    clone.commit("origin", "two");
    let made = clone.make("hako", "a2");
    assert_eq!(clone.subject(&made), "two");
}

/// Its `.git` is a file that leads elsewhere.
#[test]
fn makes_one_of_a_submodule() {
    let clone = Clone::new();
    let add = ["-c", "protocol.file.allow=always", "submodule", "--quiet"];
    let what = ["add", "--name", "other", "../origin", "libs/thing"];
    clone.git("hako", &[&add[..], &what[..]].concat());
    for (file, text) in [
        (".env", ""),
        (".gitignore", ".env\n"),
        (".worktreeinclude", ".env\n"),
    ] {
        clone.write(&format!("hako/libs/thing/{file}"), text);
    }
    let made = clone.make("hako/libs/thing", "a1");
    assert_eq!(made, "worktrees/thing/a1");
    assert!(clone.at("worktrees/thing/a1/.env").exists());
}

/// A bare one has no files of the user to copy.
#[test]
fn makes_one_of_a_bare_repository() {
    let clone = Clone::new();
    clone.git(".", &["clone", "-q", "--bare", "origin", "bare.git"]);
    assert_eq!(clone.make("bare.git", "a/b"), "worktrees/bare.git/a+b");
}

/// Such as those of lefthook, which can fail, and are for the user.
#[test]
fn runs_no_hook_of_the_repository() {
    let clone = Clone::new();
    let ran = clone.at("ran");
    for hook in ["post-checkout", "reference-transaction"] {
        let hook = format!("hako/.git/hooks/{hook}");
        let script = format!("#!/bin/sh\ntouch {}\nexit 1\n", ran.display());
        clone.write(&hook, &script);
        fs::set_permissions(clone.at(&hook), Permissions::from_mode(0o755)).unwrap();
    }
    clone.commit("origin", "two");
    clone.make("hako", "a1");
    assert!(!ran.exists());
}
