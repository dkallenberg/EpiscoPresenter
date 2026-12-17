//! The parish's own background sets: a picture for each place a background
//! is used (the sanctuary's glass, the stream's panels and bars …), used in
//! place of the built-in artwork for the colours and seasons the set names,
//! or for a service that chooses it (Service settings).
//!
//! A set is a folder in the parish library, kept in step between computers
//! like the rest of `backgrounds/` (sync.rs):
//!
//! ```text
//! backgrounds/sets/christmas/
//!   set.json               {"name": "Christmas", "colors": ["White"], "seasons": ["Christmas"]}
//!   sanctuary-prayers.jpg  stream-prayers.png  stream-lower-third-box.png …
//! ```
//!
//! The pictures are named by their place ([`file_name`]; sets made before
//! that by the place's id, [`ROLES`], which are still read); a set may leave
//! any out, and the built-in set (or the drawn design) stands in.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use tauri_plugin_dialog::DialogExt;

type CmdResult<T> = Result<T, String>;

/// Emitted to every window when a set changes.
pub const EVENT: &str = "episco://backgrounds";

const SETS: &str = "sets";
const SET_FILE: &str = "set.json";
const IMAGE_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];

/// The places a set has a picture for, as the built-in sets name them.
pub const ROLES: [&str; 10] = [
    "glass-light",
    "glass-dark",
    "glass-charcoal",
    "lyrics",
    "panel-dark",
    "panel-light",
    "bar-bottom",
    "lower-third",
    "lower-third-frame",
    "window",
];

/// The file name (without extension) of each place's picture, saying what
/// it is for; the place's id ([`ROLES`]) is what looks and the renderer use.
pub const FILE_NAMES: [(&str, &str); 10] = [
    ("glass-light", "sanctuary-prayers"),
    ("glass-dark", "sanctuary-title"),
    ("glass-charcoal", "sanctuary-psalms"),
    ("lyrics", "sanctuary-hymn"),
    ("panel-dark", "stream-prayers"),
    ("panel-light", "stream-hymn"),
    ("bar-bottom", "stream-bar-bottom"),
    ("lower-third", "stream-lower-third"),
    ("lower-third-frame", "stream-lower-third-box"),
    ("window", "stream-welcome"),
];

/// The file name of a place's picture: `glass-light` → `sanctuary-prayers`.
pub fn file_name(role: &str) -> &str {
    FILE_NAMES.iter().find(|(r, _)| *r == role).map_or(role, |(_, f)| f)
}

/// The place a file name (without extension) is exactly for: the new name,
/// or the place's id as older sets named their pictures.
fn role_named(stem: &str) -> Option<&'static str> {
    FILE_NAMES.iter().find(|(r, f)| *f == stem || *r == stem).map(|(r, _)| *r)
}

/// What `set.json` holds.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SetFile {
    pub name: String,
    /// The colours it is used for ("White"); none: any colour.
    #[serde(default)]
    pub colors: Vec<String>,
    /// The seasons it is used for ("Christmas", "HolyWeek"); none: any season.
    #[serde(default)]
    pub seasons: Vec<String>,
    /// The lower-third box is light, so its words are drawn dark.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dark_text: bool,
}

/// A set, with its pictures on this computer.
#[derive(Debug, Clone, Serialize)]
pub struct BackgroundSet {
    /// The folder's name.
    pub id: String,
    #[serde(flatten)]
    pub set: SetFile,
    /// Place → the picture's path on this computer.
    pub files: BTreeMap<String, PathBuf>,
}

fn sets_dir(app: &AppHandle) -> CmdResult<PathBuf> {
    Ok(crate::storage::local_root(app)?.join("backgrounds").join(SETS))
}

fn set_dir(app: &AppHandle, id: &str) -> CmdResult<PathBuf> {
    if id.is_empty() || id.starts_with('.') || id.contains(['/', '\\']) {
        return Err("bad background set".into());
    }
    Ok(sets_dir(app)?.join(id))
}

fn is_image(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| IMAGE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// The set in `dir`, if it is one.
fn read_set(dir: &Path) -> Option<BackgroundSet> {
    let id = dir.file_name()?.to_str()?.to_string();
    let set: SetFile = serde_json::from_str(&std::fs::read_to_string(dir.join(SET_FILE)).ok()?).ok()?;
    let mut files = BTreeMap::new();
    let mut entries: Vec<PathBuf> =
        std::fs::read_dir(dir).ok()?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| is_image(p)).collect();
    entries.sort();
    // The new names first, so they win over an old one left beside them.
    let new_name = |p: &PathBuf| p.file_stem().and_then(|s| s.to_str()).is_some_and(|s| !ROLES.contains(&s));
    entries.sort_by_key(|p| !new_name(p));
    for path in entries {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
        if let Some(role) = role_named(stem) {
            files.entry(role.to_string()).or_insert(path);
        }
    }
    Some(BackgroundSet { id, set, files })
}

fn write_set(dir: &Path, set: &SetFile) -> CmdResult<()> {
    std::fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let json = serde_json::to_string_pretty(set).map_err(|e| e.to_string())?;
    let path = dir.join(SET_FILE);
    std::fs::write(&path, json).map_err(|e| format!("could not save {}: {e}", path.display()))
}

/// Every set in `dir`, by name.
fn list_in(dir: &Path) -> Vec<BackgroundSet> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<BackgroundSet> =
        entries.filter_map(|e| e.ok()).filter(|e| e.path().is_dir()).filter_map(|e| read_set(&e.path())).collect();
    out.sort_by(|a, b| a.set.name.to_lowercase().cmp(&b.set.name.to_lowercase()).then(a.id.cmp(&b.id)));
    out
}

/// The place a picture is for, from its file name: "Christmas sanctuary
/// prayers.png" is `glass-light`, "Stream_Lower_Third_Box.webp"
/// `lower-third-frame`; the older names ("glass light.jpg") too.
pub fn role_of(file_name: &str) -> Option<&'static str> {
    let stem = Path::new(file_name).file_stem()?.to_str()?;
    let squash = |s: &str| s.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>();
    let squashed = squash(stem);
    // The new names, then the old; the longest first in each ("…lower
    // third box" before "…lower third").
    let by_length = |mut names: Vec<(&'static str, &'static str)>| {
        names.sort_by_key(|(_, n)| std::cmp::Reverse(n.len()));
        names
    };
    let new = by_length(FILE_NAMES.to_vec());
    let old = by_length(ROLES.iter().map(|r| (*r, *r)).collect());
    new.into_iter().chain(old).find(|(_, n)| squashed.contains(&squash(n))).map(|(r, _)| r)
}

/// A folder name for a new set called `name`, not yet used in `dir`.
fn new_id(dir: &Path, name: &str) -> String {
    let base: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let base = if base.is_empty() { "set".to_string() } else { base };
    (1..)
        .map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") })
        .find(|id| !dir.join(id).exists())
        .expect("unbounded")
}

/// Puts `src` in the set as the picture for `role`, in place of any other.
fn put_picture(dir: &Path, role: &str, src: &Path) -> CmdResult<()> {
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("png").to_ascii_lowercase();
    remove_picture(dir, role)?;
    let dest = dir.join(format!("{}.{ext}", file_name(role)));
    std::fs::copy(src, &dest).map_err(|e| format!("could not copy {}: {e}", src.display()))?;
    Ok(())
}

/// Takes out the place's picture, under its new name or its old.
fn remove_picture(dir: &Path, role: &str) -> CmdResult<()> {
    for name in [file_name(role), role] {
        for ext in IMAGE_EXTENSIONS {
            let p = dir.join(format!("{name}.{ext}"));
            if p.exists() {
                std::fs::remove_file(&p).map_err(|e| format!("could not remove {}: {e}", p.display()))?;
            }
        }
    }
    Ok(())
}

fn changed(app: &AppHandle) {
    crate::sync::soon();
    let _ = app.emit(EVENT, ());
}

/// The parish's background sets, by name.
#[tauri::command]
pub fn background_sets(app: AppHandle) -> Vec<BackgroundSet> {
    sets_dir(&app).map(|d| list_in(&d)).unwrap_or_default()
}

/// Makes a set (`id` none) or changes one: its name, and the colours and
/// seasons it is used for. Returns its id.
#[tauri::command]
pub fn background_set_save(app: AppHandle, id: Option<String>, set: SetFile) -> CmdResult<String> {
    let mut set = set;
    set.name = set.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if set.name.is_empty() {
        return Err("give the set a name".into());
    }
    let dir = sets_dir(&app)?;
    let id = id.filter(|i| !i.is_empty()).unwrap_or_else(|| new_id(&dir, &set.name));
    write_set(&set_dir(&app, &id)?, &set)?;
    changed(&app);
    Ok(id)
}

/// Deletes a set and its pictures.
#[tauri::command]
pub fn background_set_delete(app: AppHandle, id: String) -> CmdResult<()> {
    let dir = set_dir(&app, &id)?;
    if dir.join(SET_FILE).is_file() {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("could not delete {}: {e}", dir.display()))?;
    }
    changed(&app);
    Ok(())
}

/// Adds pictures to a set, chosen in a file dialog. With `role`, one
/// picture for that place; without, any number, each put in the place its
/// file name says ("sanctuary-prayers.jpg"). Returns the names of pictures whose
/// place could not be told from their names (they are not added).
#[tauri::command]
pub async fn background_set_add_pictures(app: AppHandle, id: String, role: Option<String>) -> CmdResult<Vec<String>> {
    let dir = set_dir(&app, &id)?;
    if !dir.join(SET_FILE).is_file() {
        return Err("no such background set".into());
    }
    let dialog = app.dialog().file().add_filter("Image", &IMAGE_EXTENSIONS);
    let picked: Vec<PathBuf> = match role.as_deref() {
        Some(r) if !ROLES.contains(&r) => return Err(format!("no place called {r}")),
        Some(_) => dialog.blocking_pick_file().into_iter().collect::<Vec<_>>(),
        None => dialog.blocking_pick_files().unwrap_or_default(),
    }
    .into_iter()
    .filter_map(|f| f.into_path().ok())
    .collect();
    let mut unknown = Vec::new();
    for src in picked {
        let name = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match role.as_deref().or_else(|| role_of(&name)) {
            Some(r) => put_picture(&dir, r, &src)?,
            None => unknown.push(name),
        }
    }
    changed(&app);
    Ok(unknown)
}

/// Takes a picture out of a set (the built-in one stands in again).
#[tauri::command]
pub fn background_set_remove_picture(app: AppHandle, id: String, role: String) -> CmdResult<()> {
    if !ROLES.contains(&role.as_str()) {
        return Err(format!("no place called {role}"));
    }
    remove_picture(&set_dir(&app, &id)?, &role)?;
    changed(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_placed_by_its_name() {
        assert_eq!(role_of("sanctuary-prayers.png"), Some("glass-light"));
        assert_eq!(role_of("Christmas Sanctuary Title.JPG"), Some("glass-dark"));
        assert_eq!(role_of("sanctuary-psalms.webp"), Some("glass-charcoal"));
        assert_eq!(role_of("sanctuary hymn.png"), Some("lyrics"));
        assert_eq!(role_of("Stream_Lower_Third_Box.webp"), Some("lower-third-frame"));
        assert_eq!(role_of("stream-lower-third.png"), Some("lower-third"));
        assert_eq!(role_of("stream-bar-bottom.png"), Some("bar-bottom"));
        assert_eq!(role_of("stream-prayers.png"), Some("panel-dark"));
        assert_eq!(role_of("stream-hymn.png"), Some("panel-light"));
        assert_eq!(role_of("stream welcome.png"), Some("window"));
        // The older names still work.
        assert_eq!(role_of("glass-light.png"), Some("glass-light"));
        assert_eq!(role_of("Christmas Glass Light.JPG"), Some("glass-light"));
        assert_eq!(role_of("LowerThird_Frame.webp"), Some("lower-third-frame"));
        assert_eq!(role_of("lower third.png"), Some("lower-third"));
        assert_eq!(role_of("Panel dark 1920.png"), Some("panel-dark"));
        assert_eq!(role_of("bar_bottom.png"), Some("bar-bottom"));
        assert_eq!(role_of("Easter.png"), None);
    }

    #[test]
    fn sets_are_kept_in_folders() {
        let root = std::env::temp_dir().join(format!("episco-bgsets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let set = SetFile {
            name: "Christmas".into(),
            colors: vec!["White".into()],
            seasons: vec!["Christmas".into()],
            dark_text: true,
        };
        let id = new_id(&root, &set.name);
        assert_eq!(id, "christmas");
        write_set(&root.join(&id), &set).unwrap();
        assert_eq!(new_id(&root, "Christmas"), "christmas-2", "a second set of the same name");
        // A picture in place of another of the same place.
        let src = root.join("in.png");
        std::fs::write(&src, b"png").unwrap();
        let jpg = root.join("in.jpg");
        std::fs::write(&jpg, b"jpg").unwrap();
        // A set made before the new names: its old picture is read…
        std::fs::write(root.join(&id).join("panel-dark.png"), b"old").unwrap();
        assert!(list_in(&root)[0].files["panel-dark"].ends_with("panel-dark.png"));
        // …and replaced by one under the new name.
        put_picture(&root.join(&id), "panel-dark", &src).unwrap();
        assert!(!root.join(&id).join("panel-dark.png").exists());
        assert!(list_in(&root)[0].files["panel-dark"].ends_with("stream-prayers.png"));
        remove_picture(&root.join(&id), "panel-dark").unwrap();
        put_picture(&root.join(&id), "glass-light", &src).unwrap();
        put_picture(&root.join(&id), "glass-light", &jpg).unwrap();
        std::fs::write(root.join(&id).join("notes.png"), b"x").unwrap();
        let sets = list_in(&root);
        assert_eq!(sets.len(), 1);
        assert_eq!(sets[0].set, set);
        assert_eq!(sets[0].files.keys().collect::<Vec<_>>(), ["glass-light"]);
        assert!(sets[0].files["glass-light"].ends_with("sanctuary-prayers.jpg"));
        remove_picture(&root.join(&id), "glass-light").unwrap();
        assert!(list_in(&root)[0].files.is_empty());
        let _ = std::fs::remove_dir_all(root);
    }
}
