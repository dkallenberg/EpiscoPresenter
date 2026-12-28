//! A service saved as one file, and opened from one: for a USB stick when
//! the internet or Google Drive is down, or as a backup. The file itself is
//! `episco_core::packfile`.
//!
//! In it: the service's texts, the pictures, videos and music its slides
//! use, and the Google Slides decks as last downloaded here. Left out: files
//! only the printed bulletin uses, and what belongs to the parish rather than
//! the service (slide layouts, background sets, parish details).
//!
//! Opening one unpacks it to a folder of its own and checks every file
//! before anything is touched. Then:
//!
//! * its pictures and videos go into the library on this computer, if they
//!   are not there. One that differs from the library's of the same name
//!   goes in beside it under another name, and this service uses that:
//!   other services keep theirs.
//! * its texts become a service here. If one of the same name is here with
//!   other contents, the operator chooses: replace it, or keep both.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use episco_core::package::{Problem, ServiceFile};
use episco_core::packfile::{self, Item, Manifest, DECKS, EXTENSION, LIBRARY, SERVICE};
use episco_core::portable::PREFIX;
use episco_core::service::CueContent;
use episco_core::{Block, Service};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use crate::engine::Engine;
use crate::handoff::incidental;
use crate::services::PLAN_FILE;

type CmdResult<T> = Result<T, String>;

/// The library folders a service file may add to: never the layouts, parish
/// details or settings kept beside them.
const LIBRARY_DIRS: [&str; 4] = ["library", "media", "music", "backgrounds"];

/// `library:media/x.png` → `media/x.png`, if a service file can carry it.
fn library_place(path: &str) -> Option<&str> {
    let rel = path.strip_prefix(PREFIX)?;
    let (top, _) = rel.split_once('/')?;
    (packfile::is_safe(rel) && LIBRARY_DIRS.contains(&top)).then_some(rel)
}

/// Every file in a service's folder, by its place in it (`liturgies/x.ewm`).
fn folder_files(dir: &Path) -> CmdResult<Vec<(String, PathBuf)>> {
    let mut out = Vec::new();
    let mut stack = vec![(dir.to_path_buf(), String::new())];
    while let Some((d, at)) = stack.pop() {
        let unread = |e: std::io::Error| format!("could not read {}: {e}", d.display());
        for e in std::fs::read_dir(&d).map_err(unread)? {
            let e = e.map_err(unread)?;
            let name = e.file_name().to_string_lossy().into_owned();
            if incidental(&name) {
                continue;
            }
            let (path, rel) = (e.path(), format!("{at}{name}"));
            if path.is_dir() {
                stack.push((path, format!("{rel}/")));
            } else {
                out.push((rel, path));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// The Google Slides decks a service shows, by id.
fn deck_ids(service: &Service) -> BTreeSet<String> {
    let mut urls: Vec<&str> = service.announcements_deck.as_deref().into_iter().collect();
    for cue in &service.cues {
        if let CueContent::Liturgy { document, .. } = &cue.content {
            urls.extend(document.blocks.iter().filter_map(|b| match b {
                Block::Image { src, .. } => src.strip_prefix("deck:").map(|u| u.split("#page=").next().unwrap_or(u)),
                _ => None,
            }));
        }
    }
    urls.into_iter().filter_map(crate::deck::deck_id).collect()
}

/// The texts `service` reads must all be in its own folder.
fn texts_inside(service: &Service, folder: &Path, files: &[(String, PathBuf)]) -> CmdResult<()> {
    for source in service.cues.iter().filter_map(|c| c.source()) {
        let rel = source.strip_prefix(folder).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        if !files.iter().any(|(f, _)| *f == rel) {
            return Err(format!("One of its texts is kept outside the service's own folder: {}", source.display()));
        }
    }
    Ok(())
}

/// What goes into a service's file.
struct Gathered {
    service: Service,
    items: Vec<Item>,
    /// Files its slides use that can't be put in.
    left_out: Vec<ServiceFile>,
    /// It shows Google Slides this computer has not downloaded.
    deck_missing: bool,
}

fn gather(plan: &Path, root: Option<&Path>, decks: &Path) -> CmdResult<Gathered> {
    let folder = plan.parent().ok_or("bad service path")?;
    let service = Service::load_plan(plan).map_err(|e| e.to_string())?.service;
    let own = folder_files(folder)?;
    texts_inside(&service, folder, &own)?;
    let mut items: Vec<Item> =
        own.into_iter().map(|(rel, from)| Item { path: format!("{SERVICE}{rel}"), from }).collect();
    let mut left_out = Vec::new();
    for mut f in episco_core::package::files(&service, folder, root) {
        if f.bulletin_only {
            continue;
        }
        match (f.problem, library_place(&f.path)) {
            (None, Some(rel)) => items.push(Item { path: format!("{LIBRARY}{rel}"), from: f.full }),
            // Beside its texts: already in.
            (None, None) if !f.path.starts_with(PREFIX) => {}
            (problem, _) => {
                f.problem = problem.or(Some(Problem::OnlyHere));
                left_out.push(f);
            }
        }
    }
    let mut deck_missing = false;
    for id in deck_ids(&service) {
        let from = decks.join(format!("{id}.pdf"));
        if from.is_file() {
            items.push(Item { path: format!("{DECKS}{id}.pdf"), from });
        } else {
            deck_missing = true;
        }
    }
    Ok(Gathered { service, items, left_out, deck_missing })
}

fn decks_dir(app: &AppHandle) -> CmdResult<PathBuf> {
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("decks"))
}

async fn apart<T: Send + 'static>(work: impl FnOnce() -> CmdResult<T> + Send + 'static) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

/// What saving a service as a file would leave out, and how big it would be.
#[derive(Debug, Serialize)]
pub struct SaveCheck {
    files: Vec<ServiceFile>,
    deck_missing: bool,
    /// Bytes.
    size: u64,
}

/// Looks at what a service's file would hold, before it is saved.
#[tauri::command]
pub async fn package_check(app: AppHandle, path: PathBuf) -> CmdResult<SaveCheck> {
    // Changes of the last second or so, not saved yet.
    if let Some(engine) = app.try_state::<Engine>() {
        let unsaved =
            engine.service().is_some_and(|s| s.plan_path.as_deref() == Some(path.as_path()) && s.has_unsaved_changes());
        if unsaved && !crate::inuse::is_view_only() {
            engine.edit_service(|s| s.save_to(&path).map_err(|e| e.to_string()))?;
            crate::drive::changed(&app);
        }
    }
    apart(move || {
        let g = gather(&path, crate::storage::local_root(&app).ok().as_deref(), &decks_dir(&app)?)?;
        let size = g.items.iter().filter_map(|i| std::fs::metadata(&i.from).ok()).map(|m| m.len()).sum();
        Ok(SaveCheck { files: g.left_out, deck_missing: g.deck_missing, size })
    })
    .await
}

#[derive(Debug, Serialize)]
pub struct Saved {
    path: PathBuf,
    size: u64,
}

fn save(plan: &Path, root: Option<&Path>, decks: &Path, out: &Path, by: &str, version: &str) -> CmdResult<Manifest> {
    let g = gather(plan, root, decks)?;
    let folder = plan.parent().ok_or("bad service path")?;
    let about = Manifest {
        service: folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        title: g.service.title.clone(),
        date: g.service.date.clone(),
        time: g.service.time.clone(),
        made_by: by.into(),
        made_at: SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
        app: version.into(),
        print: crate::handoff::library_print(folder),
        left_out: g.left_out.iter().map(|f| f.path.clone()).collect(),
        ..Default::default()
    };
    packfile::write(out, about, &g.items)
}

/// Saves a service, and what its slides use, as one file. None if the
/// operator cancels.
#[tauri::command]
pub async fn package_save(app: AppHandle, path: PathBuf) -> CmdResult<Option<Saved>> {
    apart(move || {
        let name = path.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned());
        let suggested = format!("{}.{EXTENSION}", name.unwrap_or_else(|| "service".into()));
        let Some(out) = crate::commands::pick_save_path(&app, "Service file", EXTENSION, &suggested, None) else {
            return Ok(None);
        };
        let root = crate::storage::local_root(&app).ok();
        let version = app.package_info().version.to_string();
        save(&path, root.as_deref(), &decks_dir(&app)?, &out, &crate::storage::settings().name, &version)?;
        let size = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
        Ok(Some(Saved { path: out, size }))
    })
    .await
}

// ---- opening one ---------------------------------------------------------

/// How a service file compares with the services here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Compared {
    /// Not here yet.
    New,
    /// Here, the same.
    Same,
    /// One of the same name is here, with other contents.
    Different,
}

/// A service file unpacked and checked, waiting to be put in its place.
struct Staged {
    dir: PathBuf,
    list: Manifest,
    /// Where to put each library file: its place, from its place in the file.
    library: Vec<(String, PathBuf)>,
    decks: Vec<String>,
    compared: Compared,
}

static STAGED: Mutex<Option<Staged>> = Mutex::new(None);

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn same_contents(a: &Path, b: &Path) -> bool {
    let size = |p: &Path| std::fs::metadata(p).map(|m| m.len()).ok();
    size(a).is_some() && size(a) == size(b) && packfile::fingerprint(a).ok() == packfile::fingerprint(b).ok()
}

/// `media/window.png` → `media/window-3f9a02c1.png`: the same for the same
/// picture each time, so opening a file twice adds it once.
fn beside(rel: &str, sha256: &str) -> String {
    let tag = sha256.get(..8).unwrap_or("other");
    let name = rel.rfind('/').map_or(0, |i| i + 1);
    match rel[name..].rfind('.') {
        Some(dot) => format!("{}-{tag}{}", &rel[..name + dot], &rel[name + dot..]),
        None => format!("{rel}-{tag}"),
    }
}

/// `library:old` → `library:new` in a text, where it is the whole path.
fn rename_in(text: &str, old: &str, new: &str) -> String {
    let find = format!("{PREFIX}{old}");
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(&find) {
        let after = &rest[i + find.len()..];
        let whole = after.is_empty() || after.starts_with(['"', '\'', ')', '\n', '\r', '#']);
        out.push_str(&rest[..i]);
        out.push_str(PREFIX);
        out.push_str(if whole { new } else { old });
        rest = after;
    }
    out + rest
}

/// Unpacks `file` into `dir` and works out where everything goes. Nothing
/// outside `dir` changes.
fn stage(file: &Path, dir: &Path, root: &Path, services: &Path) -> CmdResult<Staged> {
    let _ = std::fs::remove_dir_all(dir);
    // From here on, `dir` goes when this does.
    let mut staged = Staged {
        dir: dir.to_path_buf(),
        list: Manifest::default(),
        library: Vec::new(),
        decks: Vec::new(),
        compared: Compared::New,
    };
    staged.list = packfile::unpack(file, dir)?;
    let folder = dir.join(SERVICE);
    let plan = folder.join(PLAN_FILE);
    let load = || -> CmdResult<Service> {
        let service = Service::load_plan(&plan).map_err(|e| e.to_string())?.service;
        texts_inside(&service, &folder, &folder_files(&folder)?)?;
        Ok(service)
    };
    let mut service = load()?;

    // The library files the service uses, each under a name that is free
    // here or already has the same contents.
    let packed = dir.join(LIBRARY);
    let used = |s: &Service| -> Vec<String> {
        let files = episco_core::package::files(s, &folder, Some(&packed));
        files.iter().filter(|f| f.problem.is_none()).filter_map(|f| library_place(&f.path)).map(String::from).collect()
    };
    for rel in used(&service) {
        let from = packed.join(&rel);
        let mut to = rel.clone();
        if root.join(&rel).exists() && !same_contents(&from, &root.join(&rel)) {
            let (_, print) = packfile::fingerprint(&from).map_err(|e| e.to_string())?;
            to = beside(&rel, &print);
            if root.join(&to).exists() && !same_contents(&from, &root.join(&to)) {
                return Err(format!(
                    "{to} is already in the library here with other contents. Rename or remove it first."
                ));
            }
            for (name, path) in folder_files(&folder)? {
                if name.ends_with(".toml") || name.ends_with(".ewm") {
                    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
                    let renamed = rename_in(&text, &rel, &to);
                    if renamed != text {
                        std::fs::write(&path, renamed).map_err(|e| e.to_string())?;
                    }
                }
            }
            std::fs::rename(&from, packed.join(&to)).map_err(|e| e.to_string())?;
        }
        staged.library.push((to.clone(), root.join(&to)));
    }
    service = load()?;
    let now: BTreeSet<String> = used(&service).into_iter().collect();
    if now != staged.library.iter().map(|(rel, _)| rel.clone()).collect() {
        return Err("The pictures in this service file could not be told apart from the library's here.".into());
    }
    staged.decks =
        deck_ids(&service).into_iter().filter(|id| dir.join(DECKS).join(format!("{id}.pdf")).is_file()).collect();

    let here = services.join(&staged.list.service);
    staged.compared = if !here.join(PLAN_FILE).is_file() {
        Compared::New
    } else {
        let names = |f: &[(String, PathBuf)]| f.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>();
        let (theirs, ours) = (folder_files(&folder)?, folder_files(&here)?);
        let same = names(&theirs) == names(&ours) && theirs.iter().zip(&ours).all(|(a, b)| same_contents(&a.1, &b.1));
        if same {
            Compared::Same
        } else {
            Compared::Different
        }
    };
    Ok(staged)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// Under its own name, in place of the one here if there is one.
    Replace,
    /// Beside the one here, under another.
    KeepBoth,
}

/// Copies by way of a file beside, so nothing half-copied is ever used.
fn copy(from: &Path, to: &Path) -> CmdResult<()> {
    let failed = |e: std::io::Error| format!("could not save {}: {e}", to.display());
    let name = to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    std::fs::create_dir_all(to.parent().unwrap_or(Path::new(""))).map_err(failed)?;
    let tmp = to.with_file_name(format!(".{name}.tmp"));
    std::fs::copy(from, &tmp).and_then(|_| std::fs::rename(&tmp, to)).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        failed(e)
    })
}

/// Puts a staged service in its place and returns its plan. `taken`: whether
/// a folder name is used by a service elsewhere (the shared folder).
fn install(
    staged: &Staged,
    services: &Path,
    decks: &Path,
    place: Place,
    taken: impl Fn(&str) -> bool,
) -> CmdResult<PathBuf> {
    // What the service uses first: it is never here without its pictures.
    for (rel, to) in &staged.library {
        if !to.exists() {
            copy(&staged.dir.join(LIBRARY).join(rel), to)?;
        }
    }
    for id in &staged.decks {
        let (from, to) = (staged.dir.join(DECKS).join(format!("{id}.pdf")), decks.join(format!("{id}.pdf")));
        // A copy downloaded here since is newer.
        let date = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        if date(&to) < date(&from) {
            copy(&from, &to)?;
        }
    }
    let own = &staged.list.service;
    if staged.compared == Compared::Same {
        return Ok(services.join(own).join(PLAN_FILE));
    }
    let mut folder = own.clone();
    if place == Place::KeepBoth {
        let free = |f: &String| !services.join(f).exists() && !taken(f);
        folder = (2..).map(|n| format!("{own}-{n}")).find(free).expect("unbounded");
    }
    let to = services.join(&folder);
    // Beside, then swapped: a full disk leaves the one here as it was.
    let (incoming, old) = (services.join(format!(".{folder}.incoming")), services.join(format!(".{folder}.old")));
    let _ = std::fs::remove_dir_all(&incoming);
    for (rel, from) in folder_files(&staged.dir.join(SERVICE))? {
        copy(&from, &incoming.join(rel)).inspect_err(|_| {
            let _ = std::fs::remove_dir_all(&incoming);
        })?;
    }
    let failed = |e: std::io::Error| {
        let _ = std::fs::remove_dir_all(&incoming);
        format!("could not put the service in its place ({}): {e}", to.display())
    };
    let replacing = to.exists();
    if replacing {
        let _ = std::fs::remove_dir_all(&old);
        std::fs::rename(&to, &old).map_err(failed)?;
    }
    if let Err(e) = std::fs::rename(&incoming, &to) {
        if replacing {
            let _ = std::fs::rename(&old, &to);
        }
        return Err(failed(e));
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(to.join(PLAN_FILE))
}

/// What was chosen in "Open file…".
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Picked {
    /// A service plan (`.toml`), to open where it is.
    Plan { path: PathBuf },
    /// A service file, unpacked and checked (see [`package_install`]).
    Package {
        title: String,
        date: Option<String>,
        made_by: String,
        made_at: u64,
        compared: Compared,
        /// The one here is open, on this computer or on someone else's.
        open: Option<String>,
        /// Files it uses that were not put in it.
        left_out: Vec<String>,
    },
}

/// Who has the service `folder` open: "" for this computer.
fn open_by(app: &AppHandle, folder: &Path) -> Option<String> {
    let here = app.try_state::<Engine>().and_then(|e| e.service()).and_then(|s| s.plan_path.clone());
    if here.is_some_and(|p| p.starts_with(folder)) {
        return Some(String::new());
    }
    crate::inuse::holder(&folder.join(PLAN_FILE)).map(|m| if m.name.is_empty() { "someone".into() } else { m.name })
}

/// Chooses a service file (or plan) to open. A service file is unpacked and
/// checked; nothing here changes until [`package_install`].
#[tauri::command]
pub async fn package_pick(app: AppHandle) -> CmdResult<Option<Picked>> {
    apart(move || {
        let picked = app.dialog().file().add_filter("Service", &[EXTENSION, "toml"]).blocking_pick_file();
        let Some(path) = picked.and_then(|p| p.into_path().ok()) else { return Ok(None) };
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("toml")) {
            return Ok(Some(Picked::Plan { path }));
        }
        let mut slot = STAGED.lock().unwrap_or_else(|e| e.into_inner());
        *slot = None;
        let dir = app.path().app_cache_dir().map_err(|e| e.to_string())?.join("opening-service");
        let services = crate::services::services_dir(&app)?;
        let staged = stage(&path, &dir, &crate::storage::local_root(&app)?, &services)?;
        let list = &staged.list;
        let answer = Picked::Package {
            title: list.title.clone(),
            date: list.date.clone(),
            made_by: list.made_by.clone(),
            made_at: list.made_at,
            compared: staged.compared,
            open: open_by(&app, &services.join(&list.service)),
            left_out: list.left_out.clone(),
        };
        *slot = Some(staged);
        Ok(Some(answer))
    })
    .await
}

/// Puts the service chosen with [`package_pick`] in its place. Returns its
/// plan, to be opened. With `place` none, it is let go.
#[tauri::command]
pub async fn package_install(app: AppHandle, place: Option<Place>) -> CmdResult<Option<PathBuf>> {
    apart(move || {
        let staged = STAGED.lock().unwrap_or_else(|e| e.into_inner()).take();
        let Some(place) = place else { return Ok(None) };
        let staged = staged.ok_or("choose the service file again")?;
        let services = crate::services::services_dir(&app)?;
        let own = services.join(&staged.list.service);
        // Never under a service being shown or changed.
        if place == Place::Replace && staged.compared != Compared::Same && open_by(&app, &own).is_some() {
            return Err("That service is open. Close it first, or keep both.".into());
        }
        let shared = crate::storage::shared_root().map(|s| s.join("services"));
        let taken = |f: &str| shared.as_ref().is_some_and(|s| s.join(f).exists());
        let plan = install(&staged, &services, &decks_dir(&app)?, place, taken)?;
        if staged.compared != Compared::Same && crate::storage::is_presenter() {
            crate::handoff::came_from_file(plan.parent().unwrap_or(&services), &staged.list.print)?;
        }
        crate::drive::changed(&app);
        crate::sync::soon();
        Ok(Some(plan))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "2026-11-15-1030-proper-28";
    const DECK: &str = "1AbCdEfGhIjKlMnOpQrStUvWxYz0123456789";

    fn put(p: PathBuf, text: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn read(p: PathBuf) -> String {
        std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
    }

    /// Two computers: one with a service, and one with nothing.
    struct Two {
        base: PathBuf,
        a: PathBuf,
        b: PathBuf,
        file: PathBuf,
    }

    impl Two {
        fn new(tag: &str) -> Two {
            let base = std::env::temp_dir().join(format!("episco-pkg-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&base);
            let (a, b, file) = (base.join("a"), base.join("b"), base.join("usb/x.episcoservice"));
            let svc = a.join("services").join(NAME);
            put(
                svc.join(PLAN_FILE),
                &format!(
                    "title = \"Proper 28\"\ndate = \"2026-11-15\"\ncover_image = \"library:media/cover.png\"\n\
                     announcements_deck = \"https://docs.google.com/presentation/d/{DECK}/edit\"\n\n\
                     [[cue]]\nfile = \"liturgies/a.ewm\"\n[cue.sanctuary]\nbackground = \"library:backgrounds/glass.jpg\"\n"
                ),
            );
            put(
                svc.join("liturgies/a.ewm"),
                "---\ntitle: Hymn\n---\n![A](library:media/a.png)\n\n---\n\n![B](library:media/a.png.jpg)\n\n---\n\n![C](library:media/lost.png)\n",
            );
            put(svc.join("ready.json"), "{\"at\":1}");
            for (f, t) in [
                ("media/a.png", "picture"),
                ("media/a.png.jpg", "other"),
                ("media/cover.png", "cover"),
                ("media/unused.mp4", "x"),
                ("backgrounds/glass.jpg", "glass"),
                ("parish.json", "{}"),
            ] {
                put(a.join(f), t);
            }
            put(a.join("decks").join(format!("{DECK}.pdf")), "%PDF deck");
            for d in [&b.join("services"), &base.join("usb")] {
                std::fs::create_dir_all(d).unwrap();
            }
            Two { base, a, b, file }
        }
        fn plan(&self) -> PathBuf {
            self.a.join("services").join(NAME).join(PLAN_FILE)
        }
        fn save(&self) -> Manifest {
            save(&self.plan(), Some(&self.a), &self.a.join("decks"), &self.file, "Rector", "9").unwrap()
        }
        fn stage(&self) -> CmdResult<Staged> {
            stage(&self.file, &self.base.join("staging"), &self.b, &self.b.join("services"))
        }
        fn install(&self, place: Place) -> PathBuf {
            let s = self.stage().unwrap();
            install(&s, &self.b.join("services"), &self.b.join("decks"), place, |f| f.ends_with("-2")).unwrap()
        }
        /// The names in B's services folder.
        fn services(&self) -> Vec<String> {
            let entries = std::fs::read_dir(self.b.join("services")).unwrap();
            let mut v: Vec<String> = entries.map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
            v.sort();
            v
        }
    }

    impl Drop for Two {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.base);
        }
    }

    #[test]
    fn a_service_goes_by_file_to_a_computer_with_nothing() {
        let t = Two::new("go");
        let list = t.save();
        let paths: Vec<&str> = list.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "service/liturgies/a.ewm",
                "service/service.toml",
                "library/backgrounds/glass.jpg",
                "library/media/a.png",
                "library/media/a.png.jpg",
                &format!("decks/{DECK}.pdf"),
            ],
            "not the cover, the Ready mark, or anything unused"
        );
        assert_eq!(list.left_out, ["library:media/lost.png"]);
        assert_eq!((list.service.as_str(), list.made_by.as_str()), (NAME, "Rector"));

        assert_eq!(t.stage().unwrap().compared, Compared::New);
        assert!(!t.b.join("media").exists(), "nothing changes until it is put in place");
        assert!(!t.base.join("staging").exists(), "let go, it leaves nothing behind");
        let plan = t.install(Place::Replace);
        let s = Service::load_plan(&plan).unwrap().service;
        assert_eq!(s.title, "Proper 28");
        let bad = episco_core::package::files(&s, plan.parent().unwrap(), Some(&t.b));
        let bad: Vec<&str> = bad.iter().filter(|f| f.problem.is_some()).map(|f| f.path.as_str()).collect();
        assert_eq!(bad, ["library:media/lost.png", "library:media/cover.png"]);
        assert_eq!(read(t.b.join("decks").join(format!("{DECK}.pdf"))), "%PDF deck");

        // Opened again: nothing new, but a picture lost since comes back.
        std::fs::remove_file(t.b.join("media/a.png")).unwrap();
        assert_eq!(t.stage().unwrap().compared, Compared::Same);
        assert_eq!(t.install(Place::KeepBoth), plan);
        assert_eq!(read(t.b.join("media/a.png")), "picture");
        assert_eq!(t.services(), [NAME]);
    }

    #[test]
    fn a_different_picture_of_the_same_name_is_kept_beside() {
        let t = Two::new("beside");
        t.save();
        put(t.b.join("media/a.png"), "another service's");
        let plan = t.install(Place::Replace);
        assert_eq!(read(t.b.join("media/a.png")), "another service's");
        let text = read(plan.with_file_name("liturgies").join("a.ewm"));
        let name = text.split("library:media/").nth(1).unwrap().split(')').next().unwrap();
        assert!(name.starts_with("a-") && name.ends_with(".png"), "{text}");
        assert_eq!(read(t.b.join("media").join(name)), "picture");
        assert!(text.contains("![B](library:media/a.png.jpg)"), "a longer name is another picture: {text}");
        // Again: the same name, so the same service.
        assert_eq!(t.stage().unwrap().compared, Compared::Same);
    }

    #[test]
    fn a_changed_service_is_replaced_or_kept_as_chosen() {
        let t = Two::new("choose");
        t.save();
        let plan = t.install(Place::Replace);
        let text = plan.with_file_name("liturgies").join("a.ewm");
        put(text.clone(), "---\ntitle: Changed here\n---\nWords\n");
        assert_eq!(t.stage().unwrap().compared, Compared::Different);
        let other = t.install(Place::KeepBoth);
        assert!(other.parent().unwrap().ends_with(format!("{NAME}-3")), "-2 is a service in the shared folder");
        assert!(read(text.clone()).contains("Changed here"));
        assert_eq!(t.install(Place::Replace), plan);
        assert!(read(text).contains("title: Hymn"));
        assert_eq!(t.services(), [NAME.to_string(), format!("{NAME}-3")], "nothing left about");
    }

    #[test]
    fn a_newer_deck_downloaded_here_is_kept() {
        let t = Two::new("deck");
        t.save();
        let deck = t.b.join("decks").join(format!("{DECK}.pdf"));
        put(deck.clone(), "%PDF newer");
        let later = SystemTime::now() + std::time::Duration::from_secs(60);
        std::fs::File::options().write(true).open(&deck).unwrap().set_modified(later).unwrap();
        t.install(Place::Replace);
        assert_eq!(read(deck), "%PDF newer");
    }

    #[test]
    fn only_what_the_service_uses_is_taken_from_a_file() {
        let t = Two::new("extra");
        let mut items = gather(&t.plan(), Some(&t.a), &t.a.join("decks")).unwrap().items;
        let extra = |path: &str| Item { path: path.into(), from: t.a.join("parish.json") };
        items.extend([extra("library/parish.json"), extra("library/library/creed.ewm"), extra("looks/x.json")]);
        packfile::write(&t.file, Manifest { service: NAME.into(), ..Default::default() }, &items).unwrap();
        t.install(Place::Replace);
        for f in ["parish.json", "library", "looks"] {
            assert!(!t.b.join(f).exists(), "{f}");
        }
        assert_eq!(library_place("library:parish.json"), None);
        assert_eq!(library_place("library:services/x/a.png"), None);
        assert_eq!(library_place("library:media/../parish.json"), None);
        assert_eq!(library_place("library:media/a.png"), Some("media/a.png"));
    }

    #[test]
    fn a_damaged_file_changes_nothing() {
        let t = Two::new("damaged");
        t.save();
        let bytes = std::fs::read(&t.file).unwrap();
        std::fs::write(&t.file, &bytes[..bytes.len() / 2]).unwrap();
        assert!(t.stage().is_err());
        assert!(!t.base.join("staging").exists() && !t.b.join("media").exists());
        assert!(t.services().is_empty());
    }

    #[test]
    fn a_text_outside_the_service_is_not_saved_or_opened() {
        let t = Two::new("outside");
        put(t.a.join("services/other.ewm"), "---\ntitle: O\n---\nWords\n");
        put(t.plan(), "title = \"T\"\n\n[[cue]]\nfile = \"../other.ewm\"\n");
        assert!(gather(&t.plan(), Some(&t.a), &t.a).err().unwrap().contains("outside"));
        let items = [Item { path: "service/service.toml".into(), from: t.plan() }];
        packfile::write(&t.file, Manifest { service: NAME.into(), ..Default::default() }, &items).unwrap();
        assert!(t.stage().is_err());
    }
}
