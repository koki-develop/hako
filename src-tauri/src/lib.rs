mod apps;
mod autostart;
mod hotkey;
mod launcher;
mod menu;
mod placement;
mod search;
mod tray;

pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(autostart::plugin())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .menu(menu::build)
        .manage(apps::Catalog::default())
        .register_asynchronous_uri_scheme_protocol(apps::ICON_SCHEME, apps::serve_icon)
        .invoke_handler(tauri::generate_handler![
            launcher::hide_launcher,
            launcher::resize_launcher,
            apps::search_apps,
            apps::open_app,
        ])
        .on_window_event(launcher::on_window_event)
        .setup(|app| {
            let app = app.handle();
            // Without the hotkey Hako still opens from the Finder or Spotlight.
            if let Err(error) = hotkey::register(app) {
                eprintln!("failed to register the global hotkey: {error}");
            }
            tray::build(app)?;
            apps::rebuild(app);
            if !autostart::launched_at_login(std::env::args()) {
                launcher::show(app);
            }
            Ok(())
        });
    // A start at login must not take the keyboard from whatever is in front.
    #[cfg(target_os = "macos")]
    let builder = builder.activate_ignoring_other_apps(false);

    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut app = builder
        .build(tauri::generate_context!())
        .expect("error while building tauri application");
    // No Dock icon. Info.plist says the same for the bundled app; this covers
    // running the bare executable, as `tauri dev` does.
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);

    // Opening Hako while it is already running shows the launcher.
    #[cfg(target_os = "macos")]
    app.run(|app, event| {
        if let tauri::RunEvent::Reopen { .. } = event {
            launcher::show(app);
        }
    });
    #[cfg(not(target_os = "macos"))]
    app.run(|_, _| {});
}
