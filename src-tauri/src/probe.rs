//! PROBE, not for merge: has the windows made out of sight show when a check asks, and says
//! in the record how long after that they did.

use std::path::Path;
use std::time::{Duration, SystemTime};

use tauri::webview::{PageLoadEvent, PageLoadPayload};
use tauri::{AppHandle, Manager, Webview};

use crate::base::{launcher, permissions, toast, windows};
use crate::features::clipboard::over;

const COMMANDS: [&str; 9] = [
    "launcher", "over", "hide", "toast", "steps", "close", "made", "beside", "copied",
];

fn path(command: &str) -> String {
    format!("/tmp/hako-probe-{command}")
}

pub fn keeps() -> bool {
    Path::new("/tmp/hako-probe-keep").exists()
}

/// Since the check asked for it.
pub fn say(command: &str, what: &str) {
    let asked = std::fs::metadata(path(command)).and_then(|file| file.modified());
    let ms = asked
        .ok()
        .and_then(|asked| SystemTime::now().duration_since(asked).ok())
        .map(|since| since.as_millis());
    log::info!("PROBE {command} {what} {ms:?}");
}

pub fn keep(app: &AppHandle, label: &str) {
    if keeps()
        && let Some(window) = app.get_webview_window(label)
        && let Err(error) = windows::keep_running(window.as_ref())
    {
        log::error!("PROBE failed to keep {label}: {error}");
    }
}

pub fn let_go(app: &AppHandle, label: &str) {
    if keeps()
        && let Some(window) = app.get_webview_window(label)
        && let Err(error) = windows::let_go(&window)
    {
        log::error!("PROBE failed to let {label} go: {error}");
    }
}

pub fn on_page_load(webview: &Webview, payload: &PageLoadPayload) {
    let label = webview.label();
    if !["over", "toast", "steps"].contains(&label) {
        return;
    }
    log::info!("PROBE page {label} {:?}", payload.event());
    if keeps()
        && matches!(payload.event(), PageLoadEvent::Started)
        && let Err(error) = windows::keep_running(webview)
    {
        log::error!("PROBE failed to keep {label}: {error}");
    }
}

pub fn listen(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut done = std::collections::HashMap::new();
        loop {
            std::thread::sleep(Duration::from_millis(20));
            for command in COMMANDS {
                let asked = std::fs::metadata(path(command)).and_then(|file| file.modified());
                let Ok(asked) = asked else { continue };
                if done.insert(command, asked) == Some(asked) {
                    continue;
                }
                let here = app.clone();
                let _ = app.run_on_main_thread(move || {
                    say(command, "asked");
                    match command {
                        "launcher" => launcher::show(&here, launcher::Screen::Items),
                        "over" => {
                            keep(&here, "over");
                            over::open(&here);
                        }
                        "hide" => launcher::hide(&here),
                        "toast" => {
                            keep(&here, "toast");
                            toast::copied(&here);
                        }
                        "copied" => {
                            launcher::hide(&here);
                            toast::copied(&here);
                        }
                        "close" => permissions::steps::stop_waiting(&here),
                        "made" => permissions::steps::probe(&here, false),
                        "beside" => permissions::steps::probe_beside(&here),
                        _ => permissions::steps::probe(&here, true),
                    }
                });
            }
        }
    });
}
