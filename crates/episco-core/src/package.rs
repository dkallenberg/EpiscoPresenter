//! The files a service needs besides its texts: the pictures, videos and
//! music on its slides, and those only its bulletin prints. The first part of
//! the service package (a service and everything it uses, as one checked
//! list); for now it tells whoever marks a service Ready what is missing.
//!
//! Slide layouts, background sets chosen by colour or season and the parish
//! details are not listed: they are the parish's, not the service's, and the
//! built-in ones stand in where there are none.

use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use crate::document::Block;
use crate::look::ResolvedLook;
use crate::portable::PREFIX;
use crate::service::{CueContent, Service};

/// Why a file won't be there on another computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    /// It isn't where the service says.
    Missing,
    /// It is outside the parish library and the service's own folder, so
    /// only this computer has it.
    OnlyHere,
}

/// A file a service uses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ServiceFile {
    /// As the service names it (`library:media/x.png`), without a PDF's page.
    pub path: String,
    /// Where it is on this computer (or would be).
    pub full: PathBuf,
    /// The items that use it, by title; none for the bulletin's cover and
    /// back page.
    pub used_by: Vec<String>,
    /// Only the printed bulletin and script use it, not the screens.
    pub bulletin_only: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<Problem>,
}

/// Whether a background or picture names a file, rather than a colour, a
/// built-in design, the camera, a Google Slides deck or something on the web.
fn names_a_file(value: &str) -> bool {
    let v = value.trim().to_ascii_lowercase();
    let other = ["#", "rgb", "hsl", "builtin:", "deck:", "http:", "https:", "data:", "blob:", "asset:"];
    !v.is_empty() && v != crate::look::KEY_BACKGROUND && v != "camera" && !other.iter().any(|p| v.starts_with(p))
}

/// `talk.pdf#page=3` → `talk.pdf`.
fn without_page(value: &str) -> &str {
    match value.rsplit_once("#page=") {
        Some((file, page)) if !page.is_empty() && page.bytes().all(|b| b.is_ascii_digit()) => file,
        _ => value,
    }
}

struct List<'a> {
    /// The parish library folder on this computer.
    root: Option<&'a Path>,
    /// The service's own folder.
    folder: &'a Path,
    files: Vec<ServiceFile>,
}

impl List<'_> {
    /// Adds the file `value` names, looked for from the folder `from`.
    fn add(&mut self, value: &str, from: &Path, item: Option<&str>, bulletin_only: bool) {
        let value = without_page(value.trim());
        if !names_a_file(value) {
            return;
        }
        let inside = |rel: &str| !Path::new(rel).components().any(|c| matches!(c, Component::ParentDir));
        let (full, travels) = match value.strip_prefix(PREFIX) {
            Some(rel) => (self.root.unwrap_or(Path::new("")).join(rel), inside(rel)),
            // A full path means nothing on another computer, wherever it is.
            None if is_full_path(value) => (PathBuf::from(value), false),
            None => (from.join(value), from.starts_with(self.folder) && inside(value)),
        };
        let at = match self.files.iter().position(|f| f.path == value && f.full == full) {
            Some(at) => at,
            None => {
                let problem = match (full.is_file(), travels) {
                    (false, _) => Some(Problem::Missing),
                    (true, false) => Some(Problem::OnlyHere),
                    (true, true) => None,
                };
                self.files.push(ServiceFile {
                    path: value.to_string(),
                    full,
                    used_by: Vec::new(),
                    bulletin_only: true,
                    problem,
                });
                self.files.len() - 1
            }
        };
        let file = &mut self.files[at];
        file.bulletin_only &= bulletin_only;
        if let Some(item) = item.filter(|i| !file.used_by.iter().any(|u| u == i)) {
            file.used_by.push(item.to_string());
        }
    }
}

/// A full path, as any computer writes one (`/Users/…`, `C:\…`, `\\server\…`).
fn is_full_path(value: &str) -> bool {
    let b = value.as_bytes();
    value.starts_with(['/', '\\'])
        || (b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'/' | b'\\'))
}

/// Every file `service` uses, in the order it uses them. `folder` is the
/// service's own folder (its plan's), `root` the parish library.
pub fn files(service: &Service, folder: &Path, root: Option<&Path>) -> Vec<ServiceFile> {
    let mut list = List { root, folder, files: Vec::new() };
    for cue in &service.cues {
        let item = Some(cue.title.as_str());
        for ResolvedLook { background, blank, .. } in [&cue.sanctuary, &cue.stream] {
            if !blank {
                list.add(background, folder, item, false);
            }
        }
        let CueContent::Liturgy { document, source, .. } = &cue.content else { continue };
        let from = source.as_deref().and_then(Path::parent).unwrap_or(folder);
        // A text kept outside the service's folder doesn't go with it.
        if let Some(text) = source.as_deref().filter(|s| !s.starts_with(folder)) {
            list.add(&text.to_string_lossy(), folder, item, false);
        }
        for b in &document.blocks {
            if let Block::Image { src, .. } = b {
                list.add(src, from, item, false);
            }
        }
        for (key, value) in &document.meta.extra {
            match key.as_str() {
                // A psalm's music is on the stream as well as in print.
                "media" | "setting_image" => list.add(value, from, item, false),
                crate::bulletin::HYMN_IMAGE => list.add(value, from, item, true),
                _ => {}
            }
        }
    }
    for value in service.cover_image.iter().chain(service.back_page.iter().filter(|_| !service.no_back_page)) {
        list.add(value, folder, None, true);
    }
    list.files
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(p: &Path, text: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    #[test]
    fn every_file_a_service_uses_and_what_is_wrong() {
        let base = std::env::temp_dir().join(format!("episco-package-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (root, folder) = (base.join("library"), base.join("services/one"));
        for f in ["media/psalm.png", "media/talk.pdf", "media/film.mp4", "media/score.png"] {
            write(&root.join(f), "x");
        }
        let desktop = base.join("Desktop/photo.jpg");
        write(&desktop, "x");
        write(&folder.join("backgrounds/glass.jpg"), "x");
        write(
            &folder.join("liturgies/a.ewm"),
            "---\ntitle: Psalm\ntype: psalm\nsetting_image: library:media/score.png\n---\n![A](library:media/psalm.png)\n",
        );
        write(
            &folder.join("liturgies/b.ewm"),
            &format!(
                "---\ntitle: Slides\nmedia: library:media/film.mp4\nhymn_image: library:media/gone.png\n---\n\
                 ![1](library:media/talk.pdf#page=1)\n\n---\n\n![2](library:media/talk.pdf#page=2)\n\n---\n\n\
                 ![Web](https://example.org/x.png)\n\n---\n\n![Deck](deck:https://docs.google.com/x#page=1)\n\n---\n\n\
                 ![A](library:media/psalm.png)\n\n---\n\n![Mine]({})\n\n---\n\n![Up](library:../Desktop/photo.jpg)\n",
                desktop.display()
            ),
        );
        write(
            &folder.join("service.toml"),
            "title = \"T\"\ncover_image = \"library:media/cover.png\"\n\n[[cue]]\nfile = \"liturgies/a.ewm\"\n\
             [cue.sanctuary]\nbackground = \"backgrounds/glass.jpg\"\n[cue.stream]\nbackground = \"library:media/lost.png\"\n\n\
             [[cue]]\nfile = \"liturgies/b.ewm\"\n[cue.sanctuary]\nbackground = \"#000000\"\n[cue.stream]\n\
             background = \"library:media/unused.png\"\nblank = true\n",
        );
        let service = Service::load_plan(folder.join("service.toml")).unwrap().service;
        let list = files(&service, &folder, Some(&root));
        let get = |p: &str| list.iter().find(|f| f.path == p).unwrap_or_else(|| panic!("{p} not in {list:#?}"));

        assert_eq!(get("backgrounds/glass.jpg").problem, None);
        assert_eq!(get("library:media/film.mp4").problem, None);
        let psalm = get("library:media/psalm.png");
        assert_eq!((psalm.problem, psalm.used_by.as_slice()), (None, &["Psalm".to_string(), "Slides".into()][..]));
        assert_eq!(list.iter().filter(|f| f.path.contains("talk.pdf")).count(), 1, "a PDF once, whatever its pages");
        assert_eq!(get("library:media/lost.png").problem, Some(Problem::Missing));
        assert_eq!(get(&desktop.to_string_lossy()).problem, Some(Problem::OnlyHere));
        assert_eq!(get("library:../Desktop/photo.jpg").problem, Some(Problem::OnlyHere));
        let (score, gone, cover) =
            (get("library:media/score.png"), get("library:media/gone.png"), get("library:media/cover.png"));
        assert!(!score.bulletin_only && score.problem.is_none(), "a psalm's music is on the stream too");
        assert!(gone.bulletin_only && gone.problem == Some(Problem::Missing));
        assert!(cover.bulletin_only && cover.used_by.is_empty() && cover.problem == Some(Problem::Missing));
        assert!(!psalm.bulletin_only);
        assert_eq!(list.len(), 10, "nothing from the web, no colours, nothing behind a blank: {list:#?}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn full_paths_from_any_computer() {
        for p in ["/Users/x/a.png", "C:\\a.png", "G:/My Drive/a.png", "\\\\server\\a.png"] {
            assert!(is_full_path(p), "{p}");
        }
        assert!(!is_full_path("media/a.png") && !is_full_path("a:b"));
        assert_eq!(without_page("a#page=x.pdf"), "a#page=x.pdf");
    }

    #[test]
    fn the_example_service_has_all_its_files() {
        let plan = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/service.toml");
        let s = Service::load_plan(&plan).unwrap().service;
        let bad: Vec<_> = files(&s, plan.parent().unwrap(), None).into_iter().filter(|f| f.problem.is_some()).collect();
        assert!(bad.is_empty(), "{bad:#?}");
    }
}
