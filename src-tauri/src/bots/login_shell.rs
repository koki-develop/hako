//! The `PATH` of the user, as their Terminal has it. macOS starts an app with a
//! short one, without the tools that the user installed, and their shell alone
//! knows what they added to it.
//!
//! Only the `PATH` is taken. The files of the shell can set the key of an API
//! too, and with one, Claude Code asks for pay by use and not for the plan of the
//! user.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

/// A shell that takes longer waits for something that never comes. VS Code gives
/// it as long.
const LIMIT: Duration = Duration::from_secs(10);

/// Around the answer, as the files of a shell can write things of their own.
const MARK: &str = "hako-path-5b1e";

/// It takes as long as a new window of the Terminal, so it is not for the main
/// thread. The error has nothing of what the shell wrote.
pub fn path() -> Result<String, String> {
    let shell = std::env::var("SHELL").map_err(|error| format!("SHELL: {error}"))?;
    path_of(&shell, &[], LIMIT)
}

fn path_of(shell: &str, environment: &[(&str, &str)], limit: Duration) -> Result<String, String> {
    // People set the `PATH` in the files of a login shell and in those of an
    // interactive one, so it is both. fish has a list where the others have
    // text, so a program writes it.
    let mut child = Command::new(shell)
        .args(["-i", "-l", "-c"])
        .arg(format!(
            "echo; echo {MARK}; /usr/bin/printenv PATH; echo {MARK}"
        ))
        .envs(environment.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("{shell}: {error}"))?;
    let stdout = child.stdout.take();
    let (sender, answer) = channel();
    // Not to the end: something that the files of the shell left running can
    // hold it open.
    thread::spawn(move || {
        let mut lines = BufReader::new(stdout?)
            .lines()
            .map_while(Result::ok)
            .skip_while(|line| line != MARK)
            .skip(1);
        let path = lines.next()?;
        (lines.next()? == MARK).then(|| sender.send(path).ok())?
    });
    let path = answer.recv_timeout(limit);
    // It is done, or takes too long.
    let _ = child.kill();
    let _ = child.wait();
    path.map_err(|error| format!("{shell} does not say its PATH: {error}"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Instant;

    use super::*;
    use crate::testing::Folder;

    const SYSTEM: &str = "/usr/bin:/bin";

    /// The `PATH` of a shell with these files in the home folder.
    fn with(shell: &str, files: &[(&str, &str)], limit: Duration) -> Result<String, String> {
        let home = Folder::new();
        for (name, text) in files {
            let path = home.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        path_of(
            shell,
            &[
                ("HOME", home.path().to_str().unwrap()),
                ("PATH", SYSTEM),
                // Or it uses the files of the one who runs the tests.
                ("ZDOTDIR", home.path().to_str().unwrap()),
                ("XDG_CONFIG_HOME", home.join(".config").to_str().unwrap()),
            ],
            limit,
        )
    }

    fn has(path: &str, folders: &[&str]) {
        for folder in folders {
            assert!(
                path.split(':').any(|has| has == *folder),
                "no {folder} in {path}"
            );
        }
    }

    #[test]
    fn has_what_every_file_of_the_shell_adds() {
        let all: [(&str, &[(&str, &str)]); 3] = [
            (
                "/bin/zsh",
                &[
                    (".zprofile", "export PATH=/login:$PATH"),
                    (".zshrc", "export PATH=/interactive:$PATH"),
                ],
            ),
            (
                "/bin/bash",
                &[
                    (".bash_profile", "export PATH=/login:$PATH; . ~/.bashrc"),
                    // Many of them end here for a shell that is not interactive.
                    (
                        ".bashrc",
                        "case $- in *i*) ;; *) return;; esac; export PATH=/interactive:$PATH",
                    ),
                ],
            ),
            (
                "/usr/bin/fish",
                &[(
                    ".config/fish/config.fish",
                    "if status is-login; set -gx PATH /login $PATH; end
                     if status is-interactive; set -gx PATH /interactive $PATH; end",
                )],
            ),
        ];
        for (shell, files) in all {
            // macOS has no fish, and Linux often neither it nor zsh.
            if shell != "/bin/bash" && !Path::new(shell).exists() {
                continue;
            }
            let path = with(shell, files, LIMIT).unwrap();
            has(&path, &["/login", "/interactive", "/usr/bin"]);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn asks_the_shell_of_the_user() {
        has(&path().unwrap(), &["/usr/bin"]);
    }

    #[test]
    fn leaves_out_what_the_files_of_the_shell_write() {
        let path = with(
            "/bin/bash",
            &[(
                ".bash_profile",
                "echo welcome; printf 'no new line'; PATH=/login:$PATH; trap 'echo bye' EXIT",
            )],
            LIMIT,
        );
        has(&path.unwrap(), &["/login"]);
    }

    #[test]
    fn does_not_wait_for_what_the_files_of_the_shell_leave_running() {
        let started = Instant::now();
        with("/bin/bash", &[(".bash_profile", "sleep 5 &")], LIMIT).unwrap();
        assert!(started.elapsed() < Duration::from_secs(4));
    }

    #[test]
    fn fails_with_a_shell_that_does_not_answer() {
        assert!(with("/nowhere/sh", &[], LIMIT).is_err());

        let ends = [(".bash_profile", "echo secret; exit 1")];
        let error = with("/bin/bash", &ends, LIMIT).unwrap_err();
        assert!(!error.contains("secret"), "{error}");

        let hangs = [(".bash_profile", "while :; do sleep 0.1; done")];
        let started = Instant::now();
        assert!(with("/bin/bash", &hangs, Duration::from_millis(500)).is_err());
        assert!(started.elapsed() < Duration::from_secs(4));
    }
}
