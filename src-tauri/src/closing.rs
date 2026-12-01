//! Closing the app while saves are still on their way to Google Drive.
//!
//! With the parish library in Google Drive (reached by the app, drive.rs),
//! closing the main window or quitting first looks whether everything saved
//! here has been uploaded. If it has, the app closes as usual. If not, it
//! stays open and the window asks (closing.js): wait for the upload and
//! then close, close anyway, or keep working.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Emitter, Manager};

/// Emitted with [`crate::drive::Pending`] when closing waits for Drive.
pub const EVENT: &str = "episco://close-pending";

/// Set once the app may close without looking again.
static FORCE: AtomicBool = AtomicBool::new(false);
/// A look is under way (a second close while it runs is ignored).
static CHECKING: AtomicBool = AtomicBool::new(false);

/// Whether closing has to wait for a look at Google Drive first.
fn must_check() -> bool {
    !FORCE.load(Ordering::SeqCst) && crate::storage::settings().drive.is_some()
}

/// Looks (apart from the window) whether everything is in Drive: closes if
/// so, else asks the window.
fn check(app: &AppHandle) {
    if CHECKING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let pending = crate::drive::pending(&app);
        CHECKING.store(false, Ordering::SeqCst);
        match pending {
            Some(p) if !p.is_clear() => {
                tracing::info!("closing waits: {} file(s) not in Google Drive yet", p.unsent);
                let _ = app.emit(EVENT, &p);
            }
            _ => close_now(&app),
        }
    });
}

/// The main window's close button: true if closing waits (the close was
/// stopped and the look started).
pub fn hold_close(app: &AppHandle, api: &tauri::CloseRequestApi) -> bool {
    if !must_check() {
        return false;
    }
    api.prevent_close();
    check(app);
    true
}

/// Quitting (⌘Q, the app menu): as [`hold_close`]. An exit the app asks
/// for itself (`code` set, e.g. restarting for an update) goes ahead.
pub fn hold_exit(app: &AppHandle, api: &tauri::ExitRequestApi, code: Option<i32>) {
    if code.is_none() && must_check() {
        api.prevent_exit();
        check(app);
    }
}

/// Closes the app without looking again.
pub fn close_now(app: &AppHandle) {
    FORCE.store(true, Ordering::SeqCst);
    match app.get_webview_window("control") {
        Some(w) => {
            let _ = w.close();
        }
        None => app.exit(0),
    }
}

/// The window's answer: close now (when uploaded, or anyway).
#[tauri::command]
pub fn app_close(app: AppHandle) {
    close_now(&app);
}
