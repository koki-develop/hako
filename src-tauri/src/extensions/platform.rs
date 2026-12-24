//! What only the system can do for the scripts of extensions: starting one without the
//! permissions of Hako, waiting for one, and ending one with all it started.

use std::io;

use libc::{id_t, pid_t};

#[cfg(all(test, target_os = "macos"))]
pub use imp::answers_for;
pub use imp::become_script;

/// Why a process did not become a script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stays {
    /// The script may not be started, or its first line names nothing that can run it.
    NotStarted,
    /// This macOS has no way to let go of the permissions of Hako.
    CannotLetGo,
}

/// Waits until the process has ended, and leaves it there: until someone asks how it
/// ended, no other process gets its number.
pub fn wait_for_end(process: pid_t) {
    loop {
        // SAFETY: it only writes to `ended`, which is there until it is done.
        let result = unsafe {
            let mut ended = std::mem::zeroed();
            libc::waitid(
                libc::P_PID,
                process as id_t,
                &mut ended,
                libc::WEXITED | libc::WNOWAIT,
            )
        };
        if result == 0 || io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            return;
        }
    }
}

/// Ends every process of the group, if there is any.
pub fn end_group(group: pid_t) {
    // SAFETY: it reads no memory of this process.
    unsafe { libc::killpg(group, libc::SIGKILL) };
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::{CString, OsStr, OsString, c_int};
    use std::mem::{self, MaybeUninit};
    use std::os::unix::ffi::OsStrExt;
    use std::ptr;

    use libc::posix_spawnattr_t;

    use super::Stays;

    type LetGo = unsafe extern "C" fn(*mut posix_spawnattr_t, c_int) -> c_int;

    /// What has a process answer for itself when macOS asks who has a permission. A
    /// process has those of the app that started it, unless that one lets go of it, as
    /// Chromium and Firefox do for what is not theirs. Nothing public does that, so it is
    /// looked up, and without it no script starts. It is declared as LLDB does (Host.mm).
    fn let_go() -> Option<LetGo> {
        // SAFETY: the name ends with a zero, and what is found under it is declared as above.
        unsafe {
            let found = libc::dlsym(
                libc::RTLD_DEFAULT,
                c"responsibility_spawnattrs_setdisclaim".as_ptr(),
            );
            (!found.is_null()).then(|| mem::transmute::<*mut libc::c_void, LetGo>(found))
        }
    }

    /// Has this process become the script, without the permissions of Hako. Its number, its
    /// folder and what it writes to stay. When this returns, it did not, and says why.
    pub fn become_script(script: &OsStr, arguments: &[OsString]) -> Stays {
        let texts: Result<Vec<_>, _> = std::iter::once(script)
            .chain(arguments.iter().map(OsString::as_os_str))
            .map(|text| CString::new(text.as_bytes()))
            .collect();
        let Some(let_go) = let_go() else {
            return Stays::CannotLetGo;
        };
        let Ok(texts) = texts else {
            return Stays::NotStarted;
        };
        let arguments: Vec<_> = texts
            .iter()
            .map(|text| text.as_ptr().cast_mut())
            .chain([ptr::null_mut()])
            .collect();
        let flags = libc::POSIX_SPAWN_SETEXEC | libc::POSIX_SPAWN_SETSIGDEF;
        let mut attributes = MaybeUninit::uninit();
        let mut signals = MaybeUninit::uninit();
        // SAFETY: the attributes and the signals are made before they are used, and the
        // texts and their list, which ends with a null, outlive the call. The environment is
        // that of this process, which no other thread changes.
        unsafe {
            if libc::posix_spawnattr_init(attributes.as_mut_ptr()) != 0 {
                return Stays::NotStarted;
            }
            // Rust has a process ignore it, and what it becomes would too: `yes | head`
            // would say that the pipe is broken.
            libc::sigemptyset(signals.as_mut_ptr());
            libc::sigaddset(signals.as_mut_ptr(), libc::SIGPIPE);
            if libc::posix_spawnattr_setsigdefault(attributes.as_mut_ptr(), signals.as_ptr()) == 0
                && libc::posix_spawnattr_setflags(attributes.as_mut_ptr(), flags as libc::c_short)
                    == 0
            {
                if let_go(attributes.as_mut_ptr(), 1) != 0 {
                    return Stays::CannotLetGo;
                }
                libc::posix_spawn(
                    ptr::null_mut(),
                    arguments[0],
                    ptr::null(),
                    attributes.as_ptr(),
                    arguments.as_ptr(),
                    *libc::_NSGetEnviron(),
                );
            }
        }
        Stays::NotStarted
    }

    /// The process whose permissions this one has. It is declared as Chromium does
    /// (process_info_mac.mm).
    #[cfg(test)]
    pub fn answers_for(process: libc::pid_t) -> Option<libc::pid_t> {
        type ResponsibleFor = unsafe extern "C" fn(libc::pid_t) -> libc::pid_t;
        // SAFETY: as above, and it reads no memory of this process.
        unsafe {
            let found = libc::dlsym(
                libc::RTLD_DEFAULT,
                c"responsibility_get_pid_responsible_for_pid".as_ptr(),
            );
            (!found.is_null())
                .then(|| mem::transmute::<*mut libc::c_void, ResponsibleFor>(found)(process))
        }
    }
}

/// Linux has no such permissions.
#[cfg(not(target_os = "macos"))]
mod imp {
    use std::ffi::{OsStr, OsString};
    use std::os::unix::process::CommandExt;
    use std::process::Command;

    use super::Stays;

    pub fn become_script(script: &OsStr, arguments: &[OsString]) -> Stays {
        let _ = Command::new(script).args(arguments).exec();
        Stays::NotStarted
    }
}
