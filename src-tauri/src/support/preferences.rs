//! The settings Hako keeps itself, each as JSON under its name in
//! `~/Library/Preferences/me.koki.hako.plist`. macOS writes that file, and says
//! nothing when it cannot.

mod platform;

use serde::Serialize;
use serde::de::DeserializeOwned;

/// The setting, or nothing when the user never chose one.
pub fn read<T: DeserializeOwned>(name: &str) -> Option<T> {
    serde_json::from_str(&platform::read(name)?)
        .inspect_err(|error| log::error!("failed to read the setting {name}: {error}"))
        .ok()
}

pub fn write<T: Serialize>(name: &str, value: &T) -> Result<(), String> {
    let text = serde_json::to_string(value).map_err(|error| error.to_string())?;
    platform::write(name, &text);
    Ok(())
}
