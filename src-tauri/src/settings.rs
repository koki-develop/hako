//! A prototype, not for merge (DEV-344).

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, WebviewWindow, WebviewWindowBuilder};

use crate::items::{Item, Listed, Outcome, Source};
use crate::{autostart, launcher};

pub const WINDOW_LABEL: &str = "settings";

pub fn open(app: &AppHandle) {
    let handle = app.clone();
    let asked = app.run_on_main_thread(move || {
        launcher::hide_window(&handle);
        if let Err(error) = try_open(&handle) {
            log::error!("failed to open the settings: {error}");
        }
    });
    if let Err(error) = asked {
        log::error!("failed to open the settings: {error}");
    }
}

fn try_open(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(WINDOW_LABEL) {
        if window.is_visible()? {
            window.set_focus()?;
        }
        return Ok(());
    }
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == WINDOW_LABEL)
        .expect("tauri.conf.json declares the settings window");
    WebviewWindowBuilder::from_config(app, config)?.build()?;
    log::info!("made the settings window");
    Ok(())
}

#[tauri::command]
pub fn settings_ready(window: WebviewWindow) {
    log::info!("the settings page is ready");
    if let Err(error) = window.show().and_then(|()| window.set_focus()) {
        log::error!("failed to show the settings: {error}");
    }
    #[cfg(target_os = "macos")]
    snapshot(&window);
}

/// What WebKit draws of the page, on its own: the runners of macOS 27 leave
/// the page out of pictures of the screen.
#[cfg(target_os = "macos")]
pub fn snapshot(window: &WebviewWindow) {
    let handle = window.clone();
    std::thread::spawn(move || {
        for i in 0..200 {
            std::thread::sleep(std::time::Duration::from_secs(2));
            if handle
                .with_webview(move |view| snap(view.inner(), i))
                .is_err()
            {
                return;
            }
        }
    });
}

#[cfg(target_os = "macos")]
fn snap(view: *mut std::ffi::c_void, _i: i32) {
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
    use objc2_foundation::{NSDictionary, ns_string};
    let done = block2::RcBlock::new(|image: *mut NSImage, _error: *mut AnyObject| {
        let Some(image) = (unsafe { image.as_ref() }) else {
            return;
        };
        let Some(tiff) = image.TIFFRepresentation() else {
            return;
        };
        let Some(rep) = NSBitmapImageRep::imageRepWithData(&tiff) else {
            return;
        };
        let png: Option<Retained<objc2_foundation::NSData>> = unsafe {
            rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
        };
        if let Some(png) = png {
            png.writeToFile_atomically(ns_string!("/tmp/hako-settings-page.png"), true);
        }
    });
    let view = view.cast::<AnyObject>();
    unsafe {
        let _: () = msg_send![view, takeSnapshotWithConfiguration: std::ptr::null::<AnyObject>(), completionHandler: &*done];
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    launch_at_login: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    launch_at_login: Option<bool>,
}

#[tauri::command]
pub fn read_settings(app: AppHandle) -> Result<Settings, String> {
    Ok(Settings {
        launch_at_login: autostart::is_enabled(&app).map_err(|error| error.to_string())?,
    })
}

#[tauri::command]
pub fn change_settings(app: AppHandle, change: Change) -> Result<Settings, String> {
    if let Some(on) = change.launch_at_login {
        autostart::set_enabled(&app, on).map_err(|error| error.to_string())?;
        log::info!("set Hako to start at login: {on}");
    }
    read_settings(app)
}

#[tauri::command]
pub fn open_repository() {
    log::info!("PROBE open the repository");
}

pub struct Commands(Arc<[Item]>);

impl Commands {
    pub fn new() -> Commands {
        Commands(Arc::new([Item::new(
            "command",
            "settings",
            "Hako の設定".to_owned(),
            &["Hako Settings".to_owned()],
            "/settings.svg".to_owned(),
        )]))
    }
}

impl Source for Commands {
    fn kind(&self) -> &'static str {
        "command"
    }
    fn listed(&self) -> Listed {
        Listed::complete(Arc::clone(&self.0))
    }
    fn run(&self, app: &AppHandle, _key: &str) -> Outcome {
        open(app);
        Outcome::now(Ok(()))
    }
}
