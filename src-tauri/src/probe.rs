//! A probe, not for merge.
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

pub fn start(app: &AppHandle) {
    let shortcut = Shortcut::new(Some(Modifiers::ALT | Modifiers::SHIFT), Code::KeyO);
    let asked = app
        .global_shortcut()
        .on_shortcut(shortcut, |app, _shortcut, event| {
            if let ShortcutState::Pressed = event.state {
                open(app);
            }
        });
    log::info!("PROBE hotkey: {asked:?}");
}

fn open(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("other") {
        log::info!("PROBE focus: {:?}", window.set_focus());
        return;
    }
    let built = WebviewWindowBuilder::new(app, "other", WebviewUrl::App("probe.html".into()))
        .title("Other")
        .inner_size(420.0, 200.0)
        .position(40.0, 430.0)
        .build();
    match built {
        Ok(window) => log::info!("PROBE opened, focus {:?}", window.set_focus()),
        Err(error) => log::error!("PROBE open failed: {error}"),
    }
}
