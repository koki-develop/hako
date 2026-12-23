mod apps;
mod autostart;
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "nothing starts the clipboard history yet (DEV-420)"
    )
)]
mod clipboard;
mod commands;
mod displays;
mod hotkey;
mod icon;
mod items;
mod launcher;
mod logging;
mod menu;
mod placement;
mod preferences;
mod search;
mod settings;
mod store;
#[cfg(test)]
mod testing;
mod tray;
mod updates;
mod usage;
mod windows;

use std::sync::Arc;

use tauri::{AppHandle, Manager};

/// The commit Hako was built from, shortened, as CI passes it in
/// `HAKO_COMMIT`. A build made elsewhere says "local".
fn commit() -> &'static str {
    match option_env!("HAKO_COMMIT") {
        Some(commit) if !commit.is_empty() => commit.get(..7).unwrap_or(commit),
        _ => "local",
    }
}

/// Opens the database in Hako's data folder and has `usage` keep what was
/// used there. Without it, Hako remembers what was used until it quits.
fn remember(app: &AppHandle, usage: &usage::Usage) {
    let opened = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("could not find Hako's data folder: {error}"))
        .and_then(|folder| {
            store::Store::open(&folder.join(store::FILE_NAME), |store| {
                usage.attach(store, usage::now())
            })
        });
    match opened {
        Ok(()) => {
            log::info!("opened the database");
            items::changed(app);
        }
        Err(error) => log::error!("failed to open the database: {error}"),
    }
}

pub fn run() {
    // Before anything of an app: this process is there to read the clipboard, or
    // to convert an image from it, or to look for files.
    if clipboard::read_if_asked(std::env::args())
        || clipboard::convert_if_asked(std::env::args())
        || clipboard::find_if_asked(std::env::args())
    {
        return;
    }
    // Every source of the launcher's items is registered here.
    let apps = apps::Apps::default();
    let icons = apps.clone();
    let icon_style = apps.clone();
    // What was used is remembered in memory from the start, and kept once the
    // database is open, in setup.
    let usage = Arc::new(usage::Usage::default());
    let remembered = Arc::clone(&usage);
    let builder = tauri::Builder::default()
        .plugin(updates::plugin())
        .menu(menu::build)
        .manage(items::Items::new(
            vec![Box::new(apps), Box::new(commands::Commands::new())],
            usage,
        ))
        .manage(clipboard::screen::State::default())
        .manage(hotkey::State::new())
        .manage(launcher::State::new())
        .manage(settings::window::State::default())
        .manage(windows::State::default())
        .register_asynchronous_uri_scheme_protocol(
            apps::ICON_SCHEME,
            move |_context, request, responder| icons.serve_icon(request, responder),
        )
        .register_asynchronous_uri_scheme_protocol(
            clipboard::PICTURE_SCHEME,
            |context, request, responder| {
                clipboard::screen::serve_picture(context.app_handle(), &request, responder);
            },
        )
        .invoke_handler(tauri::generate_handler![
            launcher::hide_launcher,
            launcher::resize_launcher,
            launcher::launcher_ready,
            launcher::launcher_drawn,
            launcher::launcher_turned,
            clipboard::screen::first_clips,
            clipboard::screen::search_clips,
            clipboard::screen::read_clip,
            clipboard::screen::find_files,
            clipboard::screen::delete_clip,
            clipboard::screen::delete_all_clips,
            items::search_items,
            items::run_item,
            logging::record_page_error,
            settings::window::settings_ready,
            settings::read_settings,
            settings::change_settings,
            settings::open_repository,
            hotkey::choose_hotkey,
            hotkey::stop_choosing_hotkey,
        ])
        .on_menu_event(menu::on_event)
        .on_window_event(|window, event| {
            hotkey::on_window_event(window, event);
            launcher::on_window_event(window, event);
            settings::window::on_window_event(window, event);
            windows::on_window_event(window, event);
        })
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
            let after_update = updates::started_by_update(std::env::args());
            if after_update {
                log::info!("took the place of an older Hako");
            }
            autostart::start(app);
            // Without the hotkey Hako still opens from the Finder or Spotlight.
            match hotkey::start(app) {
                Ok(()) => log::info!("registered the global hotkeys"),
                Err(error) => log::error!("failed to register the global hotkeys: {error}"),
            }
            clipboard::record_whether_allowed();
            tray::build(app)?;
            updates::start(app);
            icon_style.watch_icon_style(app);
            remember(app, &remembered);
            items::refresh(app);
            launcher::finish(app);
            clipboard::screen::try_out(app);
            // The user who opens Hako wants the launcher. One who updates it
            // is at work in another app.
            if !at_login && !after_update {
                launcher::show(app, launcher::Screen::Items);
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
    // No Dock icon until a window opens (`windows.rs`). Info.plist says the
    // same for the bundled app; this covers running the bare executable, as
    // `tauri dev` does.
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);

    // Opening Hako while it is already running brings its windows forward, or
    // shows the launcher when none is open.
    #[cfg(target_os = "macos")]
    app.run(|app, event| {
        if let tauri::RunEvent::Reopen { .. } = event
            && !windows::come_forward(app)
        {
            launcher::show(app, launcher::Screen::Items);
        }
    });
    #[cfg(not(target_os = "macos"))]
    app.run(|_, _| {});
}
