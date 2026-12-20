//! The parish library on this computer, kept in step with the shared
//! parish library folder by a change log.
//!
//! Each computer keeps its own copy of the library (library items and
//! hymns, media, backgrounds, the Bible file, slide layouts and the parish
//! details) and works from it, which is quick even when the shared folder
//! is a Google Drive folder that downloads files only when they are read.
//!
//! The shared folder holds a change log per computer
//! (`change-log/<computer>.jsonl`): one line for each file it added,
//! changed or removed. Every 15 seconds, soon after a save here, and at
//! start-up the app:
//!
//! 1. reads the lines the other computers have added since it last looked,
//!    and copies those files here (or removes them);
//! 2. looks for files changed here since the last time (a quick look at
//!    this computer's own folder), copies them to the shared folder and
//!    adds a line for each to its own log.
//!
//! The first time (or with a new shared folder) it compares the two folders
//! file by file instead: a file on one side only is copied to the other,
//! and where both have one the newer wins.
//!
//! Google Drive's conflict copies (`name (1).ewm` beside `name.ewm`) are
//! left alone.
//!
//! A GitHub repository needs no change log ([`sync_repo`]): its copy on this
//! disk (github.rs) takes each commit whole and already says who changed
//! what, so the two folders are compared directly instead, both ways,
//! removals included.
//!
//! Services and templates are not copied: they stay in the shared folder
//! (EpiscoPresenter takes its services from there when they are Ready).

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

type CmdResult<T> = Result<T, String>;

/// The folders kept in step.
const DIRS: [&str; 5] = ["library", "media", "music", "backgrounds", "bible"];
/// The files at the top of the library kept in step.
const FILES: [&str; 5] =
    ["layouts.json", "layouts-default.json", "parish.json", "gospel-music.json", crate::prayer_list::FILE];
/// The change logs, in the shared folder.
const LOG_DIR: &str = "change-log";
const STATE_FILE: &str = "library-sync.json";

/// Whether a top-level name (`"media"`, `"layouts.json"`) is kept on this
/// computer and in step with the shared folder.
pub fn is_synced(name: &str) -> bool {
    DIRS.contains(&name) || FILES.contains(&name) || name.starts_with("parish-logo.")
}

/// A file's modification time (ns) and size.
type Stamp = (u128, u64);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct State {
    /// This computer's log name.
    id: String,
    /// The shared folder this state is for.
    shared: Option<PathBuf>,
    /// The first comparison is done.
    ready: bool,
    /// The files here, as they were after the last sync.
    files: BTreeMap<String, Stamp>,
    /// How many lines of each other computer's log are done.
    read: BTreeMap<String, usize>,
    /// The files in the shared folder as last looked through (only for a
    /// copy on this disk, see [`Sides::catch_up`]): one whose stamp moved
    /// since was changed there, with or without a log line.
    #[serde(default)]
    theirs: BTreeMap<String, Stamp>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Op {
    Put,
    Del,
}

/// One line of a change log.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Change {
    /// When (seconds since 1970).
    t: u64,
    op: Op,
    /// Relative to the library folder, with `/`.
    path: String,
    #[serde(default)]
    size: u64,
    /// Who (the name set with the library folder).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    by: String,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn stamp_of(m: &std::fs::Metadata) -> Stamp {
    let t = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_nanos());
    (t.unwrap_or(0), m.len())
}

fn hidden(name: &str) -> bool {
    name.starts_with('.') || name.starts_with('~') || name == "desktop.ini" || name.starts_with("Icon\r")
}

/// Every kept file under `root`: relative path → stamp. Only looks at
/// names and dates (no contents are read).
fn walk(root: &Path) -> BTreeMap<String, Stamp> {
    let mut out = BTreeMap::new();
    let Ok(entries) = std::fs::read_dir(root) else { return out };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if hidden(&name) || !is_synced(&name) {
            continue;
        }
        let Ok(m) = e.metadata() else { continue };
        if m.is_file() {
            out.insert(name, stamp_of(&m));
        } else if m.is_dir() {
            let mut stack = vec![(e.path(), name)];
            while let Some((dir, rel)) = stack.pop() {
                let Ok(entries) = std::fs::read_dir(&dir) else { continue };
                for e in entries.flatten() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if hidden(&name) {
                        continue;
                    }
                    let Ok(m) = e.metadata() else { continue };
                    let rel = format!("{rel}/{name}");
                    if m.is_dir() {
                        stack.push((e.path(), rel));
                    } else if m.is_file() {
                        out.insert(rel, stamp_of(&m));
                    }
                }
            }
        }
    }
    let copies: Vec<String> = out.keys().filter(|k| conflict_copy(k, &out)).cloned().collect();
    for k in copies {
        out.remove(&k);
    }
    out
}

/// Google Drive's (and Dropbox's) copy of a file two computers changed at
/// once: `name (1).ewm` beside `name.ewm`. Not kept in step: the library
/// would show the item twice.
fn conflict_copy(rel: &str, all: &BTreeMap<String, Stamp>) -> bool {
    let (dir, name) = rel.rsplit_once('/').map(|(d, n)| (Some(d), n)).unwrap_or((None, rel));
    let (stem, ext) = name.rsplit_once('.').map(|(s, e)| (s, Some(e))).unwrap_or((name, None));
    let Some(open) = stem.rfind(" (") else { return false };
    let n = &stem[open + 2..];
    if !n.ends_with(')') || n.len() < 2 || !n[..n.len() - 1].chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let base = &stem[..open];
    let original = match (dir, ext) {
        (Some(d), Some(e)) => format!("{d}/{base}.{e}"),
        (Some(d), None) => format!("{d}/{base}"),
        (None, Some(e)) => format!("{base}.{e}"),
        (None, None) => base.to_string(),
    };
    all.contains_key(&original)
}

/// A relative path from a log, if it is a kept file and stays inside.
fn safe(rel: &str) -> Option<PathBuf> {
    let parts: Vec<&str> = rel.split('/').collect();
    let ok = parts.first().is_some_and(|p| is_synced(p))
        && parts.iter().all(|p| !p.is_empty() && *p != "." && *p != ".." && !p.contains('\\') && !p.contains(':'));
    ok.then(|| parts.iter().collect())
}

/// Copies a file, making its folder, by way of a temporary file so a reader
/// never sees half of it.
fn copy(from: &Path, to: &Path) -> CmdResult<()> {
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    }
    if let Some(name) = to.file_name() {
        crate::splash::file(&name.to_string_lossy());
    }
    let tmp = to.with_extension("episco-part");
    std::fs::copy(from, &tmp).map_err(|e| format!("could not copy {}: {e}", from.display()))?;
    std::fs::rename(&tmp, to).map_err(|e| format!("could not replace {}: {e}", to.display()))
}

fn same_contents(a: &Path, b: &Path) -> bool {
    matches!((std::fs::read(a), std::fs::read(b)), (Ok(x), Ok(y)) if x == y)
}

/// One computer's view: its own folder, the shared one, who it is.
struct Sides<'a> {
    local: &'a Path,
    shared: &'a Path,
    by: &'a str,
}

impl Sides<'_> {
    fn log_file(&self, id: &str) -> PathBuf {
        self.shared.join(LOG_DIR).join(format!("{id}.jsonl"))
    }

    fn local_stamp(&self, rel: &str) -> Option<Stamp> {
        std::fs::metadata(self.local.join(safe(rel)?)).ok().filter(|m| m.is_file()).map(|m| stamp_of(&m))
    }

    /// Adds lines to this computer's log.
    fn log(&self, id: &str, changes: &[Change]) -> CmdResult<()> {
        if changes.is_empty() {
            return Ok(());
        }
        let file = self.log_file(id);
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&file).map_err(|e| e.to_string())?;
        let mut text = String::new();
        for c in changes {
            text.push_str(&serde_json::to_string(c).map_err(|e| e.to_string())?);
            text.push('\n');
        }
        f.write_all(text.as_bytes()).map_err(|e| e.to_string())
    }

    /// The other computers' logs: name → lines.
    fn other_logs(&self, id: &str) -> BTreeMap<String, Vec<String>> {
        let mut out = BTreeMap::new();
        let Ok(entries) = std::fs::read_dir(self.shared.join(LOG_DIR)) else { return out };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(other) = name.strip_suffix(".jsonl") else { continue };
            if other == id || hidden(&name) {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(e.path()) {
                // A last line still being written (no newline yet) waits.
                let complete = text.rfind('\n').map(|i| &text[..i]).unwrap_or("");
                out.insert(other.to_string(), complete.lines().map(String::from).collect());
            }
        }
        out
    }

    /// The first time: both folders compared file by file. `log`: write
    /// what was sent to this computer's change log (not for GitHub).
    fn reconcile(&self, st: &mut State, log: bool) -> CmdResult<bool> {
        let (theirs, ours) = (walk(self.shared), walk(self.local));
        let mut changed = false;
        let mut sent = Vec::new();
        let paths: Vec<String> =
            theirs.keys().chain(ours.keys()).cloned().collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        for rel in paths {
            let Some(p) = safe(&rel) else { continue };
            let (s, l) = (self.shared.join(&p), self.local.join(&p));
            let take = |changed: &mut bool| -> CmdResult<()> {
                copy(&s, &l)?;
                *changed = true;
                Ok(())
            };
            match (theirs.get(&rel), ours.get(&rel)) {
                (Some(_), None) => take(&mut changed)?,
                (None, Some(stamp)) => {
                    copy(&l, &s)?;
                    sent.push(Change { t: now(), op: Op::Put, path: rel.clone(), size: stamp.1, by: self.by.into() });
                }
                (Some(a), Some(b)) if a.1 != b.1 || !same_contents(&s, &l) => {
                    if a.0 > b.0 {
                        take(&mut changed)?;
                    } else {
                        copy(&l, &s)?;
                        sent.push(Change { t: now(), op: Op::Put, path: rel.clone(), size: b.1, by: self.by.into() });
                    }
                }
                _ => {}
            }
            if let Some(stamp) = self.local_stamp(&rel) {
                st.files.insert(rel, stamp);
            }
        }
        if log {
            self.log(&st.id, &sent)?;
        }
        // Everything the logs say so far is in the comparison.
        st.read = self.other_logs(&st.id).into_iter().map(|(k, v)| (k, v.len())).collect();
        st.theirs = walk(self.shared);
        st.ready = true;
        Ok(changed)
    }

    /// The other computers' changes since last time. Returns whether any
    /// file here changed, and how many files are still on their way.
    /// `whole`: the shared folder is a copy on this disk, looked through
    /// afterwards ([`Sides::catch_up`]).
    fn pull(&self, st: &mut State, whole: bool) -> (bool, usize) {
        let mut changed = false;
        let mut waiting = 0;
        for (log, lines) in self.other_logs(&st.id) {
            let mut done = st.read.get(&log).copied().unwrap_or(0).min(lines.len());
            for line in &lines[done..] {
                let Ok(c) = serde_json::from_str::<Change>(line) else {
                    done += 1;
                    continue;
                };
                let Some(p) = safe(&c.path) else {
                    done += 1;
                    continue;
                };
                let (s, l) = (self.shared.join(&p), self.local.join(&p));
                // Changed here since the last sync, after that change: ours wins
                // (it goes to the shared folder next).
                let ours_newer = match (self.local_stamp(&c.path), st.files.get(&c.path)) {
                    (Some(now), Some(then)) => now != *then && now.0 / 1_000_000_000 > u128::from(c.t),
                    (Some(_), None) => true,
                    _ => false,
                };
                match c.op {
                    Op::Put if ours_newer => {}
                    Op::Put => {
                        // The file itself may still be on its way (Google Drive):
                        // wait for it, and for the rest of this log after it.
                        let arrived = std::fs::metadata(&s).ok().filter(|m| m.is_file()).map(|m| m.len());
                        if arrived != Some(c.size) {
                            // A shared folder holds only a file's newest
                            // version: if this log names the file again
                            // later, the version this line means is gone for
                            // good, and waiting for it would hold back every
                            // line after it. A copy on this disk (GitHub's)
                            // is looked through next, and its files compared
                            // whatever the logs say: nothing to wait for.
                            let again = lines[done + 1..]
                                .iter()
                                .filter_map(|l| serde_json::from_str::<Change>(l).ok())
                                .any(|n| n.path == c.path);
                            if again || whole {
                                done += 1;
                                continue;
                            }
                            waiting += lines.len() - done;
                            break;
                        }
                        if copy(&s, &l).is_err() {
                            break;
                        }
                        changed = true;
                        if let Some(stamp) = self.local_stamp(&c.path) {
                            st.files.insert(c.path.clone(), stamp);
                        }
                    }
                    Op::Del if ours_newer => {}
                    Op::Del => {
                        if l.is_file() {
                            let _ = std::fs::remove_file(&l);
                            changed = true;
                        }
                        st.files.remove(&c.path);
                    }
                }
                done += 1;
            }
            st.read.insert(log, done);
        }
        (changed, waiting)
    }

    /// Files in the shared folder that came or changed with no change log
    /// line saying so: put there some other way (e.g. a library pushed to
    /// the GitHub repository by hand, or edited on github.com), or a newer
    /// version than the log line [`Sides::pull`] skipped. Only for a shared
    /// folder that is a copy on this disk (GitHub's, or Google Drive's
    /// reached by the app), which is quick to look through; a file whose
    /// date and size there are as last time is not read. A file new to
    /// this computer is taken, and so is one changed there and not here
    /// since the last sync (one changed here too: ours goes up next). A file
    /// this computer had and removed is not taken back. Returns whether any
    /// file came here.
    fn catch_up(&self, st: &mut State) -> CmdResult<bool> {
        let ours = walk(self.local);
        let theirs = walk(self.shared);
        let mut changed = false;
        for (rel, there) in &theirs {
            if st.theirs.get(rel) == Some(there) {
                continue;
            }
            let Some(p) = safe(rel) else { continue };
            let (s, l) = (self.shared.join(&p), self.local.join(&p));
            let take = match (ours.get(rel), st.files.get(rel)) {
                // New to this computer.
                (None, None) => true,
                // Removed here (the removal goes next), or added here and
                // not sent yet: ours goes up.
                (None, Some(_)) | (Some(_), None) => false,
                // Changed there, not here.
                (Some(here), Some(then)) => here == then && (here.1 != there.1 || !same_contents(&s, &l)),
            };
            if take {
                copy(&s, &l)?;
                if let Some(stamp) = self.local_stamp(rel) {
                    st.files.insert(rel.clone(), stamp);
                }
                changed = true;
            }
            st.theirs.insert(rel.clone(), *there);
        }
        st.theirs.retain(|rel, _| theirs.contains_key(rel));
        Ok(changed)
    }

    /// GitHub's copy of the repository and this computer's library, compared
    /// directly (no change log): each side's files as they are now against
    /// how they were after the last sync. A file changed on one side only
    /// goes to the other, removals too; changed on both, this computer's
    /// goes up and theirs is kept in `.conflicts` beside the repository's
    /// copy (never sent), as github.rs does. Returns whether any file here
    /// changed, and how many files went to the shared folder.
    fn direct(&self, st: &mut State) -> CmdResult<(bool, usize)> {
        let (ours, theirs) = (walk(self.local), walk(self.shared));
        let mut changed = false;
        let mut sent = 0;
        let paths: std::collections::BTreeSet<String> =
            ours.keys().chain(theirs.keys()).chain(st.files.keys()).chain(st.theirs.keys()).cloned().collect();
        let aside = self.shared.join(".conflicts").join(now().to_string());
        for rel in paths {
            let Some(p) = safe(&rel) else { continue };
            let (s, l) = (self.shared.join(&p), self.local.join(&p));
            let (here, there) = (ours.get(&rel), theirs.get(&rel));
            let ours_moved = here != st.files.get(&rel);
            let theirs_moved = there != st.theirs.get(&rel);
            let same = |a: &Stamp, b: &Stamp| a.1 == b.1 && same_contents(&s, &l);
            match (here, there) {
                _ if !ours_moved && !theirs_moved => {}
                (Some(a), Some(b)) if same(a, b) => {}
                // Theirs: changed there only, or removed here but changed there
                // (a change is not lost to a removal).
                (_, Some(_)) if !ours_moved || (here.is_none() && theirs_moved) => {
                    copy(&s, &l)?;
                    changed = true;
                }
                // Removed there, not changed here.
                (Some(_), None) if !ours_moved => {
                    let _ = std::fs::remove_file(&l);
                    changed = true;
                }
                // Ours: changed here (if also there, theirs is put aside).
                (Some(_), _) => {
                    if theirs_moved && there.is_some() {
                        let keep = aside.join(&p);
                        if let Some(d) = keep.parent() {
                            let _ = std::fs::create_dir_all(d);
                        }
                        let _ = std::fs::copy(&s, &keep);
                        tracing::warn!("{rel} changed here and on another computer: theirs kept in {}", keep.display());
                    }
                    copy(&l, &s)?;
                    sent += 1;
                }
                // Removed here, not changed there.
                (None, Some(_)) => {
                    let _ = std::fs::remove_file(&s);
                    sent += 1;
                }
                (None, None) => {}
            }
            match self.local_stamp(&rel) {
                Some(stamp) => st.files.insert(rel.clone(), stamp),
                None => st.files.remove(&rel),
            };
            match std::fs::metadata(&s).ok().filter(|m| m.is_file()) {
                Some(m) => st.theirs.insert(rel, stamp_of(&m)),
                None => st.theirs.remove(&rel),
            };
        }
        Ok((changed, sent))
    }

    /// This computer's changes since last time, to the shared folder.
    /// Returns how many files it sent (or removed).
    fn push(&self, st: &mut State) -> CmdResult<usize> {
        let ours = walk(self.local);
        let mut sent = Vec::new();
        for (rel, stamp) in &ours {
            if st.files.get(rel) == Some(stamp) {
                continue;
            }
            let Some(p) = safe(rel) else { continue };
            copy(&self.local.join(&p), &self.shared.join(&p))?;
            sent.push(Change { t: now(), op: Op::Put, path: rel.clone(), size: stamp.1, by: self.by.into() });
            st.files.insert(rel.clone(), *stamp);
        }
        let gone: Vec<String> = st.files.keys().filter(|k| !ours.contains_key(*k)).cloned().collect();
        for rel in gone {
            if let Some(p) = safe(&rel) {
                let s = self.shared.join(p);
                if s.is_file() {
                    let _ = std::fs::remove_file(&s);
                }
            }
            sent.push(Change { t: now(), op: Op::Del, path: rel.clone(), size: 0, by: self.by.into() });
            st.files.remove(&rel);
        }
        self.log(&st.id, &sent)?;
        Ok(sent.len())
    }
}

/// A name for this computer's log: random enough, readable enough.
fn new_id(by: &str) -> String {
    let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
        ^ u128::from(std::process::id());
    let who: String = by.chars().filter(|c| c.is_ascii_alphanumeric()).take(16).collect::<String>().to_lowercase();
    let app = if crate::storage::is_presenter() { "presenter" } else { "planner" };
    format!("{}{app}-{:x}", if who.is_empty() { String::new() } else { format!("{who}-") }, n & 0xffff_ffff_ffff)
}

/// Brings this computer's library and the shared folder into step (see the
/// module notes). Returns whether anything here changed. `whole`: the
/// shared folder is a copy on this disk, looked through each time for files
/// no log names (see [`Sides::catch_up`]).
fn sync_folders(local: &Path, shared: &Path, by: &str, st: &mut State, whole: bool) -> CmdResult<(bool, usize)> {
    if st.id.is_empty() {
        st.id = new_id(by);
    }
    if st.shared.as_deref() != Some(shared) {
        *st = State { id: std::mem::take(&mut st.id), shared: Some(shared.to_path_buf()), ..Default::default() };
    }
    std::fs::create_dir_all(local).map_err(|e| e.to_string())?;
    let sides = Sides { local, shared, by };
    // No mark of a first copy here (a new copy, or one removed): compare the
    // folders again rather than take the missing files as removed.
    let marker = local.join(crate::storage::COPY_MADE);
    if !st.ready || !marker.is_file() {
        st.ready = false;
        st.files.clear();
        let changed = sides.reconcile(st, true)?;
        let _ = std::fs::write(&marker, "");
        return Ok((changed, 0));
    }
    let (mut changed, waiting) = sides.pull(st, whole);
    if whole {
        changed |= sides.catch_up(st)?;
    }
    if sides.push(st)? > 0 {
        sent_on();
    }
    Ok((changed, waiting))
}

/// [`sync_folders`] for a GitHub repository's copy on this disk: no change
/// log is read or written (see [`Sides::direct`]).
fn sync_repo(local: &Path, shared: &Path, by: &str, st: &mut State) -> CmdResult<(bool, usize)> {
    if st.shared.as_deref() != Some(shared) {
        *st = State { id: std::mem::take(&mut st.id), shared: Some(shared.to_path_buf()), ..Default::default() };
    }
    std::fs::create_dir_all(local).map_err(|e| e.to_string())?;
    let sides = Sides { local, shared, by };
    let marker = local.join(crate::storage::COPY_MADE);
    // The repository's copy emptied (removed, or made afresh): compare
    // again rather than take every file as removed there.
    let emptied = !st.theirs.is_empty() && walk(shared).is_empty();
    if !st.ready || !marker.is_file() || emptied {
        st.ready = false;
        st.files.clear();
        let changed = sides.reconcile(st, false)?;
        let _ = std::fs::write(&marker, "");
        if !walk(local).is_empty() {
            sent_on();
        }
        return Ok((changed, 0));
    }
    let (changed, sent) = sides.direct(st)?;
    if sent > 0 {
        sent_on();
    }
    Ok((changed, 0))
}

/// Emitted when files of the library came from another computer (the
/// Library's lists refresh; nothing else changes on screen).
pub const LIBRARY_EVENT: &str = "episco://library";

/// Only one sync at a time.
static RUNNING: Mutex<()> = Mutex::new(());

/// How the last sync went, for the Library's status line.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SyncStatus {
    /// A shared folder is chosen.
    pub shared: bool,
    /// When the last sync finished (seconds since 1970), if one has.
    pub at: Option<u64>,
    /// Why it failed (e.g. the shared folder cannot be reached).
    pub error: Option<String>,
    /// Files another computer saved that are still on their way here.
    pub waiting: usize,
}

static STATUS: Mutex<SyncStatus> = Mutex::new(SyncStatus { shared: false, at: None, error: None, waiting: 0 });

/// Syncs now, if a shared folder is chosen and reachable. Tells the windows
/// (and reloads the layouts and parish details) when files here changed.
pub fn run(app: &AppHandle) -> CmdResult<bool> {
    let result = run_once(app);
    let mut status = STATUS.lock().unwrap_or_else(|e| e.into_inner());
    status.shared = crate::storage::shared_root().is_some();
    match &result {
        Ok((_, waiting)) => {
            status.at = Some(now());
            status.error = None;
            status.waiting = *waiting;
        }
        Err(e) => status.error = Some(e.clone()),
    }
    result.map(|(changed, _)| changed)
}

fn run_once(app: &AppHandle) -> CmdResult<(bool, usize)> {
    let Some(shared) = crate::storage::shared_root() else { return Ok((false, 0)) };
    let _one = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
    let local = crate::storage::copy_root(app)?;
    let state_file = app.path().app_local_data_dir().map_err(|e| e.to_string())?.join(STATE_FILE);
    let first = !local.join(crate::storage::COPY_MADE).is_file();
    let mut st: State =
        std::fs::read_to_string(&state_file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let settings = crate::storage::settings();
    let whole = settings.github.is_some() || settings.drive.is_some();
    let result = if settings.github.is_some() {
        sync_repo(&local, &shared, &settings.name, &mut st)
    } else {
        sync_folders(&local, &shared, &settings.name, &mut st, whole)
    };
    if let Some(dir) = state_file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&state_file, serde_json::to_string(&st).unwrap_or_default());
    let (changed, waiting) = result?;
    // The first copy is made: work from it from now on.
    if first {
        crate::storage::copy_made(app);
        let _ = app.emit(LIBRARY_EVENT, ());
    }
    if changed {
        crate::templates::init(app);
        crate::bulletin::init(app);
        let _ = app.emit(LIBRARY_EVENT, ());
    }
    Ok((changed, waiting))
}

/// Set by [`soon`]: something in the library was just saved here.
static NUDGE: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

/// Asks for a sync in a moment (after a library item, layout or the parish
/// details is saved here), so the other computer sees it soon.
pub fn soon() {
    let (flag, wake) = &NUDGE;
    *flag.lock().unwrap_or_else(|e| e.into_inner()) = true;
    wake.notify_one();
}

/// After this computer's changes reached the shared folder: with a Google
/// Drive folder, send them on to Drive soon too.
fn sent_on() {
    crate::drive::mark_changed();
    if crate::storage::settings().github.is_some() {
        crate::github::soon();
    }
}

/// How often the library is synced when nothing was saved here.
const EVERY: Duration = Duration::from_secs(15);

/// Syncs at start-up, every 15 seconds and soon after a save here, apart
/// from the windows.
pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || loop {
        if let Err(e) = run(&app) {
            tracing::warn!("library sync: {e}");
        }
        let (flag, wake) = &NUDGE;
        let guard = flag.lock().unwrap_or_else(|e| e.into_inner());
        let (mut nudged, _) = wake.wait_timeout_while(guard, EVERY, |n| !*n).unwrap_or_else(|e| e.into_inner());
        let was = *nudged;
        *nudged = false;
        drop(nudged);
        // A save often comes with others: wait a moment and sync them together.
        if was {
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

/// Syncs now (e.g. when the Library is opened).
#[tauri::command]
pub async fn library_sync(app: AppHandle) -> CmdResult<bool> {
    tauri::async_runtime::spawn_blocking(move || run(&app)).await.map_err(|e| e.to_string())?
}

/// How the last sync went.
#[tauri::command]
pub fn library_sync_status() -> SyncStatus {
    let mut s = STATUS.lock().unwrap_or_else(|e| e.into_inner()).clone();
    s.shared = crate::storage::shared_root().is_some();
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("episco-sync-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn put(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn read(root: &Path, rel: &str) -> Option<String> {
        std::fs::read_to_string(root.join(rel)).ok()
    }

    #[test]
    fn two_computers_share_a_library_through_the_change_log() {
        let shared = tmp("shared");
        let (a, b) = (tmp("a"), tmp("b"));
        // Before: each has its own hymn; the shared folder has a picture.
        put(&a, "library/hymn-436.ewm", "436");
        put(&b, "library/hymn-450.ewm", "450");
        put(&shared, "media/window.png", "png");
        put(&shared, "services/x/service.toml", "not copied");
        let (mut sa, mut sb) = (State::default(), State::default());

        // First runs: the folders are compared and brought together.
        sync_folders(&a, &shared, "Rector", &mut sa, false).unwrap();
        sync_folders(&b, &shared, "Tech", &mut sb, false).unwrap();
        sync_folders(&a, &shared, "Rector", &mut sa, false).unwrap();
        for side in [&a, &b] {
            assert_eq!(read(side, "library/hymn-436.ewm").as_deref(), Some("436"));
            assert_eq!(read(side, "library/hymn-450.ewm").as_deref(), Some("450"));
            assert_eq!(read(side, "media/window.png").as_deref(), Some("png"));
            assert!(read(side, "services/x/service.toml").is_none(), "services stay in the shared folder");
        }

        // A change on A reaches B through A's log; a removal on B reaches A.
        std::thread::sleep(Duration::from_millis(20));
        put(&a, "library/hymn-436.ewm", "436, new words");
        put(&a, "layouts.json", "{}");
        sync_folders(&a, &shared, "Rector", &mut sa, false).unwrap();
        std::fs::remove_file(b.join("media/window.png")).unwrap();
        assert!(sync_folders(&b, &shared, "Tech", &mut sb, false).unwrap().0, "B took A's changes");
        assert_eq!(read(&b, "library/hymn-436.ewm").as_deref(), Some("436, new words"));
        assert_eq!(read(&b, "layouts.json").as_deref(), Some("{}"));
        assert!(read(&shared, "media/window.png").is_none());
        sync_folders(&a, &shared, "Rector", &mut sa, false).unwrap();
        assert!(read(&a, "media/window.png").is_none(), "B's removal reached A");

        // Nothing new: nothing copied, nothing logged.
        let log = std::fs::read_to_string(shared.join(LOG_DIR).join(format!("{}.jsonl", sa.id))).unwrap();
        assert!(!sync_folders(&a, &shared, "Rector", &mut sa, false).unwrap().0);
        assert_eq!(std::fs::read_to_string(shared.join(LOG_DIR).join(format!("{}.jsonl", sa.id))).unwrap(), log);
        assert!(log.contains("\"by\":\"Rector\""));

        // A file whose log line arrives before the file waits for it.
        let late = Change { t: now(), op: Op::Put, path: "library/late.ewm".into(), size: 4, by: "Music".into() };
        Sides { local: &a, shared: &shared, by: "Music" }.log("music-planner-1", &[late]).unwrap();
        sync_folders(&a, &shared, "Rector", &mut sa, false).unwrap();
        assert!(read(&a, "library/late.ewm").is_none());
        put(&shared, "library/late.ewm", "late");
        sync_folders(&a, &shared, "Rector", &mut sa, false).unwrap();
        assert_eq!(read(&a, "library/late.ewm").as_deref(), Some("late"));

        // A's copy removed (a new folder chosen and then the old one again):
        // compared afresh, so nothing in the shared folder is removed.
        std::fs::remove_dir_all(&a).unwrap();
        sync_folders(&a, &shared, "Rector", &mut sa, false).unwrap();
        assert_eq!(read(&shared, "library/hymn-450.ewm").as_deref(), Some("450"));
        assert_eq!(read(&a, "library/hymn-450.ewm").as_deref(), Some("450"));

        for d in [shared, a, b] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn files_no_log_names_come_from_a_copy_on_this_disk() {
        let shared = tmp("catchup-shared");
        let a = tmp("catchup-a");
        put(&a, "library/kept.ewm", "kept");
        put(&a, "library/removed.ewm", "removed");
        let mut sa = State::default();
        sync_folders(&a, &shared, "Rector", &mut sa, true).unwrap();
        sync_folders(&a, &shared, "Rector", &mut sa, true).unwrap();
        std::fs::remove_file(a.join("library/removed.ewm")).unwrap();
        // The removal is not yet sent; meanwhile the library is pushed to
        // the repository by hand: files, no log lines.
        put(&shared, "library/hymn-436.ewm", "hymn");
        put(&shared, "media/window.jpg", "jpg");
        put(&shared, "library/removed.ewm", "removed");
        // A plain shared folder (no `whole`) is not looked through.
        let mut plain = sa.clone();
        assert!(!Sides { local: &a, shared: &shared, by: "Rector" }.pull(&mut plain, false).0);
        assert_eq!(read(&a, "library/hymn-436.ewm"), None);
        // A copy on this disk is.
        assert!(sync_folders(&a, &shared, "Rector", &mut sa, true).unwrap().0);
        assert_eq!(read(&a, "library/hymn-436.ewm").as_deref(), Some("hymn"));
        assert_eq!(read(&a, "media/window.jpg").as_deref(), Some("jpg"));
        assert_eq!(read(&a, "library/removed.ewm"), None, "removed here: not taken back");
        assert!(!shared.join("library/removed.ewm").exists(), "and removed there");
        assert_eq!(read(&a, "library/kept.ewm").as_deref(), Some("kept"));
        assert!(!sync_folders(&a, &shared, "Rector", &mut sa, true).unwrap().0, "nothing new the next time");
    }

    #[test]
    fn a_file_saved_twice_does_not_hold_the_rest_back() {
        // The shared folder holds only each file's newest version, so the
        // first save's log line never matches it.
        for whole in [true, false] {
            let shared = tmp(&format!("twice-shared-{whole}"));
            let (a, b) = (tmp(&format!("twice-a-{whole}")), tmp(&format!("twice-b-{whole}")));
            put(&a, "library/hymn.ewm", "v0");
            let (mut sa, mut sb) = (State::default(), State::default());
            sync_folders(&a, &shared, "Planner", &mut sa, whole).unwrap();
            sync_folders(&b, &shared, "Presenter", &mut sb, whole).unwrap();
            // Saved twice (and another file) while the Presenter is closed.
            std::thread::sleep(Duration::from_millis(20));
            put(&a, "library/hymn.ewm", "version one");
            sync_folders(&a, &shared, "Planner", &mut sa, whole).unwrap();
            std::thread::sleep(Duration::from_millis(20));
            put(&a, "library/hymn.ewm", "v2, longer words");
            put(&a, "layouts.json", "{}");
            sync_folders(&a, &shared, "Planner", &mut sa, whole).unwrap();
            let (_, waiting) = sync_folders(&b, &shared, "Presenter", &mut sb, whole).unwrap();
            assert_eq!(waiting, 0, "whole: {whole}");
            assert_eq!(read(&b, "library/hymn.ewm").as_deref(), Some("v2, longer words"), "whole: {whole}");
            assert_eq!(read(&b, "layouts.json").as_deref(), Some("{}"), "whole: {whole}");
            // And later changes keep coming.
            std::thread::sleep(Duration::from_millis(20));
            put(&a, "layouts.json", "{\"x\":1}");
            sync_folders(&a, &shared, "Planner", &mut sa, whole).unwrap();
            sync_folders(&b, &shared, "Presenter", &mut sb, whole).unwrap();
            assert_eq!(read(&b, "layouts.json").as_deref(), Some("{\"x\":1}"), "whole: {whole}");
            for d in [shared, a, b] {
                let _ = std::fs::remove_dir_all(d);
            }
        }
    }

    #[test]
    fn a_file_changed_in_a_copy_on_this_disk_comes_here() {
        let shared = tmp("byhand-shared");
        let a = tmp("byhand-a");
        put(&a, "library/hymn.ewm", "old words");
        put(&a, "library/mine.ewm", "mine");
        let mut sa = State::default();
        sync_folders(&a, &shared, "Rector", &mut sa, true).unwrap();
        sync_folders(&a, &shared, "Rector", &mut sa, true).unwrap();
        // Edited on github.com (same size, too): no log line.
        std::thread::sleep(Duration::from_millis(20));
        put(&shared, "library/hymn.ewm", "new words");
        // Meanwhile changed here and there: ours wins and goes up.
        put(&shared, "library/mine.ewm", "theirs");
        put(&a, "library/mine.ewm", "mine, changed");
        assert!(sync_folders(&a, &shared, "Rector", &mut sa, true).unwrap().0);
        assert_eq!(read(&a, "library/hymn.ewm").as_deref(), Some("new words"));
        assert_eq!(read(&a, "library/mine.ewm").as_deref(), Some("mine, changed"));
        assert_eq!(read(&shared, "library/mine.ewm").as_deref(), Some("mine, changed"));
        // Nothing new: nothing copied, nothing sent back.
        assert!(!sync_folders(&a, &shared, "Rector", &mut sa, true).unwrap().0);
        let log = std::fs::read_to_string(shared.join(LOG_DIR).join(format!("{}.jsonl", sa.id))).unwrap();
        assert_eq!(log.matches("hymn.ewm").count(), 1, "only the first copy's line, not sent back: {log}");
        for d in [shared, a] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_repository_is_kept_in_step_without_a_change_log() {
        // `repo` stands in for GitHub's copy of the repository (the same on
        // both computers once github.rs has synced).
        let repo = tmp("repo");
        let (a, b) = (tmp("repo-a"), tmp("repo-b"));
        let tick = || std::thread::sleep(Duration::from_millis(20));
        put(&a, "library/hymn.ewm", "v0");
        put(&repo, "services/x/service.toml", "not copied");
        let (mut sa, mut sb) = (State::default(), State::default());
        sync_repo(&a, &repo, "Planner", &mut sa).unwrap();
        sync_repo(&b, &repo, "Presenter", &mut sb).unwrap();
        assert_eq!(read(&b, "library/hymn.ewm").as_deref(), Some("v0"));
        assert!(read(&b, "services/x/service.toml").is_none());

        // Saved twice while the Presenter is closed: the newest comes.
        tick();
        put(&a, "library/hymn.ewm", "version one");
        sync_repo(&a, &repo, "Planner", &mut sa).unwrap();
        tick();
        put(&a, "library/hymn.ewm", "v2, longer words");
        put(&a, "layouts.json", "{}");
        assert!(!sync_repo(&a, &repo, "Planner", &mut sa).unwrap().0, "nothing came to A");
        assert!(sync_repo(&b, &repo, "Presenter", &mut sb).unwrap().0);
        assert_eq!(read(&b, "library/hymn.ewm").as_deref(), Some("v2, longer words"));
        assert_eq!(read(&b, "layouts.json").as_deref(), Some("{}"));
        assert!(!repo.join(LOG_DIR).exists(), "no change log");

        // Edited on github.com (the same size): both take it.
        tick();
        put(&repo, "library/hymn.ewm", "v2, other  words");
        for (side, st) in [(&a, &mut sa), (&b, &mut sb)] {
            sync_repo(side, &repo, "x", st).unwrap();
            assert_eq!(read(side, "library/hymn.ewm").as_deref(), Some("v2, other  words"));
        }

        // Removed on github.com: removed on both. Removed on A: removed
        // there, then on B.
        std::fs::remove_file(repo.join("layouts.json")).unwrap();
        put(&a, "media/window.png", "png");
        sync_repo(&a, &repo, "Planner", &mut sa).unwrap();
        sync_repo(&b, &repo, "Presenter", &mut sb).unwrap();
        assert!(read(&a, "layouts.json").is_none() && read(&b, "layouts.json").is_none());
        assert_eq!(read(&b, "media/window.png").as_deref(), Some("png"));
        std::fs::remove_file(a.join("media/window.png")).unwrap();
        sync_repo(&a, &repo, "Planner", &mut sa).unwrap();
        assert!(read(&repo, "media/window.png").is_none());
        sync_repo(&b, &repo, "Presenter", &mut sb).unwrap();
        assert!(read(&b, "media/window.png").is_none());

        // Changed here and there: ours goes up, theirs is put aside.
        tick();
        put(&repo, "library/hymn.ewm", "theirs");
        put(&a, "library/hymn.ewm", "ours");
        sync_repo(&a, &repo, "Planner", &mut sa).unwrap();
        assert_eq!(read(&repo, "library/hymn.ewm").as_deref(), Some("ours"));
        let aside: Vec<String> = crate::drive::walk(&repo.join(".conflicts")).into_keys().collect();
        assert!(aside.iter().any(|k| k.ends_with("library/hymn.ewm")), "{aside:?}");

        // Removed here but changed there: the change is kept.
        sync_repo(&b, &repo, "Presenter", &mut sb).unwrap();
        tick();
        std::fs::remove_file(b.join("library/hymn.ewm")).unwrap();
        put(&repo, "library/hymn.ewm", "changed meanwhile");
        sync_repo(&b, &repo, "Presenter", &mut sb).unwrap();
        assert_eq!(read(&b, "library/hymn.ewm").as_deref(), Some("changed meanwhile"));

        // The repository's copy emptied: nothing removed here.
        let kept = |d: &Path| crate::drive::walk(d).into_keys().filter(|k| !k.starts_with("services")).count();
        let before = kept(&b);
        std::fs::remove_dir_all(&repo).unwrap();
        std::fs::create_dir_all(&repo).unwrap();
        sync_repo(&b, &repo, "Presenter", &mut sb).unwrap();
        assert_eq!(kept(&b), before);
        assert_eq!(read(&repo, "library/hymn.ewm").as_deref(), Some("changed meanwhile"));
        for d in [repo, a, b] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn log_paths_stay_inside_the_library() {
        assert!(safe("library/x.ewm").is_some());
        assert!(safe("parish-logo.png").is_some());
        assert!(safe("services/x/service.toml").is_none());
        assert!(safe("library/../services/x").is_none());
        assert!(safe("/etc/passwd").is_none());
        assert!(safe("media/a\\b.png").is_none());
    }

    #[test]
    fn drive_conflict_copies_are_left_alone() {
        let shared = tmp("conflict-shared");
        let a = tmp("conflict-a");
        put(&shared, "library/hymn-436.ewm", "one");
        put(&shared, "library/hymn-436 (1).ewm", "two");
        put(&shared, "library/Psalm (23).ewm", "psalm");
        let mut sa = State::default();
        sync_folders(&a, &shared, "Rector", &mut sa, false).unwrap();
        assert!(a.join("library/hymn-436.ewm").is_file());
        assert!(!a.join("library/hymn-436 (1).ewm").exists(), "Drive's conflict copy stays behind");
        assert!(a.join("library/Psalm (23).ewm").is_file(), "a name with a number of its own is kept");
        for d in [shared, a] {
            let _ = std::fs::remove_dir_all(d);
        }
    }
}
