//! From the planner to the presentation computer, safely.
//!
//! In EpiscoBulletin a service is marked **Ready** (a `ready.json` beside its
//! plan in the shared parish library). EpiscoPresenter never works from the
//! shared folder: it copies each Ready service, with its texts, the pictures
//! and videos it uses and the slide layouts, into this computer's own
//! folder, and works from that copy. A Drive outage, a sync conflict or a
//! late edit cannot change what is on the screens during a service.
//!
//! Every minute (and when asked) the presenter compares the shared and local
//! copies:
//!
//! * **new**: Ready, not on this computer yet → copied.
//! * **updated**: changed in the planner since it was copied → copied again,
//!   unless it is open here or was changed here; then the operator chooses
//!   (Refresh).
//! * **changed_here**: edited on this computer since it was copied.
//! * **copied**: the same in both.
//!
//! "Changed" means any file added, removed, or changed in size or date (a
//! fingerprint of the folder's list), not just a newer date: a file that
//! reaches the shared folder late keeps the date it was saved on the
//! planner's computer, which can be older than files already copied.
//! A service whose plan names texts not yet in the shared folder is
//! reported with `missing` (still on its way), and copied again when they
//! arrive.
//!
//! Services for this weekend (today to the coming Sunday) that are *not*
//! marked Ready are listed too, with no `ready` mark, in case someone forgot
//! to mark them: they are never copied by themselves, but the operator can
//! download one (the same copy as Refresh).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::engine::Engine;
use crate::services::PLAN_FILE;

type CmdResult<T> = Result<T, String>;

/// Emitted with the list of Ready services after each check.
pub const EVENT: &str = "episco://handoff";

const READY_FILE: &str = "ready.json";
const SOURCE_FILE: &str = "source.json";

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Who marked a service Ready, and when (seconds since 1970).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadyMark {
    #[serde(default)]
    pub by: String,
    pub at: u64,
}

pub fn ready_mark(plan: &Path) -> Option<ReadyMark> {
    let dir = plan.parent()?;
    serde_json::from_str(&std::fs::read_to_string(dir.join(READY_FILE)).ok()?).ok()
}

/// EpiscoBulletin: marks a service Ready for the presentation computer, or not.
#[tauri::command]
pub fn service_set_ready(path: PathBuf, ready: bool) -> CmdResult<Option<ReadyMark>> {
    let dir = path.parent().ok_or("bad service path")?;
    let file = dir.join(READY_FILE);
    if !ready {
        if file.exists() {
            std::fs::remove_file(&file).map_err(|e| e.to_string())?;
            crate::drive::mark_changed();
        }
        return Ok(None);
    }
    let mark = ReadyMark { by: crate::storage::settings().name, at: now() };
    std::fs::write(&file, serde_json::to_string_pretty(&mark).map_err(|e| e.to_string())?)
        .map_err(|e| format!("could not save {}: {e}", file.display()))?;
    crate::drive::mark_changed();
    Ok(Some(mark))
}

/// What stands in the way of a service on the presentation computer.
#[derive(Debug, Default, Serialize)]
pub struct ServiceCheck {
    /// Files it uses that are missing, or that only this computer has.
    files: Vec<episco_core::package::ServiceFile>,
    /// Why it can't be opened at all (a text missing or damaged).
    #[serde(skip_serializing_if = "Option::is_none")]
    unreadable: Option<String>,
}

fn check_service(plan: &Path, root: Option<&Path>) -> ServiceCheck {
    let folder = plan.parent().unwrap_or(Path::new(""));
    match episco_core::Service::load_plan(plan) {
        Ok(loaded) => {
            let mut files = episco_core::package::files(&loaded.service, folder, root);
            files.retain(|f| f.problem.is_some());
            ServiceCheck { files, unreadable: None }
        }
        Err(e) => ServiceCheck { files: Vec::new(), unreadable: Some(e.to_string()) },
    }
}

/// EpiscoBulletin: looks for missing files before a service is marked Ready.
/// Apart from the window, as a shared folder can be slow.
#[tauri::command]
pub async fn service_check(app: AppHandle, path: PathBuf) -> CmdResult<ServiceCheck> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = crate::storage::local_root(&app).ok();
        check_service(&path, root.as_deref())
    })
    .await
    .map_err(|e| e.to_string())
}

/// What was copied, kept beside the local copy.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Source {
    /// Newest change in the shared folder when it was copied.
    shared_modified: u64,
    /// Newest change in the local copy right after copying.
    local_modified: u64,
    copied_at: u64,
    /// [`fingerprint`] of the shared folder when it was copied (empty in
    /// copies made before it was kept: those compare dates).
    #[serde(default)]
    shared_print: String,
    /// [`fingerprint`] of the local copy right after copying.
    #[serde(default)]
    local_print: String,
    /// It was opened from a service file (package.rs), which may be newer
    /// than the shared folder: never replaced unless the operator says so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    from_file: bool,
}

/// Which version of the service in the shared folder `dir` holds: its own
/// [`fingerprint`] there, or for an unchanged copy here the one it is of.
pub(crate) fn library_print(dir: &Path) -> String {
    let own = fingerprint(dir);
    match read_source(dir) {
        Some(src) if src.local_print == own => src.shared_print,
        _ => own,
    }
}

fn read_source(dir: &Path) -> Option<Source> {
    serde_json::from_str(&std::fs::read_to_string(dir.join(SOURCE_FILE)).ok()?).ok()
}

/// Notes that the service in `dir` was opened from a service file, made
/// from the version `print` ([`library_print`]). Without this, a Ready
/// service would be copied over it at the next check.
pub(crate) fn came_from_file(dir: &Path, print: &str) -> CmdResult<()> {
    let src = Source {
        shared_modified: 0,
        local_modified: newest(dir),
        copied_at: now(),
        // Never empty: that means a copy made before prints were kept.
        shared_print: if print.is_empty() { "file".into() } else { print.into() },
        local_print: fingerprint(dir),
        from_file: true,
    };
    std::fs::write(dir.join(SOURCE_FILE), serde_json::to_string_pretty(&src).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}

/// Files a service folder may hold that are not part of the service: the
/// Ready and source records, and the files Finder, Explorer, Word and
/// Google Drive leave about.
pub(crate) fn incidental(name: &str) -> bool {
    name == READY_FILE
        || name == SOURCE_FILE
        || name.starts_with('.')
        || name.starts_with("~$")
        || name.ends_with(".tmp")
        || name == "desktop.ini"
        || name == "Thumbs.db"
}

/// Every file in a service folder, with its size and date (seconds), as
/// one string: any file added, removed or changed changes it.
fn fingerprint(dir: &Path) -> String {
    use sha2::Digest;
    let mut lines = Vec::new();
    let mut stack = vec![(dir.to_path_buf(), String::new())];
    while let Some((d, rel)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if incidental(&name) {
                continue;
            }
            let r = if rel.is_empty() { name } else { format!("{rel}/{name}") };
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() {
                stack.push((e.path(), r));
            } else {
                let t = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
                lines.push(format!("{r}\t{}\t{t}\n", m.len()));
            }
        }
    }
    lines.sort();
    let digest = sha2::Sha256::digest(lines.concat().as_bytes());
    digest.iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// The texts a plan names (`file = "liturgies/…"`) that are not in its
/// folder yet: still on their way from the planner's computer.
pub fn missing_files(plan: &Path) -> Vec<String> {
    let Some(dir) = plan.parent() else { return Vec::new() };
    let Ok(v) = std::fs::read_to_string(plan).map(|t| toml::from_str::<toml::Value>(&t)) else { return Vec::new() };
    let Ok(v) = v else { return Vec::new() };
    v.get("cue")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|c| c.get("file").and_then(toml::Value::as_str))
        .filter(|f| !f.starts_with(episco_core::portable::PREFIX) && !Path::new(f).is_absolute() && !f.contains(".."))
        .filter(|f| !dir.join(f).is_file())
        .map(String::from)
        .collect()
}

/// The newest modification time (seconds) of the files in a service folder,
/// leaving out the Ready and source records.
fn newest(dir: &Path) -> u64 {
    let mut best = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            let name = e.file_name();
            if name == READY_FILE || name == SOURCE_FILE {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
            } else if let Some(t) = e.metadata().ok().and_then(|m| m.modified().ok()) {
                best = best.max(t.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
            }
        }
    }
    best
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HandoffState {
    New,
    Copied,
    Updated,
    ChangedHere,
    /// Changed in EpiscoBulletin and here.
    Conflict,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReadyService {
    /// The service's folder name (the same in both places).
    folder: String,
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    time: Option<String>,
    /// None: not marked Ready (listed only for this weekend).
    #[serde(skip_serializing_if = "Option::is_none")]
    ready: Option<ReadyMark>,
    state: HandoffState,
    /// The local plan, once copied.
    #[serde(skip_serializing_if = "Option::is_none")]
    local: Option<PathBuf>,
    /// Texts the plan names that have not reached the shared folder yet.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    missing: Vec<String>,
    /// Saved by a newer version of EpiscoBulletin than this app can read.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    newer: bool,
}

/// Whether a plan was saved in a newer form than this version reads.
fn is_newer(plan: &Path) -> bool {
    std::fs::read_to_string(plan).is_ok_and(|t| episco_core::service::newer_format(&t).is_some())
}

fn local_services(app: &AppHandle) -> CmdResult<PathBuf> {
    // The presenter's data root is always this computer's folder.
    crate::storage::data_dir(app, "services")
}

/// The Ready services in the parish library and how they compare with the
/// copies here.
pub fn status(app: &AppHandle) -> CmdResult<Vec<ReadyService>> {
    let Some(shared) = crate::storage::shared_root() else { return Ok(Vec::new()) };
    Ok(status_in(&shared, &local_services(app)?, Some(&this_weekend())))
}

/// Today to the coming Sunday (just today on a Sunday), as YYYY-MM-DD.
fn this_weekend() -> (String, String) {
    let today: episco_core::calendar::Date =
        crate::library::today().parse().unwrap_or_else(|_| episco_core::calendar::Date::new(2026, 1, 1));
    (today.to_string(), today.next_sunday().to_string())
}

/// A plan's title, date and time, from its own file only (not its texts,
/// which a shared folder may have to download first).
fn plan_header(plan: &Path) -> Option<(String, Option<String>, Option<String>)> {
    #[derive(serde::Deserialize)]
    struct Header {
        #[serde(default)]
        title: String,
        date: Option<String>,
        time: Option<String>,
    }
    let h: Header = toml::from_str(&std::fs::read_to_string(plan).ok()?).ok()?;
    Some((h.title, h.date, h.time))
}

/// [`status`] for a shared library folder and a local services folder;
/// services dated within `weekend` (first, last) are listed even when not
/// marked Ready.
fn status_in(shared: &Path, local: &Path, weekend: Option<&(String, String)>) -> Vec<ReadyService> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(shared.join("services")) else { return out };
    for e in entries.flatten() {
        let dir = e.path();
        let plan = dir.join(PLAN_FILE);
        if !plan.is_file() || e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let ready = ready_mark(&plan);
        let folder = e.file_name().to_string_lossy().to_string();
        let (title, date, time) = plan_header(&plan).unwrap_or_else(|| (folder.clone(), None, None));
        let in_weekend = |(first, last): &(String, String)| date.as_deref().is_some_and(|d| d >= first.as_str() && d <= last.as_str());
        if ready.is_none() && !weekend.is_some_and(in_weekend) {
            continue;
        }
        let here = local.join(&folder);
        let src = read_source(&here);
        let state = match (&src, here.join(PLAN_FILE).is_file()) {
            (_, false) | (None, _) => HandoffState::New,
            (Some(src), true) => {
                let (theirs, ours) = if src.shared_print.is_empty() {
                    (newest(&dir) > src.shared_modified, newest(&here) > src.local_modified)
                } else {
                    (fingerprint(&dir) != src.shared_print, fingerprint(&here) != src.local_print)
                };
                match (theirs, ours) {
                    (true, true) => HandoffState::Conflict,
                    (true, false) if src.from_file => HandoffState::Conflict,
                    (true, false) => HandoffState::Updated,
                    (false, true) => HandoffState::ChangedHere,
                    (false, false) => HandoffState::Copied,
                }
            }
        };
        let local_plan = here.join(PLAN_FILE);
        let missing = missing_files(&plan);
        let newer = is_newer(&plan);
        out.push(ReadyService {
            folder,
            title,
            date,
            time,
            ready,
            state,
            local: local_plan.is_file().then_some(local_plan),
            missing,
            newer,
        });
    }
    out.sort_by(|a, b| a.date.cmp(&b.date).then(a.title.cmp(&b.title)));
    out
}

fn copy_dir(from: &Path, to: &Path) -> CmdResult<()> {
    std::fs::create_dir_all(to).map_err(|e| format!("could not create {}: {e}", to.display()))?;
    for e in std::fs::read_dir(from).map_err(|e| e.to_string())?.flatten() {
        let p = e.path();
        let name = e.file_name();
        if incidental(&name.to_string_lossy()) {
            continue;
        }
        let dest = to.join(&name);
        if p.is_dir() {
            copy_dir(&p, &dest)?;
        } else {
            crate::splash::file(&name.to_string_lossy());
            std::fs::copy(&p, &dest).map_err(|e| format!("could not copy {}: {e}", p.display()))?;
        }
    }
    Ok(())
}

/// `library:…` paths used in a service's files (pictures, videos, backgrounds).
fn library_paths(dir: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&p) else { continue };
            let mut rest = text.as_str();
            while let Some(i) = rest.find(episco_core::portable::PREFIX) {
                let tail = &rest[i + episco_core::portable::PREFIX.len()..];
                // A page of a PDF (`….pdf#page=3`) is the PDF itself.
                let end = tail.find(['"', '\'', ')', '\n', '\r', '#']).unwrap_or(tail.len());
                let rel = tail[..end].trim();
                if !rel.is_empty() && !rel.contains("..") {
                    out.insert(rel.to_string());
                }
                rest = &tail[end..];
            }
        }
    }
    out
}

fn copy_if_newer(from: &Path, to: &Path) -> CmdResult<bool> {
    let modified = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if !from.is_file() || (to.is_file() && modified(to) >= modified(from)) {
        return Ok(false);
    }
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    if let Some(name) = to.file_name() {
        crate::splash::file(&name.to_string_lossy());
    }
    std::fs::copy(from, to).map_err(|e| format!("could not copy {}: {e}", from.display()))?;
    Ok(true)
}

/// Copies a Ready service (and what it uses) to this computer, replacing
/// the local copy. Returns the local plan.
pub fn copy(app: &AppHandle, folder: &str) -> CmdResult<PathBuf> {
    let shared = crate::storage::shared_root().ok_or("the parish library folder cannot be reached")?;
    let local_root = crate::storage::data_root(app)?;
    // The library comes by the change log (sync.rs): bring it up to date
    // first; the hand-off then only fills in anything still on its way.
    let _ = crate::sync::run(app);
    let (plan, layouts) = copy_between(&shared, &local_root, folder, false)?;
    if layouts {
        crate::templates::init(app);
    }
    // The parish details come too (the welcome slide names the parish).
    crate::bulletin::init(app);
    Ok(plan)
}

/// [`copy`] between a shared library folder and this computer's folder.
/// Returns the local plan and whether the slide layouts were updated.
/// With `library` false (the library is kept in step by sync.rs), the
/// pictures and videos it uses are copied only if missing here, and the
/// layouts and parish details are left to the sync.
fn copy_between(shared: &Path, local_root: &Path, folder: &str, library: bool) -> CmdResult<(PathBuf, bool)> {
    if folder.is_empty() || folder.contains(['/', '\\']) || folder.starts_with('.') {
        return Err("bad service folder".into());
    }
    let from = shared.join("services").join(folder);
    if !from.join(PLAN_FILE).is_file() {
        return Err(format!("{folder} is not in the parish library"));
    }
    // One this version can't read would not open: keep the copy here (if any).
    if is_newer(&from.join(PLAN_FILE)) {
        return Err("This service was saved by a newer version of EpiscoBulletin than this computer can read. \
                    Update EpiscoPresenter here: ⚙ Settings → Updates…"
            .into());
    }
    // A plan whose texts are still on their way would not open: keep the
    // copy here (if any) until they arrive.
    let missing = missing_files(&from.join(PLAN_FILE));
    if !missing.is_empty() {
        return Err(format!(
            "Not all of this service has reached the shared folder yet ({} still on its way: {}). \
             On the EpiscoBulletin computer, check that it is online and that Google Drive has finished.",
            missing.len(),
            missing.join(", ")
        ));
    }
    let to = local_root.join("services").join(folder);
    // Copy beside, then swap, so a failed copy leaves the old one intact.
    let tmp = to.with_extension("incoming");
    let _ = std::fs::remove_dir_all(&tmp);
    copy_dir(&from, &tmp)?;
    for rel in library_paths(&tmp) {
        let to = local_root.join(&rel);
        if library || !to.is_file() {
            copy_if_newer(&shared.join(&rel), &to)?;
        }
    }
    let mut layouts = false;
    if library {
        // The slide layouts go with the services.
        layouts = copy_if_newer(&shared.join("layouts.json"), &local_root.join("layouts.json"))?;
        // The parish details too (service times, clergy, the bulletin's back page).
        copy_if_newer(&shared.join("parish.json"), &local_root.join("parish.json"))?;
    }
    let _ = std::fs::remove_dir_all(&to);
    std::fs::rename(&tmp, &to).map_err(|e| format!("could not replace {}: {e}", to.display()))?;
    let src = Source {
        shared_modified: newest(&from),
        local_modified: newest(&to),
        copied_at: now(),
        shared_print: fingerprint(&from),
        local_print: fingerprint(&to),
        from_file: false,
    };
    std::fs::write(to.join(SOURCE_FILE), serde_json::to_string_pretty(&src).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    Ok((to.join(PLAN_FILE), layouts))
}

/// The local plan open in the engine, if any.
fn open_plan(app: &AppHandle) -> Option<PathBuf> {
    app.try_state::<Engine>()?.service()?.plan_path.clone()
}

/// Copies new Ready services and quiet updates, then tells the windows.
pub fn check(app: &AppHandle) {
    let Ok(list) = status(app) else { return };
    let open = open_plan(app);
    let mut changed = false;
    for s in &list {
        let is_open = open.is_some() && open == s.local;
        // A service not marked Ready is only ever copied when asked.
        let copy_now = s.ready.is_some()
            && s.missing.is_empty()
            && !s.newer
            && match s.state {
                HandoffState::New => true,
                HandoffState::Updated => !is_open,
                _ => false,
            };
        if copy_now {
            match copy(app, &s.folder) {
                Ok(_) => changed = true,
                Err(e) => tracing::warn!("could not copy {}: {e}", s.folder),
            }
        }
    }
    let list = if changed { status(app).unwrap_or(list) } else { list };
    let _ = app.emit(EVENT, &list);
}

/// Checks every minute in the background.
pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || loop {
        check(&app);
        std::thread::sleep(Duration::from_secs(60));
    });
}

/// The Ready services and their state (checks now). Run apart from the
/// window: copying from a slow shared folder can take a while.
#[tauri::command]
pub async fn handoff_status(app: AppHandle) -> CmdResult<Vec<ReadyService>> {
    tauri::async_runtime::spawn_blocking(move || {
        check(&app);
        status(&app)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Copies a service again (Refresh), or for the first time one not marked
/// Ready (Download), and reopens it if it is open.
#[tauri::command]
pub fn handoff_refresh(app: AppHandle, engine: State<'_, Engine>, folder: String) -> CmdResult<PathBuf> {
    let open = open_plan(&app);
    let plan = copy(&app, &folder)?;
    if open.as_deref() == Some(plan.as_path()) {
        let loaded = episco_core::Service::load_plan(&plan).map_err(|e| e.to_string())?;
        engine.load_service(Some(loaded.service))?;
    }
    let _ = app.emit(EVENT, status(&app).unwrap_or_default());
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_library_paths_and_newest_files() {
        let dir = std::env::temp_dir().join(format!("episco-handoff-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("liturgies")).unwrap();
        std::fs::write(
            dir.join("service.toml"),
            "[[cue]]\nfile = \"liturgies/a.ewm\"\n[cue.sanctuary]\nbackground = \"library:backgrounds/glass.jpg\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("liturgies/a.ewm"),
            "---\ntitle: A\nmedia: library:media/Psalm 23.mp4\n---\n![Antiphon](library:media/antiphon.png)\n\n---\n\n![Slide 2](library:media/talk.pdf#page=2){full}\n",
        )
        .unwrap();
        std::fs::write(dir.join(READY_FILE), "{\"at\": 1}").unwrap();
        let paths: Vec<String> = library_paths(&dir).into_iter().collect();
        assert_eq!(paths, ["backgrounds/glass.jpg", "media/Psalm 23.mp4", "media/antiphon.png", "media/talk.pdf"]);
        assert!(newest(&dir) > 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_service_opened_from_a_file_is_not_replaced_by_itself() {
        let base = std::env::temp_dir().join(format!("episco-fromfile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (shared, local) = (base.join("shared"), base.join("local/services"));
        let (theirs, ours) = (shared.join("services/one"), local.join("one"));
        for d in [&theirs, &ours] {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join(PLAN_FILE), "title = \"T\"\n").unwrap();
        }
        service_set_ready(theirs.join(PLAN_FILE), true).unwrap();
        let state = || status_in(&shared, &local, None)[0].state;
        assert_eq!(state(), HandoffState::New, "copied over, without the note");
        came_from_file(&ours, &library_print(&theirs)).unwrap();
        assert_eq!(state(), HandoffState::Copied);
        assert_eq!(library_print(&ours), fingerprint(&theirs), "saved again here, it is still that version");
        // The shared folder has another version, older or newer.
        std::fs::write(theirs.join(PLAN_FILE), "title = \"Other\"\n").unwrap();
        assert_eq!(state(), HandoffState::Conflict, "the operator chooses");
        came_from_file(&ours, "").unwrap();
        assert_eq!(state(), HandoffState::Conflict);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_service_is_checked_before_it_is_ready() {
        let base = std::env::temp_dir().join(format!("episco-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let svc = base.join("services/one");
        std::fs::create_dir_all(svc.join("liturgies")).unwrap();
        std::fs::create_dir_all(base.join("media")).unwrap();
        let plan = svc.join(PLAN_FILE);
        std::fs::write(&plan, "title = \"T\"\n\n[[cue]]\nfile = \"liturgies/a.ewm\"\n").unwrap();
        // A text is missing: it can't be opened.
        assert!(check_service(&plan, Some(&base)).unreadable.unwrap().contains("a.ewm"));
        std::fs::write(svc.join("liturgies/a.ewm"), "---\ntitle: A\n---\n![P](library:media/p.png)\n").unwrap();
        let c = check_service(&plan, Some(&base));
        assert!(c.unreadable.is_none());
        assert_eq!(c.files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["library:media/p.png"]);
        std::fs::write(base.join("media/p.png"), "x").unwrap();
        assert!(check_service(&plan, Some(&base)).files.is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn ready_services_are_copied_updated_and_kept_safe() {
        let base = std::env::temp_dir().join(format!("episco-handoff-flow-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (shared, local) = (base.join("Drive/Parish Library"), base.join("local"));
        let svc = shared.join("services/2026-11-15-proper-28");
        std::fs::create_dir_all(svc.join("liturgies")).unwrap();
        std::fs::create_dir_all(shared.join("media")).unwrap();
        std::fs::create_dir_all(local.join("services")).unwrap();
        std::fs::write(shared.join("media/antiphon.png"), b"png").unwrap();
        std::fs::write(shared.join("layouts.json"), "{}").unwrap();
        std::fs::write(
            svc.join("liturgies/psalm.ewm"),
            "---\ntitle: Psalm 123\ntype: psalm\n---\n![Antiphon](library:media/antiphon.png)\n",
        )
        .unwrap();
        std::fs::write(
            svc.join(PLAN_FILE),
            "title = \"Proper 28\"\ndate = \"2026-11-15\"\n\n[[cue]]\nfile = \"liturgies/psalm.ewm\"\n",
        )
        .unwrap();
        let state = |l: &Path| status_in(&shared, &l.join("services"), None).first().map(|s| s.state);

        // Not Ready: nothing to copy.
        assert!(status_in(&shared, &local.join("services"), None).is_empty());
        // Marked Ready in the planner.
        service_set_ready(svc.join(PLAN_FILE), true).unwrap();
        assert_eq!(state(&local), Some(HandoffState::New));
        let (plan, layouts) = copy_between(&shared, &local, "2026-11-15-proper-28", true).unwrap();
        assert!(plan.is_file() && layouts);
        assert!(local.join("media/antiphon.png").is_file(), "the pictures it uses come too");
        assert!(!plan.parent().unwrap().join(READY_FILE).exists());
        assert_eq!(state(&local), Some(HandoffState::Copied));
        let loaded = episco_core::Service::load_plan(&plan).unwrap();
        assert_eq!(loaded.service.title, "Proper 28");

        // Changed in EpiscoBulletin later.
        std::thread::sleep(Duration::from_millis(1100));
        std::fs::write(svc.join("liturgies/psalm.ewm"), "---\ntitle: Psalm 123 (changed)\ntype: psalm\n---\n").unwrap();
        assert_eq!(state(&local), Some(HandoffState::Updated));
        // …and here too: the operator chooses.
        std::fs::write(plan.parent().unwrap().join("liturgies/psalm.ewm"), "---\ntitle: Local edit\n---\n").unwrap();
        assert_eq!(state(&local), Some(HandoffState::Conflict));
        // Refresh takes the EpiscoBulletin version.
        copy_between(&shared, &local, "2026-11-15-proper-28", true).unwrap();
        assert_eq!(state(&local), Some(HandoffState::Copied));
        let text = std::fs::read_to_string(plan.parent().unwrap().join("liturgies/psalm.ewm")).unwrap();
        assert!(text.contains("(changed)"));

        // A text that reaches the shared folder late, dated before what was
        // copied (Google Drive keeps the date it was saved on the planner's
        // computer), still counts as a change.
        let late = svc.join("liturgies/collect.ewm");
        std::fs::write(&late, "---\ntitle: Collect\n---\n").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&late)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(86_400))
            .unwrap();
        assert_eq!(state(&local), Some(HandoffState::Updated));
        copy_between(&shared, &local, "2026-11-15-proper-28", true).unwrap();
        assert_eq!(state(&local), Some(HandoffState::Copied));
        assert!(plan.parent().unwrap().join("liturgies/collect.ewm").is_file());
        // …and so does one removed, and Finder's files do not.
        std::fs::remove_file(&late).unwrap();
        assert_eq!(state(&local), Some(HandoffState::Updated));
        copy_between(&shared, &local, "2026-11-15-proper-28", true).unwrap();
        std::fs::write(svc.join(".DS_Store"), "x").unwrap();
        std::fs::write(plan.parent().unwrap().join(".DS_Store"), "x").unwrap();
        assert_eq!(state(&local), Some(HandoffState::Copied));

        // A plan naming a text that has not arrived says so.
        let first = |l: &Path| status_in(&shared, &l.join("services"), None).into_iter().next().unwrap();
        assert!(first(&local).missing.is_empty());
        std::fs::write(
            svc.join(PLAN_FILE),
            "title = \"Proper 28\"\ndate = \"2026-11-15\"\n\n[[cue]]\nfile = \"liturgies/psalm.ewm\"\n\n[[cue]]\nfile = \"liturgies/gospel.ewm\"\n",
        )
        .unwrap();
        assert_eq!(first(&local).missing, ["liturgies/gospel.ewm"]);
        let err = copy_between(&shared, &local, "2026-11-15-proper-28", true).unwrap_err();
        assert!(err.contains("liturgies/gospel.ewm"), "{err}");
        assert!(plan.is_file(), "the copy here is kept");
        std::fs::write(svc.join("liturgies/gospel.ewm"), "---\ntitle: Gospel\n---\n").unwrap();
        assert!(first(&local).missing.is_empty());

        // A later save in a form this version can't read: the copy stays.
        let good = std::fs::read_to_string(svc.join(PLAN_FILE)).unwrap();
        std::fs::write(svc.join(PLAN_FILE), format!("format = 99\n{good}")).unwrap();
        assert!(first(&local).newer);
        assert!(copy_between(&shared, &local, "2026-11-15-proper-28", true).unwrap_err().contains("newer version"));
        assert!(episco_core::Service::load_plan(&plan).is_ok(), "the copy here still opens");
        std::fs::write(svc.join(PLAN_FILE), good).unwrap();
        assert!(!first(&local).newer);

        // Unmarking stops it being offered (the copy here stays).
        service_set_ready(svc.join(PLAN_FILE), false).unwrap();
        assert!(status_in(&shared, &local.join("services"), None).is_empty());
        assert!(plan.is_file());
        assert!(copy_between(&shared, &local, "../x", true).is_err());

        // Not Ready but this weekend: listed, with no mark, to be downloaded.
        let weekend = ("2026-11-13".to_string(), "2026-11-15".to_string());
        let list = status_in(&shared, &local.join("services"), Some(&weekend));
        assert_eq!(list.len(), 1);
        assert!(list[0].ready.is_none());
        let later = ("2026-11-20".to_string(), "2026-11-22".to_string());
        assert!(status_in(&shared, &local.join("services"), Some(&later)).is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }
}
