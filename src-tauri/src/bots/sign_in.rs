//! Claude Code signs the user in to Claude by itself (`claude auth login`), on a page of
//! Anthropic in the browser. Hako only starts that and hears how it ended: what Claude
//! Code writes about it is not even read. No Tauri types.

use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};

/// `claude auth login` waits for as long as the page in the browser is not done, also when
/// the user closed it. So this ends it once nobody holds the other end of its input, which
/// macOS closes too when Hako is gone.
const SCRIPT: &str = r#"
"$0" auth login </dev/null &
login=$!
exec 3<&0
{ read -r _ <&3; kill "$login"; } 2>/dev/null &
given_up=$!
wait "$login"
ended=$?
kill "$given_up" 2>/dev/null
[ "$ended" -eq 0 ] && exec "$0" auth status </dev/null
"#;

/// It is given up when this is dropped.
pub struct SigningIn {
    _input: ChildStdin,
}

/// Opens the page in the browser. The second one is for [`is_signed_in`].
pub fn start(claude_code: &Path) -> Result<(SigningIn, Child), String> {
    let mut child = Command::new("/bin/sh")
        .args(["-c", SCRIPT])
        .arg(claude_code)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())?;
    let input = child.stdin.take().ok_or("it has no input")?;
    Ok((SigningIn { _input: input }, child))
}

/// Waits until the user is done, or it is given up.
pub fn is_signed_in(mut child: Child) -> bool {
    child.wait().is_ok_and(|status| status.success())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::testing::Folder;

    /// A Claude Code that does this when it is to sign in, and this when it is asked.
    fn claude_code(folder: &Folder, login: &str, status: &str) -> PathBuf {
        let path = folder.join("claude");
        let script = format!(
            "#!/bin/sh\ncd '{}'\ncase \"$*\" in\n'auth login') {login};;\n'auth status') {status};;\nesac\n",
            folder.path().display()
        );
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[test]
    fn asks_claude_code_whether_the_user_is_signed_in_after_all() {
        for (login, status, expected) in [
            ("exit 0", "exit 0", true),
            ("exit 0", "exit 1", false),
            ("exit 1", "exit 0", false),
        ] {
            let folder = Folder::new();
            let (_signing_in, child) = start(&claude_code(&folder, login, status)).unwrap();
            assert_eq!(is_signed_in(child), expected, "{login}, {status}");
        }
    }

    #[test]
    fn ends_what_nobody_waits_for_any_more() {
        let folder = Folder::new();
        let login = "echo $$ > new; mv new pid; exec sleep 60";
        let (signing_in, child) = start(&claude_code(&folder, login, "exit 0")).unwrap();
        let start = Instant::now();
        let pid = loop {
            if let Ok(pid) = fs::read_to_string(folder.join("pid")) {
                break pid;
            }
            assert!(start.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(10));
        };
        drop(signing_in);
        assert!(!is_signed_in(child));
        let is_there = Command::new("kill")
            .args(["-0", pid.trim()])
            .stderr(Stdio::null())
            .status();
        assert!(!is_there.unwrap().success());
    }
}
