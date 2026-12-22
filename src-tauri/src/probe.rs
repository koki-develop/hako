//! A probe, not for merge.
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, Window, WindowEvent};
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
    #[cfg(target_os = "macos")]
    if std::env::var("HAKO_PROBE_POLICY").as_deref() != Ok("after") {
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    }
    let built = WebviewWindowBuilder::new(app, "other", WebviewUrl::App("probe.html".into()))
        .title("Other")
        .inner_size(500.0, 400.0)
        .position(200.0, 300.0)
        .build();
    match built {
        Ok(window) => log::info!("PROBE opened, focus {:?}", window.set_focus()),
        Err(error) => log::error!("PROBE open failed: {error}"),
    }
    #[cfg(target_os = "macos")]
    if std::env::var("HAKO_PROBE_POLICY").as_deref() == Ok("after") {
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    }
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let app = window.app_handle();
    match event {
        WindowEvent::Focused(focused) => log::info!("PROBE {} focused {focused}", window.label()),
        WindowEvent::CloseRequested { .. } => log::info!("PROBE {} close asked", window.label()),
        WindowEvent::Destroyed => {
            log::info!(
                "PROBE {} destroyed, left: {:?}",
                window.label(),
                app.webview_windows().keys().collect::<Vec<_>>()
            );
            #[cfg(target_os = "macos")]
            {
                if std::env::var("HAKO_PROBE_CLOSE").as_deref() == Ok("hide") {
                    let _ = app.hide();
                }
                let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            }
        }
        _ => {}
    }
}
