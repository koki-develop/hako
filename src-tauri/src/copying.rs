//! Copying from the launcher what Hako itself made, such as the answer to a
//! calculation.

mod platform;

use tauri::AppHandle;

use crate::launcher;

/// Copies the answer and hides the launcher, which gives the keyboard back to the
/// app to paste it in. The page passes the answer it shows: the text typed may
/// have another by now. What is copied is never recorded. The launcher stays when
/// macOS did not take it.
#[tauri::command]
pub fn copy_answer(app: AppHandle, answer: String) -> Result<(), String> {
    platform::copy(&answer)
        .inspect_err(|error| log::error!("failed to copy an answer: {error}"))?;
    launcher::hide(&app);
    Ok(())
}
