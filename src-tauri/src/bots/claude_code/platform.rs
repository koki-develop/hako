//! What only macOS can do for the Claude Code of Hako: checking who signed it,
//! and saying what runs on this Mac.

pub use imp::{check_signature, running};

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::ptr::{self, NonNull};

    use objc2_core_foundation::{CFRetained, CFString, CFURL, Type};
    use objc2_security::{
        SecCSFlags, SecCopyErrorMessageString, SecRequirement, SecStaticCode, errSecSuccess,
        kSecCSCheckAllArchitectures, kSecCSStrictValidate,
    };

    /// Checks that `file` is as it was signed, and that `requirement` is true of
    /// its signature.
    pub fn check_signature(file: &Path, requirement: &str) -> Result<(), String> {
        let url = CFURL::from_file_path(file)
            .ok_or_else(|| format!("{} is no path to a file", file.display()))?;
        // SAFETY: `made` is written before the call returns.
        let code: CFRetained<SecStaticCode> = made_by(|made| unsafe {
            SecStaticCode::create_with_path(&url, SecCSFlags::DefaultFlags, made.cast())
        })
        .map_err(|error| format!("could not read the signature: {error}"))?;
        // SAFETY: as above.
        let requirement: CFRetained<SecRequirement> = made_by(|made| unsafe {
            SecRequirement::create_with_string(
                &CFString::from_str(requirement),
                SecCSFlags::DefaultFlags,
                made,
            )
        })
        .map_err(|error| format!("could not read the requirement: {error}"))?;
        // The file whole, and not only the part that this Mac would run.
        let flags = SecCSFlags(kSecCSStrictValidate | kSecCSCheckAllArchitectures);
        // SAFETY: both objects are alive.
        succeeded(unsafe { code.check_validity(flags, Some(&requirement)) })
    }

    /// The object that `make` puts where it is told, which the caller releases.
    fn made_by<T: Type>(
        make: impl FnOnce(NonNull<*mut T>) -> i32,
    ) -> Result<CFRetained<T>, String> {
        let mut made: *mut T = ptr::null_mut();
        succeeded(make(NonNull::from(&mut made)))?;
        let made = NonNull::new(made).ok_or_else(|| "macOS made nothing".to_owned())?;
        // SAFETY: functions with Create in their name give an object that the
        // caller releases.
        Ok(unsafe { CFRetained::from_raw(made) })
    }

    fn succeeded(status: i32) -> Result<(), String> {
        if status == errSecSuccess {
            return Ok(());
        }
        // SAFETY: the second argument is reserved and has to be null.
        let message = unsafe { SecCopyErrorMessageString(status, ptr::null_mut()) }
            .map_or_else(String::new, |message| format!("{message} "));
        Err(format!("{message}({status})"))
    }

    /// The executable of each process, without symbolic links in its path. One
    /// that ends meanwhile, or that macOS says nothing of, is left out.
    pub fn running() -> Result<Vec<PathBuf>, String> {
        Ok(processes()?.into_iter().filter_map(executable_of).collect())
    }

    fn processes() -> Result<Vec<libc::pid_t>, String> {
        let mut ids: Vec<libc::pid_t> = vec![0; 2048];
        loop {
            let size = i32::try_from(size_of_val(ids.as_slice()))
                .map_err(|_| "there are too many processes".to_owned())?;
            // SAFETY: the buffer is as large as it says.
            let count = unsafe { libc::proc_listallpids(ids.as_mut_ptr().cast(), size) };
            let count = usize::try_from(count).unwrap_or(0);
            if count == 0 {
                return Err(format!(
                    "could not list the processes: {}",
                    std::io::Error::last_os_error()
                ));
            }
            // A buffer that is full may have left some out.
            if count < ids.len() {
                ids.truncate(count);
                return Ok(ids);
            }
            ids.resize(ids.len() * 2, 0);
        }
    }

    fn executable_of(process: libc::pid_t) -> Option<PathBuf> {
        let mut path = [0_u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        // SAFETY: the buffer is as large as it says.
        let length =
            unsafe { libc::proc_pidpath(process, path.as_mut_ptr().cast(), path.len() as u32) };
        let length = usize::try_from(length).ok().filter(|length| *length > 0)?;
        Some(PathBuf::from(OsStr::from_bytes(&path[..length])))
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use std::path::{Path, PathBuf};

    pub fn check_signature(_file: &Path, _requirement: &str) -> Result<(), String> {
        Err("only macOS checks who signed a file".to_owned())
    }

    pub fn running() -> Result<Vec<PathBuf>, String> {
        Err("only macOS says what runs".to_owned())
    }
}
