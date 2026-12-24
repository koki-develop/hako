//! The icons of what the launcher lists, whatever kind of item it is: handing
//! them to the page, and the look macOS draws them in now. Making and keeping them
//! is in `maker`, and what only macOS can do is in `platform`.

mod maker;
mod platform;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use tauri::http::header::CONTENT_TYPE;
use tauri::http::{Request, Response, StatusCode};
use tauri::{AppHandle, UriSchemeResponder};

pub use maker::{Changed, Icons, Look, Numbers, SCHEME, Subject, Wanted, address, subject_in};

use crate::icon::with_pool;
use crate::{items, launcher};
use maker::Png;

/// The icons macOS gives.
pub fn of_the_mac() -> Icons {
    Icons::new(|subject, appearance| with_pool(|| platform::icon_png(subject, appearance)))
}

/// Brings the items up to date in the new look each time macOS says the icon
/// style changed. Called once, on the main thread.
pub fn watch_style(app: &AppHandle, icons: Arc<Icons>) {
    let app = app.clone();
    platform::on_style_change(move || {
        log::info!("macOS says the icon style changed");
        icons.style_changes.fetch_add(1, Ordering::Relaxed);
        items::refresh(&app);
    });
}

impl Icons {
    /// The look macOS draws the icons in now: the appearance of the launcher,
    /// and the icon style. When the appearance cannot be read, it is the one
    /// read last. Called on the main thread.
    pub fn look(&self, app: &AppHandle) -> Look {
        let mut appearance = self
            .appearance
            .lock()
            .expect("the appearance is never poisoned");
        match launcher::theme(app) {
            Ok(theme) => *appearance = theme.into(),
            Err(error) => log::error!("failed to read the appearance: {error}"),
        }
        Look {
            appearance: *appearance,
            style_changes: self.style_changes.load(Ordering::Relaxed),
        }
    }

    /// Hands `respond` what the page gets for an icon it asks for: the picture, or
    /// "not found" when no list has the icon (`wanted` is nothing) or macOS gave no
    /// picture.
    pub fn answer(
        &self,
        wanted: Option<Wanted>,
        respond: impl FnOnce(Response<Vec<u8>>) + Send + 'static,
    ) {
        match wanted {
            Some(wanted) => self.get(wanted, move |png| respond(response(png))),
            None => respond(response(None)),
        }
    }
}

/// Answers the page asking for an icon at an address a search returned. `find`
/// looks for what the address asks about among what is listed: nothing else has
/// its icon handed out. `given` is called once the page has its answer.
pub fn serve(
    icons: &Icons,
    request: &Request<Vec<u8>>,
    responder: UriSchemeResponder,
    find: impl FnOnce(&Subject) -> Option<Wanted>,
    given: impl FnOnce() + Send + 'static,
) {
    let wanted = subject_in(request.uri().path()).and_then(|subject| find(&subject));
    icons.answer(wanted, move |response| {
        // PROBE: an icon that macOS takes long to make.
        let wait = std::env::var("HAKO_PROBE_ICONS")
            .ok()
            .and_then(|ms| ms.parse().ok());
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(wait.unwrap_or(0)));
            with_pool(|| responder.respond(response));
            given();
        });
    });
}

/// What the page gets for an icon: the PNG, or "not found" without one.
fn response(png: Option<Png>) -> Response<Vec<u8>> {
    let response = match png {
        Some(png) => Response::builder()
            .status(StatusCode::OK)
            .header(CONTENT_TYPE, "image/png")
            .body(png.to_vec()),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new()),
    };
    response.expect("a status and a header that are constants make a response")
}
