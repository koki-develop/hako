mod apps;
mod autostart;
mod hotkey;
mod items;
mod launcher;
mod logging;
mod menu;
mod placement;
mod search;
mod tray;

/// The commit Hako was built from, shortened, as CI passes it in
/// `HAKO_COMMIT`. A build made elsewhere says "local".
fn commit() -> &'static str {
    match option_env!("HAKO_COMMIT") {
        Some(commit) if !commit.is_empty() => commit.get(..7).unwrap_or(commit),
        _ => "local",
    }
}

pub fn run() {
    // Every source of the launcher's items is registered here.
    let apps = apps::Apps::default();
    let icons = apps.clone();
    let icon_style = apps.clone();
    let builder = tauri::Builder::default()
        .plugin(autostart::plugin())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .menu(menu::build)
        .manage(items::Items::new(vec![Box::new(apps)]))
        .register_asynchronous_uri_scheme_protocol(
            apps::ICON_SCHEME,
            move |_context, request, responder| icons.serve_icon(request, responder),
        )
        .invoke_handler(tauri::generate_handler![
            launcher::hide_launcher,
            launcher::resize_launcher,
            items::search_items,
            items::run_item,
            logging::record_page_error,
        ])
        .on_window_event(launcher::on_window_event)
        .setup(move |app| {
            let app = app.handle();
            // First, so that what follows is recorded.
            logging::start(app);
            let at_login = autostart::launched_at_login(std::env::args());
            log::info!(
                "Hako {} started (commit {}, at login: {at_login})",
                app.package_info().version,
                commit(),
            );
            // Without the hotkey Hako still opens from the Finder or Spotlight.
            match hotkey::register(app) {
                Ok(()) => log::info!("registered the global hotkeys"),
                Err(error) => log::error!("failed to register the global hotkeys: {error}"),
            }
            tray::build(app)?;
            icon_style.watch_icon_style(app);
            items::refresh(app);
            if !at_login {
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
