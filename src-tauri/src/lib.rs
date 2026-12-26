mod ai;
mod apps;
mod autostart;
mod backup;
mod beep;
#[cfg(feature = "bots")]
mod bots;
mod bundle;
mod calculation;
mod clipboard;
mod commands;
mod dialog;
mod displays;
mod extensions;
mod handover;
mod hotkey;
mod icon;
mod icons;
mod items;
mod keyboard;
mod launcher;
#[cfg(feature = "bots")]
mod lock;
mod logging;
mod menu;
mod opening;
mod panel;
mod permissions;
mod placement;
mod preferences;
mod quit;
mod search;
mod settings;
mod start;
mod store;
mod switcher;
mod system;
mod system_settings;
#[cfg(test)]
mod testing;
mod toast;
mod trash;
mod tray;
mod updates;
mod usage;
mod welcome;
mod window_management;
mod windows;

use std::sync::Arc;

use tauri::{AppHandle, Manager};

use start::{Shown, Start};

/// The commit Hako was built from, shortened, as CI passes it in
/// `HAKO_COMMIT`. A build made elsewhere says "local".
fn commit() -> &'static str {
    match option_env!("HAKO_COMMIT") {
        Some(commit) if !commit.is_empty() => commit.get(..7).unwrap_or(commit),
        _ => "local",
    }
}

/// Whether Hako starts for the first time on this Mac. Every Hako but the first
/// one released makes the database as it starts.
fn is_first_start(app: &AppHandle) -> bool {
    app.path()
        .app_data_dir()
        .is_ok_and(|folder| !folder.join(store::FILE_NAME).exists())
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
    // First of all: what the user typed is among what such a process is started with.
    extensions::become_script_if_asked(std::env::args_os());
    // Before anything of an app: this process is there to read the clipboard, to
    // convert an image from it, or to look for files.
    if clipboard::read_if_asked(std::env::args())
        || clipboard::convert_if_asked(std::env::args())
        || clipboard::find_if_asked(std::env::args())
    {
        return;
    }
    #[cfg(feature = "bots")]
    if bots::attach::look_if_asked(std::env::args()) {
        return;
    }
    // Or to ask macOS about a permission.
    if let Some(code) = permissions::answer_if_asked(std::env::args()) {
        std::process::exit(code);
    }
    // The Hako before goes on when this one does not take over.
    let taken = handover::asked(std::env::args())
        .map(|before| handover::take(&before).unwrap_or_else(|_| std::process::exit(1)));
    #[cfg(not(feature = "bots"))]
    drop(taken);
    // Every source of the launcher's items is registered here.
    let icons = Arc::new(icons::of_the_mac());
    let apps = apps::Apps::new(Arc::clone(&icons));
    let system_settings = system_settings::SystemSettings::new(Arc::clone(&icons));
    let extensions = extensions::Extensions::default();
    let listed = (apps.clone(), system_settings.clone(), extensions.clone());
    let drawn = Arc::clone(&icons);
    let offers = updates::Offers::new();
    // What was used is remembered in memory from the start, and kept once the
    // database is open, in setup.
    let usage = Arc::new(usage::Usage::default());
    let remembered = Arc::clone(&usage);
    // Every feature that works in Claude Code is registered here.
    let ai_features: Vec<Box<dyn ai::Feature>> = vec![
        #[cfg(feature = "bots")]
        Box::new(bots::screen::Feature),
    ];
    let builder = tauri::Builder::default();
    #[cfg(feature = "bots")]
    let builder = builder.manage(bots::screen::State::new(taken));
    let builder = builder
        .plugin(updates::plugin())
        .menu(menu::build)
        .manage(items::Items::new(
            // Where items match as well, those of an earlier source come first.
            vec![
                Box::new(apps),
                Box::new(system_settings),
                Box::new(commands::Commands::new()),
                Box::new(offers.clone()),
                Box::new(window_management::Actions::new()),
                Box::new(extensions),
            ],
            usage,
        ))
        .manage(ai::State::new(ai_features))
        .manage(apps::uninstall::State::default())
        .manage(clipboard::over::State::default())
        .manage(clipboard::screen::State::default())
        .manage(clipboard::take::State::default())
        .manage(extensions::State::default())
        .manage(hotkey::State::new())
        .manage(launcher::State::new())
        .manage(offers)
        .manage(permissions::AfterClosing::default())
        .manage(permissions::Needed::default())
        .manage(permissions::steps::State::default())
        .manage(quit::State::default())
        .manage(welcome::State::default())
        .manage(switcher::State::new(Arc::clone(&icons)))
        .manage(toast::State::default())
        .manage(windows::State::default())
        .register_asynchronous_uri_scheme_protocol(
            icons::SCHEME,
            move |context, request, responder| {
                let (apps, system_settings, extensions) = &listed;
                let app = context.app_handle();
                let find = |subject: &_| {
                    apps.icon(subject)
                        .or_else(|| system_settings.icon(subject))
                        .or_else(|| switcher::icon(app, subject))
                };
                let (asker, page) = (app.clone(), context.webview_label().to_owned());
                launcher::asked_for_icon(app, &page);
                let given = move || launcher::given_icon(&asker, &page);
                // Those of the extensions are files that macOS draws nothing for.
                let path = request.uri().path();
                let of_an_extension = extensions
                    .icon(path)
                    .or_else(|| extensions::install::icon(app, path));
                match of_an_extension {
                    Some(icon) => extensions::serve_icon(icon, responder, given),
                    None => icons::serve(&drawn, &request, responder, find, given),
                }
            },
        )
        .register_asynchronous_uri_scheme_protocol(
            switcher::PICTURE_SCHEME,
            |context, request, responder| {
                switcher::serve_picture(context.app_handle(), &request, responder);
            },
        )
        .register_asynchronous_uri_scheme_protocol(
            clipboard::PICTURE_SCHEME,
            |context, request, responder| {
                clipboard::screen::serve_picture(context.app_handle(), &request, responder);
            },
        );
    #[cfg(feature = "bots")]
    let builder = builder.register_asynchronous_uri_scheme_protocol(
        bots::picture::SCHEME,
        |context, request, responder| {
            bots::screen::serve_picture(context.app_handle(), &request, responder);
        },
    );
    let builder = builder
        .invoke_handler(tauri::generate_handler![
            launcher::hide_launcher,
            launcher::resize_launcher,
            launcher::announce,
            launcher::launcher_ready,
            launcher::launcher_drawn,
            launcher::launcher_turned,
            switcher::switcher_ready,
            switcher::switcher_drawn,
            switcher::switch_to,
            toast::toast_ready,
            clipboard::over::over_ready,
            clipboard::over::over_opened,
            clipboard::over::close_over,
            clipboard::screen::first_clips,
            clipboard::screen::search_clips,
            clipboard::screen::read_clip,
            clipboard::screen::find_files,
            clipboard::screen::leave_clipboard,
            clipboard::screen::delete_clip,
            clipboard::screen::delete_all_clips,
            clipboard::screen::keep_clips_for,
            clipboard::take::take_clip,
            clipboard::take::take_answer,
            clipboard::take::stop_taking,
            extensions::search_extension,
            extensions::run_extension_action,
            extensions::hide_after_extension,
            extensions::read_extension,
            extensions::stop_extension_search,
            extensions::open_from_extension,
            extensions::leave_extension,
            extensions::uninstall::read_extension_uninstall,
            extensions::uninstall::uninstall_extension,
            extensions::uninstall::leave_extension_uninstall,
            extensions::install::read_install,
            extensions::install::fit_install,
            extensions::install::install_extension,
            extensions::install::leave_install,
            items::search_items,
            items::run_item,
            items::item_actions,
            items::act_on_item,
            apps::uninstall::read_uninstall,
            apps::uninstall::uninstall,
            apps::uninstall::leave_uninstall,
            items::refresh_items,
            logging::record_page_error,
            logging::export::show_log_file,
            windows::window_ready,
            ai::ask_for_ai,
            ai::turn_ai_on,
            ai::leave_ai,
            ai::turn_ai_off,
            quit::read_quit,
            quit::quit_hako,
            quit::leave_quit,
            settings::read_settings,
            settings::change_settings,
            settings::open_repository,
            hotkey::choose_hotkey,
            hotkey::stop_choosing_hotkey,
            hotkey::replace_hotkey,
            hotkey::remove_hotkey,
            hotkey::remove_hotkey_of,
            hotkey::hotkey_of_item,
            hotkey::search_app_hotkeys,
            welcome::welcome_shows,
            welcome::welcome_finished,
            permissions::read_permissions,
            permissions::press_permission,
            permissions::leave_permissions,
            permissions::permissions_finished,
            permissions::steps::read_steps,
            permissions::steps::steps_drawn,
            #[cfg(feature = "bots")]
            bots::screen::follow_bots,
            #[cfg(feature = "bots")]
            bots::screen::open_bot,
            #[cfg(feature = "bots")]
            bots::screen::expand_bot,
            #[cfg(feature = "bots")]
            bots::screen::free_mark_for_bot,
            #[cfg(feature = "bots")]
            bots::screen::make_bot,
            #[cfg(feature = "bots")]
            bots::screen::setup_of_bot,
            #[cfg(feature = "bots")]
            bots::screen::set_up_bot,
            #[cfg(feature = "bots")]
            bots::screen::delete_bot,
            #[cfg(feature = "bots")]
            bots::screen::bots_in_front,
            #[cfg(feature = "bots")]
            bots::screen::say_to_bot,
            #[cfg(feature = "bots")]
            bots::screen::answer_bot,
            #[cfg(feature = "bots")]
            bots::screen::earlier_with_bot,
            #[cfg(feature = "bots")]
            bots::screen::output_of_step,
            #[cfg(feature = "bots")]
            bots::screen::commands_of_bot,
            #[cfg(feature = "bots")]
            bots::screen::keep_draft,
            #[cfg(feature = "bots")]
            bots::screen::keep_choosing,
            #[cfg(feature = "bots")]
            bots::screen::stop_bot,
            #[cfg(feature = "bots")]
            bots::screen::read_queue_now,
            #[cfg(feature = "bots")]
            bots::screen::go_on_with_bot,
            #[cfg(feature = "bots")]
            bots::screen::open_settings_of_bot,
            #[cfg(feature = "bots")]
            bots::screen::take_out_of_queue,
            #[cfg(feature = "bots")]
            bots::screen::choose_for_bot,
            #[cfg(feature = "bots")]
            bots::screen::copy_from_bot,
            #[cfg(feature = "bots")]
            bots::screen::pasted_files,
            #[cfg(feature = "bots")]
            bots::screen::dropped_files,
            #[cfg(feature = "bots")]
            bots::screen::choose_files,
            #[cfg(feature = "bots")]
            bots::screen::attach_file,
            #[cfg(feature = "bots")]
            bots::screen::attach_data,
            #[cfg(feature = "bots")]
            bots::screen::show_file,
            #[cfg(feature = "bots")]
            bots::screen::open_link,
            #[cfg(feature = "bots")]
            bots::screen::open_page_of_question,
            #[cfg(feature = "bots")]
            bots::screen::keep_filled,
        ])
        .on_menu_event(menu::on_event)
        .on_page_load(launcher::on_page_load)
        .on_window_event(|window, event| {
            hotkey::on_window_event(window, event);
            launcher::on_window_event(window, event);
            windows::on_window_event(window, event);
            welcome::on_window_event(window, event);
            permissions::on_window_event(window, event);
            extensions::install::on_window_event(window, event);
            ai::on_window_event(window, event);
            quit::on_window_event(window, event);
            switcher::on_window_event(window, event);
            #[cfg(feature = "bots")]
            bots::screen::on_window_event(window, event);
        })
        .setup(move |app| {
            let app = app.handle();
            // First, so that what follows is recorded.
            logging::start(app);
            launcher::record_a_slow_start(app);
            let at_login = autostart::launched_at_login(std::env::args());
            log::info!(
                "Hako {} started (commit {}, at login: {at_login})",
                app.package_info().version,
                commit(),
            );
            let after_update = updates::started_by_update(std::env::args());
            if after_update {
                log::info!("took the place of the Hako before");
            }
            // The database is not there yet on the first start, until it is
            // opened below.
            let shown = Start {
                at_login,
                after_update,
                first: is_first_start(app),
            }
            .shows();
            autostart::start(app);
            // Without the hotkey Hako still opens from the Finder or Spotlight.
            if let Err(error) = hotkey::start(app) {
                log::error!("failed to get the global hotkeys ready: {error}");
            }
            clipboard::record_whether_allowed();
            permissions::record();
            tray::build(app)?;
            quit::start(app);
            updates::start(app);
            icons::watch_style(app, icons);
            remember(app, &remembered);
            clipboard::screen::start(app);
            #[cfg(feature = "bots")]
            bots::screen::start(app);
            items::refresh(app);
            launcher::finish(app);
            switcher::start(app);
            // The welcome has the hotkeys listened for once it asks for one.
            let welcomed = shown == Shown::Welcome && welcome::open(app);
            if !welcomed {
                hotkey::listen(app);
            }
            // A file the user opened comes first, but after the welcome.
            let installs = !welcomed && extensions::install::start(app);
            if shown == Shown::Launcher && !installs {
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

    #[cfg(feature = "bots")]
    bots::screen::hear_of_notices(app.handle());

    app.run(|app, event| {
        #[cfg(feature = "bots")]
        if matches!(event, tauri::RunEvent::Exit) {
            bots::screen::end(app);
        }
        quit::on_event(app, &event);
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Opened { urls } = &event {
            extensions::install::opened(app, urls);
        }
        // Opening Hako while it is already running brings its windows forward,
        // which macOS does itself, or shows the launcher when none is open or about to.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = event
            && !windows::is_any_open(app)
            && !is_coming(app)
        {
            launcher::show(app, launcher::Screen::Items);
        }
    });
}

/// Whether a window is about to open for something the user pressed.
#[cfg(target_os = "macos")]
fn is_coming(app: &tauri::AppHandle) -> bool {
    #[cfg(feature = "bots")]
    return bots::screen::is_coming(app);
    #[cfg(not(feature = "bots"))]
    {
        let _ = app;
        false
    }
}
