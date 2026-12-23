//! Log files, for finding out later what went wrong on a Sunday.
//!
//! Each app writes what it does (starting, connecting, syncing, what it could
//! not do) to a file a day in its log folder, and keeps the last
//! [`KEEP`]. **⚙ Settings → Show log files** opens the folder. Crashes and
//! errors in the app's pages are written too.
//!
//! The log names services, files and computers. It never holds the access
//! code, sign-ins or keys: don't log those.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;

use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

type CmdResult<T> = Result<T, String>;

/// How many days' files are kept.
const KEEP: usize = 30;
/// The most page errors written in one run (one that repeats many times a
/// second must not fill the disk), and the longest.
const MOST_PAGE_ERRORS: u32 = 300;
const LONGEST: usize = 2000;

static FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// The app's log folder: the one Tauri gives (`app_log_dir`), worked out
/// from the app's identifier because logging starts before the app does.
fn folder(identifier: &str) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    return dirs::home_dir().map(|d| d.join("Library/Logs").join(identifier));
    #[cfg(not(target_os = "macos"))]
    return dirs::data_local_dir().map(|d| d.join(identifier).join("logs"));
}

/// A file a day in `dir` (`EpiscoPresenter.2026-12-27.log`).
fn daily(dir: &Path, name: &str) -> Result<RollingFileAppender, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix(name)
        .filename_suffix("log")
        .max_log_files(KEEP)
        .build(dir)
        .map_err(|e| e.to_string())
}

/// Starts logging, to the console and (where it can) the app's log folder.
pub fn init(identifier: &str, name: &str, version: &str) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let dir = folder(identifier);
    let file = dir.as_deref().ok_or_else(|| "no log folder".to_string()).and_then(|d| daily(d, name));
    let (file, problem) = match file {
        Ok(f) => (Some(tracing_subscriber::fmt::layer().with_ansi(false).with_writer(f)), None),
        Err(e) => (None, Some(e)),
    };
    tracing_subscriber::registry().with(filter).with(tracing_subscriber::fmt::layer()).with(file).init();
    match problem {
        None => drop(dir.map(|d| FOLDER.set(d))),
        Some(e) => tracing::warn!("no log file: {e}"),
    }

    // A crash in any thread goes to the log, then on as before.
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("crashed: {info}\n{}", std::backtrace::Backtrace::force_capture());
        before(info);
    }));
    tracing::info!("{name} {version} on {} {}", std::env::consts::OS, std::env::consts::ARCH);
}

/// Opens the log folder in Finder or Explorer.
#[tauri::command]
pub fn logs_open() -> CmdResult<()> {
    let dir = FOLDER.get().ok_or("This computer keeps no log files: the log folder could not be made.")?;
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(target_os = "windows")]
    let program = "explorer";
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let program = "xdg-open";
    std::process::Command::new(program)
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("could not open {}: {e}", dir.display()))
}

/// A page's error on one line, cut to a sensible length.
fn tidy(message: &str) -> String {
    let line = message.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(LONGEST) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line,
    }
}

/// An error in one of the app's pages (bridge.js), written to the log.
#[tauri::command]
pub fn log_page_error(window: tauri::WebviewWindow, message: String) {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    if n < MOST_PAGE_ERRORS {
        tracing::error!("page {}: {}", window.label(), tidy(&message));
    } else if n == MOST_PAGE_ERRORS {
        tracing::error!("more page errors, not written");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn a_file_a_day_and_the_oldest_removed() {
        let dir = std::env::temp_dir().join(format!("episco-logs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for n in 0..KEEP + 5 {
            std::fs::write(dir.join(format!("EpiscoPresenter.2020-{:02}-{:02}.log", n / 28 + 1, n % 28 + 1)), "x").unwrap();
        }
        std::fs::write(dir.join("notes.txt"), "mine").unwrap();
        let mut log = daily(&dir, "EpiscoPresenter").unwrap();
        log.write_all(b"started\n").unwrap();
        log.flush().unwrap();
        let logs: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".log"))
            .collect();
        assert!(logs.len() <= KEEP, "{} kept", logs.len());
        assert!(logs.iter().any(|e| std::fs::read_to_string(e.path()).is_ok_and(|t| t == "started\n")));
        assert!(dir.join("notes.txt").is_file(), "other files are left alone");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn page_errors_are_one_short_line() {
        assert_eq!(tidy("a\n  b\tc"), "a b c");
        assert_eq!(tidy(&"é".repeat(LONGEST + 9)).chars().count(), LONGEST + 1);
    }
}
