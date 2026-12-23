//! The start-up splash screen.
//!
//! When either app opens, its window shows a splash while the parish
//! library is brought up to date: Google Drive or GitHub, this computer's
//! copy of the library, and (EpiscoPresenter) the services marked Ready.
//! One line names the file being downloaded. Then the app looks for a newer
//! version of itself (full releases, or betas too, as this computer is set
//! in ⚙ Settings → Updates…); if there is one the window asks whether to
//! upgrade now (updater.rs).
//!
//! The background syncs start once this first round is done, so the two
//! never copy the same files at once. "Continue" in the splash closes it
//! early; the round goes on behind the window.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

/// Emitted with a [`SplashStatus`] whenever the splash changes.
pub const EVENT: &str = "episco://splash";

#[derive(Debug, Clone, Default, Serialize)]
pub struct SplashStatus {
    /// What is happening ("Checking Google Drive…").
    pub step: String,
    /// The file being downloaded now, if any.
    pub file: String,
    /// The start-up round is over: the splash goes.
    pub done: bool,
    /// A newer version, found after the round (see updater.rs).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update: Option<crate::updater::Offer>,
}

static APP: OnceLock<AppHandle> = OnceLock::new();
/// The start-up round is running (files are reported).
static ACTIVE: AtomicBool = AtomicBool::new(false);
static STATUS: Mutex<SplashStatus> =
    Mutex::new(SplashStatus { step: String::new(), file: String::new(), done: false, update: None });
/// When the file line was last sent (a few a second is plenty).
static SENT: Mutex<Option<Instant>> = Mutex::new(None);

fn change(f: impl FnOnce(&mut SplashStatus)) {
    let status = {
        let mut s = STATUS.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut s);
        s.clone()
    };
    if let Some(app) = APP.get() {
        let _ = app.emit(EVENT, &status);
    }
}

/// A new step of the start-up round.
fn step(text: &str) {
    change(|s| {
        s.step = text.to_string();
        s.file.clear();
    });
}

/// A file is being downloaded (or copied into this computer's library):
/// shown in the splash during the start-up round, else nothing.
pub fn file(name: &str) {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    let name = name.to_string();
    {
        let mut s = STATUS.lock().unwrap_or_else(|e| e.into_inner());
        s.file = name;
    }
    let mut sent = SENT.lock().unwrap_or_else(|e| e.into_inner());
    if sent.is_some_and(|t| t.elapsed().as_millis() < 100) {
        return;
    }
    *sent = Some(Instant::now());
    drop(sent);
    change(|_| {});
}

/// The start-up round, apart from the window: brings the library up to
/// date, starts the background syncs, then looks for a newer version.
/// `planner`: EpiscoBulletin (no hand-off of Ready services).
pub fn start(app: AppHandle, planner: bool) {
    let _ = APP.set(app.clone());
    ACTIVE.store(true, Ordering::Relaxed);
    std::thread::spawn(move || {
        let settings = crate::storage::settings();
        if settings.drive.is_some() {
            step("Bringing the parish library from Google Drive…");
            if let Err(e) = crate::drive::run(&app) {
                tracing::warn!("Google Drive sync: {e}");
            }
        }
        if settings.github.is_some() {
            step("Bringing the parish library from GitHub…");
            if let Err(e) = crate::github::run(&app, true) {
                tracing::warn!("GitHub sync: {e}");
            }
        }
        if crate::storage::shared_root().is_some() {
            step("Updating this computer's library…");
            if let Err(e) = crate::sync::run(&app) {
                tracing::warn!("library sync: {e}");
            }
            if !planner {
                step("Copying the services marked Ready…");
                crate::handoff::check(&app);
            }
        }
        ACTIVE.store(false, Ordering::Relaxed);
        // From now on, in the background.
        crate::sync::spawn(app.clone());
        crate::drive::spawn(app.clone());
        crate::github::spawn(app.clone());
        if !planner {
            crate::handoff::spawn(app.clone());
        }
        let update = if crate::updater::can_update() {
            step("Looking for a new version…");
            let found = tauri::async_runtime::block_on(crate::updater::find(&app));
            match found {
                Ok(found) => found,
                Err(e) => {
                    tracing::warn!("update check: {e}");
                    None
                }
            }
        } else {
            None
        };
        change(|s| {
            s.step.clear();
            s.file.clear();
            s.done = true;
            s.update = update;
        });
    });
}

/// The splash as it is now (for a window that opened after it began).
#[tauri::command]
pub fn splash_status() -> SplashStatus {
    STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}
