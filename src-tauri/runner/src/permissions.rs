//! Whose permissions macOS asks for, for what this process does. A process has
//! those of the app that started it, unless that one lets go of it first, as
//! Chromium and Firefox do for what is not theirs. Nothing public does that, so
//! it is looked up, and without it no Bot starts.

use std::path::Path;

pub use platform::{Permissions, executable};

/// Whether the app of this process, as in
/// `Hako Bots.app/Contents/MacOS/hako-bots`, is in another one: macOS takes it
/// for that one, whoever let go of it. When nobody knows, it is.
pub fn inside_an_app() -> bool {
    executable().is_none_or(|path| path.ancestors().skip(4).any(is_app))
}

fn is_app(folder: &Path) -> bool {
    folder.join("Contents/Info.plist").exists()
}

#[cfg(target_os = "macos")]
mod platform {
    use std::ffi::{CStr, CString, OsStr, c_int, c_void};
    use std::mem::{self, MaybeUninit};
    use std::os::unix::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::ptr;

    use libc::{pid_t, posix_spawnattr_t};

    type LetGo = unsafe extern "C" fn(*mut posix_spawnattr_t, c_int) -> c_int;
    type ResponsibleFor = unsafe extern "C" fn(pid_t) -> pid_t;

    pub struct Permissions {
        let_go: LetGo,
        responsible_for: ResponsibleFor,
    }

    impl Permissions {
        pub fn of_macos() -> Option<Permissions> {
            // SAFETY: the name ends with a zero, as every CStr does.
            Permissions::found_by(|name| unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) })
        }

        fn found_by(find: impl Fn(&CStr) -> *mut c_void) -> Option<Permissions> {
            let let_go = find(c"responsibility_spawnattrs_setdisclaim");
            let responsible_for = find(c"responsibility_get_pid_responsible_for_pid");
            if let_go.is_null() || responsible_for.is_null() {
                return None;
            }
            // SAFETY: both were found under their names, and are declared as
            // others declare them: the first as LLDB (Host.mm), the second as
            // Chromium (process_info_mac.mm).
            Some(unsafe {
                Permissions {
                    let_go: mem::transmute::<*mut c_void, LetGo>(let_go),
                    responsible_for: mem::transmute::<*mut c_void, ResponsibleFor>(responsible_for),
                }
            })
        }

        /// Has this process become `executable`, without the permissions it has.
        /// Its ID and its pipes stay. When this returns, it did not.
        pub fn become_without(&self, executable: &Path) {
            let Ok(path) = CString::new(executable.as_os_str().as_bytes()) else {
                return;
            };
            let arguments = [path.as_ptr().cast_mut(), ptr::null_mut()];
            let mut attributes = MaybeUninit::uninit();
            // SAFETY: the attributes are made before they are used, and the path
            // and the arguments, which end with a null, outlive the call. The
            // environment is that of this process, which no other thread changes.
            unsafe {
                if libc::posix_spawnattr_init(attributes.as_mut_ptr()) != 0 {
                    return;
                }
                if libc::posix_spawnattr_setflags(
                    attributes.as_mut_ptr(),
                    libc::POSIX_SPAWN_SETEXEC as libc::c_short,
                ) == 0
                    && (self.let_go)(attributes.as_mut_ptr(), 1) == 0
                {
                    libc::posix_spawn(
                        ptr::null_mut(),
                        path.as_ptr(),
                        ptr::null(),
                        attributes.as_ptr(),
                        arguments.as_ptr(),
                        *libc::_NSGetEnviron(),
                    );
                }
                libc::posix_spawnattr_destroy(attributes.as_mut_ptr());
            }
        }

        /// Whether macOS asks for the permissions of this process itself.
        pub fn are_its_own(&self) -> bool {
            // SAFETY: neither reads memory of this process.
            unsafe {
                let this = libc::getpid();
                (self.responsible_for)(this) == this
            }
        }
    }

    /// Where the file is that this process runs, without links. `current_exe`
    /// has the path it was started with, which can be changed since.
    pub fn executable() -> Option<PathBuf> {
        let mut path = [0_u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        // SAFETY: the buffer is as large as it says.
        let length = unsafe {
            libc::proc_pidpath(libc::getpid(), path.as_mut_ptr().cast(), path.len() as u32)
        };
        let length = usize::try_from(length).ok().filter(|length| *length > 0)?;
        Some(PathBuf::from(OsStr::from_bytes(&path[..length])))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn does_without_nothing_that_macos_lacks() {
            let some = ptr::dangling_mut();
            for missing in ["setdisclaim", "for_pid"] {
                assert!(
                    Permissions::found_by(|name| {
                        if name.to_str().unwrap().ends_with(missing) {
                            ptr::null_mut()
                        } else {
                            some
                        }
                    })
                    .is_none(),
                    "{missing}"
                );
            }
            assert!(Permissions::of_macos().is_some());
        }
    }
}

/// Linux has no such permissions.
#[cfg(not(target_os = "macos"))]
mod platform {
    use std::os::unix::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    pub struct Permissions;

    impl Permissions {
        pub fn of_macos() -> Option<Permissions> {
            Some(Permissions)
        }

        pub fn become_without(&self, executable: &Path) {
            let _ = Command::new(executable).exec();
        }

        pub fn are_its_own(&self) -> bool {
            true
        }
    }

    pub fn executable() -> Option<PathBuf> {
        std::env::current_exe().ok()
    }
}
