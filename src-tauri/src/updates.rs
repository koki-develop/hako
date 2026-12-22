//! PROBE, not for merge.
#![allow(deprecated)]
use std::sync::Mutex;
use std::time::Duration;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIcon;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_updater::{Update, UpdaterExt};

pub struct Shown {
    pub tray: TrayIcon,
    pub menu: Menu<Wry>,
    pub item: MenuItem<Wry>,
    pub update: Mutex<Option<Update>>,
}

pub fn start(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        look(&app, false).await;
    });
}

pub fn manual(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        look(&app, true).await;
    });
}

async fn look(app: &AppHandle, manual: bool) {
    let result = async {
        app.updater_builder()
            .timeout(Duration::from_secs(30))
            .configure_client(|client| {
                client
                    .connect_timeout(Duration::from_secs(10))
                    .read_timeout(Duration::from_secs(10))
            })
            .build()?
            .check()
            .await
    }
    .await;
    match result {
        Ok(Some(update)) => {
            log::info!("PROBE found {}", update.version);
            let shown = app.state::<Shown>();
            let words = format!("アップデート（v{}）", update.version);
            let _ = shown.item.set_text(&words);
            let _ = shown.menu.insert(&shown.item, 0);
            *shown.update.lock().unwrap() = Some(update);
            let icon = match std::env::var("HAKO_PROBE_MARK").as_deref() {
                Ok("2") => (tauri::include_image!("./icons/tray-2.png"), true),
                Ok("3") => (tauri::include_image!("./icons/tray-3.png"), false),
                _ => (tauri::include_image!("./icons/tray-1.png"), true),
            };
            let set = if icon.1 {
                shown.tray.set_icon_templated(Some(icon.0))
            } else {
                shown
                    .tray
                    .set_icon(Some(icon.0))
                    .and_then(|()| shown.tray.set_icon_as_template(false))
            };
            log::info!("PROBE marked: {set:?}");
        }
        Ok(None) => {
            log::info!("PROBE nothing newer");
            if manual {
                alert(
                    "Hako は最新です",
                    &format!("バージョン {} を使っています。", app.package_info().version),
                    None,
                );
            }
        }
        Err(error) => {
            log::error!("PROBE could not look: {error}");
            if manual {
                alert(
                    "アップデートを確認できませんでした",
                    "インターネットにつながっているか確かめて、もう一度試してください。",
                    None,
                );
            }
        }
    }
}

pub fn install(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let update = app.state::<Shown>().update.lock().unwrap().clone();
        let Some(update) = update else { return };
        let began = std::time::Instant::now();
        match update.download_and_install(|_, _| {}, || {}).await {
            Ok(()) => {
                log::info!("PROBE installed in {:?}", began.elapsed());
                let exe = std::env::current_exe().unwrap();
                let bundle = exe.ancestors().nth(3).unwrap();
                let opened = std::process::Command::new("/usr/bin/open")
                    .args(["-n", "-g"])
                    .arg(bundle)
                    .args(["--args", "--updated"])
                    .output();
                log::info!("PROBE opened the new one: {opened:?}");
                if opened.is_ok_and(|output| output.status.success()) {
                    app.exit(0);
                }
            }
            Err(error) => {
                log::error!(
                    "PROBE could not install after {:?}: {error}",
                    began.elapsed()
                );
                alert(
                    "アップデートできませんでした",
                    "Hako は今のバージョンのまま使えます。",
                    None,
                );
            }
        }
    });
}

#[cfg(target_os = "macos")]
fn alert(header: &str, message: &str, other: Option<&str>) {
    use objc2_core_foundation::{CFString, CFURL, CFUserNotification};
    let (header, message) = (header.to_owned(), message.to_owned());
    let other = other.map(str::to_owned);
    std::thread::spawn(move || {
        let icon = std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.parent()?.join("Resources/icon.icns")))
            .and_then(CFURL::from_file_path);
        let mut response = 0;
        // SAFETY: probe.
        let status = unsafe {
            CFUserNotification::display_alert(
                0.0,
                3,
                icon.as_deref(),
                None,
                None,
                Some(&CFString::from_str(&header)),
                Some(&CFString::from_str(&message)),
                Some(&CFString::from_static_str("OK")),
                other.map(|words| CFString::from_str(&words)).as_deref(),
                None,
                &mut response,
            )
        };
        log::info!("PROBE alert: {status} {response}");
    });
}

#[cfg(not(target_os = "macos"))]
fn alert(_: &str, _: &str, _: Option<&str>) {}
