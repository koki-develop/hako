mod app;
mod base;
mod features;
#[cfg(test)]
mod layers;
mod support;
#[cfg(test)]
mod testing;

use std::sync::Arc;

use tauri::{AppHandle, Manager};

use app::start::{Shown, Start};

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
        .is_ok_and(|folder| !folder.join(support::store::FILE_NAME).exists())
}

/// Opens the database in Hako's data folder and has `usage`, and the emoji, keep what was
/// used there. Without it, Hako remembers what was used until it quits.
fn remember(app: &AppHandle, usage: &support::usage::Usage) {
    let emoji = &app.state::<features::emoji::screen::State>().uses;
    let opened = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("could not find Hako's data folder: {error}"))
        .and_then(|folder| {
            support::store::Store::open(&folder.join(support::store::FILE_NAME), |store| {
                let kept = support::usage::read(&store, support::usage::now())?;
                let emoji_kept = features::emoji::uses::read(&store)?;
                usage.attach(store.clone(), kept);
                emoji.attach(store, emoji_kept);
                Ok(())
            })
        });
    match opened {
        Ok(()) => {
            log::info!("opened the database");
            base::items::changed(app);
        }
        Err(error) => log::error!("failed to open the database: {error}"),
    }
}

pub fn run() {
    // First of all: what the user typed is among what such a process is started with.
    features::extensions::become_script_if_asked(std::env::args_os());
    // Before anything of an app: this process is there to read the clipboard, to
    // convert an image from it, or to look for files.
    if features::clipboard::read_if_asked(std::env::args())
        || features::clipboard::convert_if_asked(std::env::args())
        || features::clipboard::find_if_asked(std::env::args())
    {
        return;
    }
    #[cfg(feature = "claude-code")]
    if features::bots::attach::look_if_asked(std::env::args()) {
        return;
    }
    #[cfg(feature = "claude-code")]
    if features::translation::card::borrowed::read_if_asked(std::env::args()) {
        return;
    }
    // Or to ask macOS about a permission.
    if let Some(code) = base::permissions::answer_if_asked(std::env::args()) {
        std::process::exit(code);
    }
    // The Hako before goes on when this one does not take over.
    #[cfg_attr(not(feature = "claude-code"), allow(unused_mut))]
    let mut taken = support::handover::asked(std::env::args())
        .map(|before| support::handover::take(&before).unwrap_or_else(|_| std::process::exit(1)));
    // Every source of the launcher's items is registered here.
    let icons = Arc::new(base::icons::of_the_mac());
    let apps = features::apps::Apps::new(Arc::clone(&icons));
    let system_settings = features::system_settings::SystemSettings::new(Arc::clone(&icons));
    let extensions = features::extensions::Extensions::default();
    let listed = (apps.clone(), system_settings.clone(), extensions.clone());
    let drawn = Arc::clone(&icons);
    let offers = app::updates::Offers::new();
    let app_hotkeys = features::apps::hotkeys::Hotkeys::default();
    #[cfg(feature = "claude-code")]
    let schedules = features::bots::listing::Schedules::default();
    // What was used is remembered in memory from the start, and kept once the
    // database is open, in setup.
    let usage = Arc::new(support::usage::Usage::default());
    let remembered = Arc::clone(&usage);
    // Every feature that works in Claude Code is registered here, the Bots last
    // (`Feature::hand_on`).
    let ai_features: Vec<Box<dyn base::ai::Feature>> = vec![
        #[cfg(feature = "claude-code")]
        Box::new(features::translation::screen::Feature),
        #[cfg(feature = "claude-code")]
        Box::new(features::bots::screen::Feature),
    ];
    let builder = tauri::Builder::default();
    #[cfg(feature = "claude-code")]
    let builder = builder
        .manage(features::translation::screen::State::new(taken.as_mut()))
        .manage(features::bots::screen::State::new(taken.as_mut()))
        .manage(schedules.clone());
    // What nothing took ends with this.
    drop(taken);
    let builder = builder
        .plugin(app::updates::plugin())
        .menu(app::menu::build)
        .manage(base::items::Items::new(
            // Where items match as well, those of an earlier source come first.
            vec![
                Box::new(apps),
                Box::new(system_settings),
                Box::new(app::commands::Commands::new()),
                Box::new(offers.clone()),
                Box::new(features::window_management::Actions::new()),
                Box::new(extensions),
                #[cfg(feature = "claude-code")]
                Box::new(schedules),
            ],
            usage,
        ))
        .manage(base::ai::State::new(ai_features))
        // What follows the clipboard is registered here.
        .manage(base::copying::State::new(
            features::clipboard::screen::Follower,
        ))
        .manage(features::apps::uninstall::State::default())
        .manage(features::clipboard::over::State::default())
        .manage(features::clipboard::screen::State::default())
        .manage(features::extensions::State::default())
        // What the hotkeys do is registered here.
        .manage(base::hotkey::State::new(
            app::hotkeys::all_there(),
            app_hotkeys.clone(),
            base::hotkey::AlsoForTheLauncher {
                pressed: app::welcome::hotkey_pressed,
                chosen: app::welcome::hotkey_chosen,
            },
        ))
        .manage(app_hotkeys)
        // Every feature with a screen in the launcher, or something over it, is registered here.
        .manage(base::launcher::State::new(
            features::clipboard::over::Over,
            vec![
                Box::new(features::clipboard::screen::InTheLauncher),
                Box::new(features::extensions::InTheLauncher),
                Box::new(features::apps::uninstall::InTheLauncher),
            ],
        ))
        .manage(offers)
        .manage(base::permissions::AfterClosing::default())
        .manage(base::permissions::Needed::default())
        // Every feature that goes by the permissions is registered here.
        .manage(base::permissions::Told(vec![
            features::switcher::permissions_read,
        ]))
        .manage(base::permissions::steps::State::default())
        .manage(app::quit::State::default())
        .manage(app::welcome::State::default())
        .manage(features::emoji::screen::State::default())
        .manage(features::switcher::State::new(Arc::clone(&icons)))
        .manage(base::taking::State::default())
        .manage(base::toast::State::default())
        .manage(base::windows::State::default())
        .register_asynchronous_uri_scheme_protocol(
            base::icons::SCHEME,
            move |context, request, responder| {
                let (apps, system_settings, extensions) = &listed;
                let app = context.app_handle();
                let find = |subject: &_| {
                    apps.icon(subject)
                        .or_else(|| system_settings.icon(subject))
                        .or_else(|| features::switcher::icon(app, subject))
                };
                let (asker, page) = (app.clone(), context.webview_label().to_owned());
                base::launcher::asked_for_icon(app, &page);
                let given = move || base::launcher::given_icon(&asker, &page);
                // Those of the extensions are files that macOS draws nothing for.
                let path = request.uri().path();
                let of_an_extension = extensions
                    .icon(path)
                    .or_else(|| features::extensions::install::icon(app, path));
                match of_an_extension {
                    Some(icon) => features::extensions::serve_icon(icon, responder, given),
                    None => base::icons::serve(&drawn, &request, responder, find, given),
                }
            },
        )
        .register_asynchronous_uri_scheme_protocol(
            features::switcher::PICTURE_SCHEME,
            |context, request, responder| {
                features::switcher::serve_picture(context.app_handle(), &request, responder);
            },
        )
        .register_asynchronous_uri_scheme_protocol(
            features::clipboard::PICTURE_SCHEME,
            |context, request, responder| {
                features::clipboard::screen::serve_picture(
                    context.app_handle(),
                    &request,
                    responder,
                );
            },
        );
    #[cfg(feature = "claude-code")]
    let builder = builder.register_asynchronous_uri_scheme_protocol(
        features::bots::picture::SCHEME,
        |context, request, responder| {
            features::bots::screen::serve_picture(context.app_handle(), &request, responder);
        },
    );
    let builder = builder
        .invoke_handler(tauri::generate_handler![
            base::launcher::hide_launcher,
            base::launcher::resize_launcher,
            base::launcher::announce,
            base::launcher::launcher_ready,
            base::launcher::launcher_drawn,
            base::launcher::launcher_turned,
            features::switcher::switcher_ready,
            features::switcher::switcher_drawn,
            features::switcher::switch_to,
            base::toast::toast_ready,
            base::taking::take_answer,
            base::taking::stop_taking,
            features::clipboard::over::over_ready,
            features::clipboard::over::over_opened,
            features::clipboard::over::close_over,
            features::clipboard::screen::first_clips,
            features::clipboard::screen::search_clips,
            features::clipboard::screen::read_clip,
            features::clipboard::screen::find_files,
            features::clipboard::screen::leave_clipboard,
            features::clipboard::screen::delete_clip,
            features::clipboard::screen::delete_all_clips,
            features::clipboard::screen::keep_clips_for,
            features::clipboard::take::take_clip,
            features::emoji::screen::search_emoji,
            features::emoji::screen::take_emoji,
            features::emoji::screen::leave_emoji,
            features::extensions::search_extension,
            features::extensions::run_extension_action,
            features::extensions::hide_after_extension,
            features::extensions::read_extension,
            features::extensions::stop_extension_search,
            features::extensions::open_from_extension,
            features::extensions::leave_extension,
            features::extensions::uninstall::read_extension_uninstall,
            features::extensions::uninstall::uninstall_extension,
            features::extensions::uninstall::leave_extension_uninstall,
            features::extensions::install::read_install,
            features::extensions::install::fit_install,
            features::extensions::install::install_extension,
            features::extensions::install::leave_install,
            base::items::search_items,
            base::items::run_item,
            base::items::item_actions,
            base::items::act_on_item,
            features::apps::uninstall::read_uninstall,
            features::apps::uninstall::uninstall,
            features::apps::uninstall::leave_uninstall,
            base::items::refresh_items,
            support::logging::record_page_error,
            app::log_file::show_log_file,
            base::windows::window_ready,
            base::ai::ask_for_ai,
            base::ai::turn_ai_on,
            base::ai::leave_ai,
            base::ai::turn_ai_off,
            app::quit::read_quit,
            app::quit::quit_hako,
            app::quit::leave_quit,
            app::settings::read_settings,
            app::settings::change_settings,
            app::settings::open_repository,
            base::hotkey::choose_hotkey,
            base::hotkey::stop_choosing_hotkey,
            base::hotkey::replace_hotkey,
            base::hotkey::remove_hotkey,
            base::hotkey::remove_hotkey_of,
            base::hotkey::hotkey_of_item,
            features::apps::hotkeys::search_app_hotkeys,
            app::welcome::welcome_shows,
            app::welcome::welcome_finished,
            base::permissions::read_permissions,
            base::permissions::press_permission,
            base::permissions::leave_permissions,
            base::permissions::permissions_finished,
            base::permissions::steps::read_steps,
            base::permissions::steps::steps_drawn,
            #[cfg(feature = "claude-code")]
            features::translation::desk::follow_translation,
            #[cfg(feature = "claude-code")]
            features::translation::desk::write_to_translate,
            #[cfg(feature = "claude-code")]
            features::translation::desk::translate_text,
            #[cfg(feature = "claude-code")]
            features::translation::desk::stop_translating,
            #[cfg(feature = "claude-code")]
            features::translation::desk::translate_into,
            #[cfg(feature = "claude-code")]
            features::translation::desk::go_on_translating,
            #[cfg(feature = "claude-code")]
            features::translation::desk::copy_translation,
            #[cfg(feature = "claude-code")]
            features::translation::card::translation_card_sized,
            #[cfg(feature = "claude-code")]
            features::translation::card::close_translation_card,
            #[cfg(feature = "claude-code")]
            features::translation::card::follow_offer,
            #[cfg(feature = "claude-code")]
            features::translation::card::replace_with_translation,
            #[cfg(feature = "claude-code")]
            features::translation::card::take_back_translation,
            #[cfg(feature = "claude-code")]
            features::translation::card::translation_card_takes_keyboard,
            #[cfg(feature = "claude-code")]
            features::bots::screen::follow_bots,
            #[cfg(feature = "claude-code")]
            features::bots::screen::open_bot,
            #[cfg(feature = "claude-code")]
            features::bots::screen::expand_bot,
            #[cfg(feature = "claude-code")]
            features::bots::screen::free_mark_for_bot,
            #[cfg(feature = "claude-code")]
            features::bots::screen::make_bot,
            #[cfg(feature = "claude-code")]
            features::bots::screen::setup_of_bot,
            #[cfg(feature = "claude-code")]
            features::bots::screen::set_up_bot,
            #[cfg(feature = "claude-code")]
            features::bots::screen::pause_schedule,
            #[cfg(feature = "claude-code")]
            features::bots::screen::delete_schedule,
            #[cfg(feature = "claude-code")]
            features::bots::screen::delete_bot,
            #[cfg(feature = "claude-code")]
            features::bots::screen::bots_in_front,
            #[cfg(feature = "claude-code")]
            features::bots::screen::say_to_bot,
            #[cfg(feature = "claude-code")]
            features::bots::screen::answer_bot,
            #[cfg(feature = "claude-code")]
            features::bots::screen::earlier_with_bot,
            #[cfg(feature = "claude-code")]
            features::bots::screen::output_of_step,
            #[cfg(feature = "claude-code")]
            features::bots::screen::commands_of_bot,
            #[cfg(feature = "claude-code")]
            features::bots::screen::keep_draft,
            #[cfg(feature = "claude-code")]
            features::bots::screen::keep_choosing,
            #[cfg(feature = "claude-code")]
            features::bots::screen::stop_bot,
            #[cfg(feature = "claude-code")]
            features::bots::screen::read_queue_now,
            #[cfg(feature = "claude-code")]
            features::bots::screen::go_on_with_bot,
            #[cfg(feature = "claude-code")]
            features::bots::screen::open_settings_of_bot,
            #[cfg(feature = "claude-code")]
            features::bots::screen::take_out_of_queue,
            #[cfg(feature = "claude-code")]
            features::bots::screen::choose_for_bot,
            #[cfg(feature = "claude-code")]
            features::bots::screen::copy_from_bot,
            #[cfg(feature = "claude-code")]
            features::bots::screen::pasted_files,
            #[cfg(feature = "claude-code")]
            features::bots::screen::dropped_files,
            #[cfg(feature = "claude-code")]
            features::bots::screen::choose_files,
            #[cfg(feature = "claude-code")]
            features::bots::screen::attach_file,
            #[cfg(feature = "claude-code")]
            features::bots::screen::attach_data,
            #[cfg(feature = "claude-code")]
            features::bots::screen::show_file,
            #[cfg(feature = "claude-code")]
            features::bots::screen::open_link,
            #[cfg(feature = "claude-code")]
            features::bots::screen::open_page_of_question,
            #[cfg(feature = "claude-code")]
            features::bots::screen::keep_filled,
        ])
        .on_menu_event(app::menu::on_event)
        .on_page_load(|webview, payload| {
            base::launcher::on_page_load(webview, payload);
            base::windows::on_page_load(webview, payload);
        })
        .on_window_event(|window, event| {
            base::hotkey::on_window_event(window, event);
            base::launcher::on_window_event(window, event);
            base::windows::on_window_event(window, event);
            app::welcome::on_window_event(window, event);
            base::permissions::on_window_event(window, event);
            features::extensions::install::on_window_event(window, event);
            base::ai::on_window_event(window, event);
            app::quit::on_window_event(window, event);
            features::switcher::on_window_event(window, event);
            #[cfg(feature = "claude-code")]
            features::translation::screen::on_window_event(window, event);
            #[cfg(feature = "claude-code")]
            features::bots::screen::on_window_event(window, event);
        })
        .setup(move |app| {
            let app = app.handle();
            // First, so that what follows is recorded.
            support::logging::start(app);
            base::launcher::record_a_slow_start(app);
            let at_login = app::autostart::launched_at_login(std::env::args());
            log::info!(
                "Hako {} started (commit {}, at login: {at_login})",
                app.package_info().version,
                commit(),
            );
            let after_update = app::updates::started_by_update(std::env::args());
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
            app::autostart::start(app);
            // Without the hotkey Hako still opens from the Finder or Spotlight.
            if let Err(error) = base::hotkey::start(app) {
                log::error!("failed to get the global hotkeys ready: {error}");
            }
            features::clipboard::record_whether_allowed();
            base::permissions::record();
            app::tray::build(app)?;
            app::quit::start(app);
            app::updates::start(app);
            base::icons::watch_style(app, icons);
            remember(app, &remembered);
            features::clipboard::screen::start(app);
            #[cfg(feature = "claude-code")]
            features::translation::screen::start(app);
            #[cfg(feature = "claude-code")]
            features::bots::screen::start(app);
            base::items::refresh(app);
            base::launcher::finish(app);
            features::emoji::screen::start(app);
            features::switcher::start(app);
            // The welcome has the hotkeys listened for once it asks for one.
            let welcomed = shown == Shown::Welcome && app::welcome::open(app);
            if !welcomed {
                base::hotkey::listen(app);
            }
            // A file the user opened comes first, but after the welcome.
            let installs = !welcomed && features::extensions::install::start(app);
            if shown == Shown::Launcher && !installs {
                base::launcher::show(app, base::launcher::Screen::Items);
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

    #[cfg(feature = "claude-code")]
    features::bots::screen::hear_of_notices(app.handle());

    app.run(|app, event| {
        #[cfg(feature = "claude-code")]
        if matches!(event, tauri::RunEvent::Exit) {
            features::translation::screen::end(app);
            features::bots::screen::end(app);
        }
        app::quit::on_event(app, &event);
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Opened { urls } = &event {
            features::extensions::install::opened(app, urls);
        }
        // Opening Hako while it is already running brings its windows forward,
        // which macOS does itself, or shows the launcher when none is open or about to.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = event {
            let (is_open, is_coming) = (base::windows::is_any_open(app), is_coming(app));
            log::info!(
                "macOS has Hako open again, with a window open: {is_open}, or coming: {is_coming}"
            );
            if !is_open && !is_coming {
                base::launcher::show(app, base::launcher::Screen::Items);
            }
        }
    });
}

/// Whether a window is about to open for something the user pressed.
#[cfg(target_os = "macos")]
fn is_coming(app: &tauri::AppHandle) -> bool {
    #[cfg(feature = "claude-code")]
    return features::bots::screen::is_coming(app);
    #[cfg(not(feature = "claude-code"))]
    {
        let _ = app;
        false
    }
}
