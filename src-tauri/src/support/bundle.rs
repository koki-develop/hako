//! The app Hako runs from, which `tauri dev` does without.

use std::path::{Path, PathBuf};

/// The app this Hako runs from.
pub fn path() -> Result<PathBuf, String> {
    let executable = std::env::current_exe()
        .map_err(|error| format!("could not find where Hako runs from: {error}"))?;
    of(&executable)
        .map(Path::to_path_buf)
        .ok_or_else(|| "Hako does not run from an app".to_owned())
}

/// Where the file `name` that comes with Hako is. Tauri does not tell for a Hako that
/// was started through a link.
#[cfg(target_os = "macos")]
pub fn resource(name: &str) -> Option<PathBuf> {
    crate::support::icon::with_pool(|| {
        let folder = objc2_foundation::NSBundle::mainBundle().resourcePath()?;
        Some(Path::new(&folder.to_string()).join(name))
    })
}

#[cfg(not(target_os = "macos"))]
pub fn resource(_name: &str) -> Option<PathBuf> {
    None
}

/// The app an executable is in: `Hako.app/Contents/MacOS/hako`.
fn of(executable: &Path) -> Option<&Path> {
    let contents = executable.parent()?.parent()?;
    let bundle = contents.parent()?;
    (contents.ends_with("Contents") && bundle.extension()? == "app").then_some(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_hako_in_an_app_runs_from_one() {
        assert_eq!(
            of(Path::new("/Applications/Hako.app/Contents/MacOS/hako")),
            Some(Path::new("/Applications/Hako.app"))
        );
        assert_eq!(of(Path::new("/src/hako/src-tauri/target/debug/hako")), None);
    }
}
