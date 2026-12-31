//! Bulletins and officiant scripts: the preview, the Word files, and the
//! parish details printed on them (`parish.json` in the library folder).

use std::path::{Path, PathBuf};

use episco_core::bulletin::{self, BulletinStyle, Doc, DocKind, ParishInfo};
use tauri::{AppHandle, Emitter, State};

use crate::engine::Engine;

type CmdResult<T> = Result<T, String>;

/// Emitted when the parish details change.
pub const EVENT: &str = "episco://parish";

const PARISH_FILE: &str = "parish.json";

fn parish_path(app: &AppHandle) -> CmdResult<PathBuf> {
    crate::storage::data_dir(app, PARISH_FILE)
}

/// The parish details as saved: the logo relative to the library folder,
/// since the folder's path differs on each computer.
fn load_parish(app: &AppHandle) -> ParishInfo {
    parish(app)
}

/// The parish details as saved.
pub(crate) fn parish(app: &AppHandle) -> ParishInfo {
    parish_path(app)
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<ParishInfo>(&s).ok())
        .unwrap_or_default()
        .normalized()
}

/// The parish details as last read, for the stream's welcome slide.
static PARISH: std::sync::RwLock<Option<ParishInfo>> = std::sync::RwLock::new(None);

/// Reads the parish details (at start-up, and when they or the library
/// folder change).
pub fn init(app: &AppHandle) {
    *PARISH.write().unwrap_or_else(|e| e.into_inner()) = Some(load_parish(app));
}

/// The welcome slide for a service, with this parish's name.
pub fn welcome_for(service: &episco_core::Service) -> episco_core::bulletin::Welcome {
    let parish = PARISH.read().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default();
    episco_core::bulletin::welcome(service, &parish)
}

/// The parish details with the logo as a full path (if the file is there).
fn parish_resolved(app: &AppHandle) -> ParishInfo {
    let mut p = load_parish(app);
    let root = crate::storage::local_root(app).ok();
    p.logo = p.logo.and_then(|l| {
        let full = if l.is_absolute() { l } else { root.as_ref()?.join(l) };
        full.is_file().then_some(full)
    });
    p.back_page = p.back_page.and_then(|l| {
        let full = if l.is_absolute() { l } else { root.as_ref()?.join(l) };
        full.is_file().then_some(full)
    });
    p
}

#[tauri::command]
pub fn parish_get(app: AppHandle) -> ParishInfo {
    parish_resolved(&app)
}

/// Saves the parish details. A logo outside the library folder is copied in
/// (as `parish-logo.png` or `.jpg`) so every computer can find it.
#[tauri::command]
pub fn parish_set(app: AppHandle, engine: State<'_, Engine>, mut info: ParishInfo) -> CmdResult<ParishInfo> {
    crate::sync::soon();
    let root = crate::storage::local_root(&app)?;
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    if let Some(logo) = info.logo.take() {
        let rel = match logo.strip_prefix(&root) {
            Ok(rel) => rel.to_path_buf(),
            Err(_) if logo.is_file() => {
                let ext = logo.extension().and_then(|e| e.to_str()).unwrap_or("png").to_ascii_lowercase();
                let name = PathBuf::from(format!("parish-logo.{ext}"));
                std::fs::copy(&logo, root.join(&name)).map_err(|e| format!("could not copy the logo: {e}"))?;
                name
            }
            Err(_) => logo,
        };
        info.logo = Some(rel);
    }
    // The back page's Word file, likewise (as `parish-back-page.docx`).
    if let Some(file) = info.back_page.take() {
        let rel = match file.strip_prefix(&root) {
            Ok(rel) => rel.to_path_buf(),
            Err(_) if file.is_file() => {
                let name = PathBuf::from("parish-back-page.docx");
                std::fs::copy(&file, root.join(&name)).map_err(|e| format!("could not copy the back page: {e}"))?;
                name
            }
            Err(_) => file,
        };
        info.back_page = Some(rel);
    }
    let path = root.join(PARISH_FILE);
    std::fs::write(&path, serde_json::to_string_pretty(&info).map_err(|e| e.to_string())?)
        .map_err(|e| format!("could not save {}: {e}", path.display()))?;
    let _ = app.emit(EVENT, ());
    init(&app);
    // The open service's welcome slide names the parish.
    if engine.service().is_some() {
        let _ = engine.edit_service(|_| Ok(()));
    }
    // How names are read (titles, joining) may have changed.
    crate::prayer_list::follow_open(&app, &engine);
    Ok(parish_resolved(&app))
}

/// The app's own font files, for the Word files.
pub(crate) fn font_files(app: &AppHandle) -> impl Fn(&str) -> Option<Vec<u8>> {
    let pages = app.asset_resolver();
    move |file| {
        // (A page not found is given as the start page.)
        let font = pages.get(file.to_string()).map(|a| a.bytes).filter(|b| b.starts_with(&[0, 1, 0, 0]));
        if font.is_none() {
            tracing::warn!("the font {file} is missing: the Word file goes without it");
        }
        font
    }
}

/// The fonts the bulletin and script can be set in.
#[tauri::command]
pub fn bulletin_fonts() -> &'static [episco_core::fonts::Font] {
    &episco_core::fonts::FONTS
}

/// Sets this service's font for the bulletin and script, and their headers'
/// (`None`: the parish's).
#[tauri::command]
pub fn set_service_fonts(
    engine: State<'_, Engine>,
    font: Option<String>,
    header_font: Option<String>,
) -> CmdResult<()> {
    engine.edit_service(|s| {
        s.font = font;
        s.header_font = header_font;
        s.modified = true;
        Ok(())
    })
}

/// Asks for a logo picture (PNG or JPEG: Word cannot take the others).
#[tauri::command]
pub async fn parish_pick_logo(app: AppHandle) -> Option<PathBuf> {
    use tauri_plugin_dialog::DialogExt;
    app.dialog()
        .file()
        .set_title("Choose the parish logo")
        .add_filter("Picture", &["png", "jpg", "jpeg", "PNG", "JPG", "JPEG"])
        .blocking_pick_file()?
        .into_path()
        .ok()
}

pub(crate) fn build(app: &AppHandle, engine: &Engine, kind: DocKind) -> CmdResult<Doc> {
    let service = engine.service().ok_or("no service is open")?;
    let parish = parish_resolved(app);
    let mut doc = match kind {
        DocKind::Bulletin => bulletin::bulletin(&service, &parish),
        DocKind::Script => bulletin::script(&service, &parish),
        // The names of the sick may be left off the website.
        DocKind::Web => match crate::prayer_list::for_website(app, &service) {
            Some(without) => bulletin::web(&without, &parish),
            None => bulletin::web(&service, &parish),
        },
    };
    // Lines of music may go on different pages; the website has none.
    if kind != DocKind::Web {
        crate::musiclines::split(&mut doc);
    }
    Ok(doc)
}

/// The bulletin or script of the open service, as HTML for the preview.
#[tauri::command]
pub fn bulletin_html(app: AppHandle, engine: State<'_, Engine>, kind: DocKind) -> CmdResult<String> {
    Ok(bulletin::to_html(&build(&app, &engine, kind)?))
}

/// The script with only the Prayers of the People (and the cover, for the
/// service's name and date): for the intercessor to read from.
fn prayers_only(service: &episco_core::Service, mut doc: Doc) -> CmdResult<Doc> {
    let ids: Vec<&str> =
        service.cues.iter().filter(|c| crate::services::is_prayers(c)).map(|c| c.id.as_str()).collect();
    doc.entries.retain(|e| e.cue.as_deref().is_some_and(|id| ids.contains(&id)));
    if doc.entries.is_empty() {
        return Err("this service has no Prayers of the People in the script".to_string());
    }
    for e in &mut doc.entries {
        e.pieces.retain(|p| *p != bulletin::Piece::PageBreak);
    }
    Ok(doc)
}

/// The script, or with `prayers` only the Prayers of the People.
fn build_script(app: &AppHandle, engine: &Engine, kind: DocKind, prayers: bool) -> CmdResult<Doc> {
    let doc = build(app, engine, kind)?;
    if !prayers || kind != DocKind::Script {
        return Ok(doc);
    }
    let service = engine.service().ok_or("no service is open")?;
    prayers_only(&service, doc)
}

/// "2025-11-09 0800 Bulletin".
pub(crate) fn file_stem(service: &episco_core::Service, kind: DocKind) -> String {
    let mut parts = vec![file_stem_date(service)];
    parts.retain(|p| !p.is_empty());
    parts.push(match kind {
        DocKind::Bulletin => "Bulletin".into(),
        DocKind::Script => "Script".into(),
        DocKind::Web => "Website Bulletin".into(),
    });
    parts.join(" ")
}

/// "2025-11-09 0800" (empty if the service has neither).
fn file_stem_date(service: &episco_core::Service) -> String {
    let mut parts = Vec::new();
    if let Some(d) = &service.date {
        parts.push(d.clone());
    }
    if let Some(t) = &service.time {
        parts.push(t.replace(':', ""));
    }
    parts.join(" ")
}

pub(crate) fn open_file(path: &Path) {
    let r = if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(path).spawn()
    } else if cfg!(target_os = "windows") {
        std::process::Command::new("cmd").arg("/C").arg("start").arg("").arg(path).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(path).spawn()
    };
    if let Err(e) = r {
        tracing::warn!("could not open {}: {e}", path.display());
    }
}

/// Saves the bulletin or script as a Word file (asking where, starting in
/// the library's `bulletins` folder) and opens it. Returns the path, or
/// `None` if cancelled.
#[tauri::command]
pub async fn bulletin_export(
    app: AppHandle,
    engine: State<'_, Engine>,
    kind: DocKind,
    prayers_only: Option<bool>,
) -> CmdResult<Option<PathBuf>> {
    let prayers = prayers_only.unwrap_or(false) && kind == DocKind::Script;
    let doc = build_script(&app, &engine, kind, prayers)?;
    let service = engine.service().ok_or("no service is open")?;
    let bytes = episco_core::docx::to_docx(&doc, &font_files(&app))?;
    let dir = crate::storage::data_dir(&app, "bulletins")?;
    let _ = std::fs::create_dir_all(&dir);
    let stem = if prayers {
        format!("{} Prayers of the People", file_stem_date(&service)).trim().to_string()
    } else {
        file_stem(&service, kind)
    };
    let Some(path) =
        crate::commands::pick_save_path(&app, "Word document", "docx", &format!("{stem}.docx"), Some(&dir))
    else {
        return Ok(None);
    };
    std::fs::write(&path, bytes).map_err(|e| format!("could not save {}: {e}", path.display()))?;
    open_file(&path);
    Ok(Some(path))
}

/// Saves the bulletin (or script) as a PDF ready to print, asking where
/// (starting in the library's `bulletins` folder), and opens it. The
/// bulletin's pages are laid out as a booklet: two to each side of the
/// sheet, to print on both sides (flipping on the short edge) and fold.
/// The PDF is made from the Word file by Word or LibreOffice. Returns the
/// path, or `None` if cancelled.
#[tauri::command]
pub async fn bulletin_pdf(
    app: AppHandle,
    engine: State<'_, Engine>,
    kind: DocKind,
    prayers_only: Option<bool>,
) -> CmdResult<Option<PathBuf>> {
    let prayers = prayers_only.unwrap_or(false) && kind == DocKind::Script;
    let doc = build_script(&app, &engine, kind, prayers)?;
    let service = engine.service().ok_or("no service is open")?;
    let docx = episco_core::docx::to_docx_for_pdf(&doc, &font_files(&app))?;
    let dir = crate::storage::data_dir(&app, "bulletins")?;
    let _ = std::fs::create_dir_all(&dir);
    let stem = if prayers {
        format!("{} Prayers of the People", file_stem_date(&service)).trim().to_string()
    } else {
        file_stem(&service, kind)
    };
    let suggested = if kind == DocKind::Bulletin { format!("{stem} (booklet).pdf") } else { format!("{stem}.pdf") };
    let Some(path) = crate::commands::pick_save_path(&app, "PDF", "pdf", &suggested, Some(&dir)) else {
        return Ok(None);
    };
    // Word or LibreOffice takes a moment: apart from the window.
    let booklet = kind == DocKind::Bulletin;
    let out = path.clone();
    let word_dir = dir.clone();
    tauri::async_runtime::spawn_blocking(move || -> CmdResult<()> {
        let work = std::env::temp_dir().join(format!("episco-pdf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&work);
        std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
        let file = work.join("bulletin.docx");
        std::fs::write(&file, docx).map_err(|e| e.to_string())?;
        let made = crate::pdf::docx_to_pdf(&file, &work, &word_dir)
            .and_then(|pdf| std::fs::read(pdf).map_err(|e| e.to_string()));
        let _ = std::fs::remove_dir_all(&work);
        let pages = made?;
        // The back page stays on the back: blank pages go before it.
        let back_last = doc.back.is_some();
        let bytes = if booklet { episco_core::booklet::impose(&pages, back_last)? } else { pages };
        std::fs::write(&out, bytes).map_err(|e| format!("could not save {}: {e}", out.display()))
    })
    .await
    .map_err(|e| e.to_string())??;
    open_file(&path);
    Ok(Some(path))
}

/// The website bulletin, ready to paste, and what happened to its pictures.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct WebBulletin {
    pub html: String,
    /// The pictures' files, all together, before and after making them
    /// smaller for the web (bytes).
    pub pictures_before: usize,
    pub pictures_after: usize,
    /// Pictures left out, each "name: why".
    pub left_out: Vec<String>,
}

/// The website bulletin of the open service as one piece of HTML, its
/// styles and pictures in it (made smaller for a web page): to paste into
/// a Squarespace Code Block.
#[tauri::command]
pub async fn bulletin_web(app: AppHandle, engine: State<'_, Engine>) -> CmdResult<WebBulletin> {
    let doc = build(&app, &engine, DocKind::Web)?;
    let root = engine.service().and_then(|s| s.library_root.clone());
    // Making pictures smaller takes a moment: apart from the window.
    tauri::async_runtime::spawn_blocking(move || {
        let mut out = WebBulletin::default();
        let mut done: std::collections::HashMap<PathBuf, Option<String>> = Default::default();
        let html = bulletin::to_web_html(&doc, |p, logo| {
            let path = episco_core::portable::resolve(&p.to_string_lossy(), root.as_deref())?;
            if let Some(url) = done.get(&path) {
                return url.clone();
            }
            let width = if logo { crate::webimage::LOGO_WIDTH } else { crate::webimage::MUSIC_WIDTH };
            let url = match crate::webimage::for_web(&path, width) {
                Ok(w) => {
                    out.pictures_before += w.before;
                    out.pictures_after += w.bytes.len();
                    Some(w.data_url())
                }
                Err(why) => {
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    out.left_out.push(format!("{name}: {why}"));
                    None
                }
            };
            done.insert(path, url.clone());
            url
        });
        out.html = html;
        out
    })
    .await
    .map_err(|e| e.to_string())
}

/// Sets how an item appears in the website bulletin (`None`: as printed).
#[tauri::command]
pub fn set_cue_web(engine: State<'_, Engine>, id: String, style: Option<BulletinStyle>) -> CmdResult<()> {
    engine.edit_service(|s| {
        let mut overrides = s.cue(&id).ok_or("no such cue")?.overrides.clone();
        overrides.web = style;
        s.set_overrides(&id, overrides).map_err(|e| e.to_string())
    })
}

/// Sets how an item appears in the bulletin (`None`: its default).
#[tauri::command]
pub fn set_cue_bulletin(engine: State<'_, Engine>, id: String, style: Option<BulletinStyle>) -> CmdResult<()> {
    engine.edit_service(|s| {
        let mut overrides = s.cue(&id).ok_or("no such cue")?.overrides.clone();
        overrides.bulletin = style;
        s.set_overrides(&id, overrides).map_err(|e| e.to_string())
    })
}

/// Sets this service's bulletin paper (`None`: the parish's).
#[tauri::command]
pub fn set_service_paper(engine: State<'_, Engine>, paper: Option<bulletin::BulletinPaper>) -> CmdResult<()> {
    engine.edit_service(|s| {
        s.paper = paper;
        s.modified = true;
        Ok(())
    })
}

/// Sets where this service's cover picture goes (`None`: as the parish has it).
#[tauri::command]
pub fn set_service_cover(engine: State<'_, Engine>, layout: Option<bulletin::CoverLayout>) -> CmdResult<()> {
    engine.edit_service(|s| {
        s.cover_layout = layout;
        s.modified = true;
        Ok(())
    })
}

/// Sets the size of the picture above the title on this service's title
/// page (`None`: medium).
#[tauri::command]
pub fn set_service_cover_size(engine: State<'_, Engine>, size: Option<bulletin::CoverSize>) -> CmdResult<()> {
    engine.edit_service(|s| {
        s.cover_size = size;
        s.modified = true;
        Ok(())
    })
}

/// Sets the caption under the picture on this service's title page (empty:
/// none).
#[tauri::command]
pub fn set_service_cover_caption(engine: State<'_, Engine>, caption: Option<String>) -> CmdResult<()> {
    let caption = caption.map(|c| c.trim().to_string()).filter(|c| !c.is_empty());
    engine.edit_service(|s| {
        s.cover_caption = caption;
        s.modified = true;
        Ok(())
    })
}

/// Writes a line typed into the bulletin's header (its title, day, date,
/// caption or the words above the picture) to this service.
#[tauri::command]
pub fn bulletin_set_cover_line(
    app: AppHandle,
    engine: State<'_, Engine>,
    line: bulletin::CoverLine,
    text: String,
) -> CmdResult<()> {
    let parish = parish(&app);
    engine.edit_service(|s| {
        bulletin::set_cover_line(s, &parish, line, &text);
        s.modified = true;
        Ok(())
    })
}

/// A picked picture inside the parish library folder: one outside it is
/// copied into its `media` folder, so every computer can find it.
pub(crate) fn into_library(root: &Path, file: &Path) -> CmdResult<PathBuf> {
    if file.starts_with(root) {
        return Ok(file.to_path_buf());
    }
    let dir = root.join("media");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = file.file_name().ok_or("no file name")?;
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = file.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
    let bytes = std::fs::read(file).map_err(|e| format!("could not read {}: {e}", file.display()))?;
    let mut dest = dir.join(name);
    let mut n = 2;
    // A different picture of the same name already there: a new name.
    while dest.exists() && std::fs::read(&dest).ok().as_deref() != Some(&bytes[..]) {
        dest = dir.join(format!("{stem}-{n}.{ext}"));
        n += 1;
    }
    if !dest.exists() {
        std::fs::write(&dest, &bytes).map_err(|e| format!("could not copy the picture: {e}"))?;
    }
    Ok(dest)
}

/// Sets a picture (from the media library, chosen in the app's media
/// chooser) for this service's bulletin cover, in place of the parish logo.
/// PNG or JPEG only: Word cannot take the others.
#[tauri::command]
pub fn set_service_cover_image(app: AppHandle, engine: State<'_, Engine>, path: PathBuf) -> CmdResult<()> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
        return Err("The cover picture must be a PNG or JPEG: Word cannot print the others.".into());
    }
    if !path.is_file() {
        return Err(format!("{} is not there", path.display()));
    }
    let root = crate::storage::local_root(&app)?;
    let path = into_library(&root, &path)?;
    crate::sync::soon();
    let value = episco_core::portable::to_portable(&path.to_string_lossy(), &root)
        .unwrap_or_else(|| path.to_string_lossy().into_owned());
    engine.edit_service(|s| {
        s.cover_image = Some(value);
        s.modified = true;
        Ok(())
    })
}

/// Asks for a Word file laid out as this service's bulletin back page, in
/// place of the parish's. Returns whether one was chosen.
#[tauri::command]
pub async fn pick_service_back_page(app: AppHandle, engine: State<'_, Engine>) -> CmdResult<bool> {
    use tauri_plugin_dialog::DialogExt;
    let Some(file) = app
        .dialog()
        .file()
        .set_title("Choose a Word file for this service's back page")
        .add_filter("Word document", &["docx", "DOCX"])
        .blocking_pick_file()
    else {
        return Ok(false);
    };
    let file = file.into_path().map_err(|e| e.to_string())?;
    // Read now, so a file Word cannot be given is refused at once.
    let bytes = std::fs::read(&file).map_err(|e| format!("could not read {}: {e}", file.display()))?;
    episco_core::backpage::BackPage::read(&bytes).map_err(|e| format!("That file can't be the back page: {e}."))?;
    let root = crate::storage::local_root(&app)?;
    let path = into_library(&root, &file)?;
    crate::sync::soon();
    let value = episco_core::portable::to_portable(&path.to_string_lossy(), &root)
        .unwrap_or_else(|| path.to_string_lossy().into_owned());
    engine.edit_service(|s| {
        s.back_page = Some(value);
        s.no_back_page = false;
        s.modified = true;
        Ok(())
    })?;
    Ok(true)
}

/// This service's back page: `"usual"`, the parish's (its Word file, or
/// made from its details); `"none"`, made from the parish details, with no
/// Word file. Its own Word file is chosen with `pick_service_back_page`.
#[tauri::command]
pub fn set_service_back_page(engine: State<'_, Engine>, mode: String) -> CmdResult<()> {
    let none = match mode.as_str() {
        "usual" => false,
        "none" => true,
        _ => return Err(format!("no such back page choice: {mode}")),
    };
    engine.edit_service(|s| {
        s.back_page = None;
        s.no_back_page = none;
        s.modified = true;
        Ok(())
    })
}

/// Opens the open service's back page (its own, else the parish's) in Word,
/// to change it there; the preview shows the change once it is saved.
#[tauri::command]
pub fn open_back_page(app: AppHandle, engine: State<'_, Engine>) -> CmdResult<()> {
    let doc = build(&app, &engine, DocKind::Bulletin)?;
    let file = doc.back.and_then(|p| p.back_page).ok_or("this bulletin has no back page from Word")?;
    open_file(&file);
    Ok(())
}

/// Asks for a Word file for the parish's usual back page.
#[tauri::command]
pub async fn parish_pick_back_page(app: AppHandle) -> CmdResult<Option<PathBuf>> {
    use tauri_plugin_dialog::DialogExt;
    let Some(file) = app
        .dialog()
        .file()
        .set_title("Choose a Word file for the bulletin's back page")
        .add_filter("Word document", &["docx", "DOCX"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let file = file.into_path().map_err(|e| e.to_string())?;
    let bytes = std::fs::read(&file).map_err(|e| format!("could not read {}: {e}", file.display()))?;
    episco_core::backpage::BackPage::read(&bytes).map_err(|e| format!("That file can't be the back page: {e}."))?;
    Ok(Some(file))
}

/// Goes back to the parish logo on this service's bulletin cover.
#[tauri::command]
pub fn clear_service_cover_image(engine: State<'_, Engine>) -> CmdResult<()> {
    engine.edit_service(|s| {
        s.cover_image = None;
        s.modified = true;
        Ok(())
    })
}

/// Sets how a hymn appears in the script (`None`: its default).
#[tauri::command]
pub fn set_cue_script(engine: State<'_, Engine>, id: String, style: Option<BulletinStyle>) -> CmdResult<()> {
    engine.edit_service(|s| {
        let mut overrides = s.cue(&id).ok_or("no such cue")?.overrides.clone();
        overrides.script = style;
        s.set_overrides(&id, overrides).map_err(|e| e.to_string())
    })
}

/// Sets the service's start time (`"08:00"`), or clears it.
#[tauri::command]
pub fn set_service_time(engine: State<'_, Engine>, time: Option<String>) -> CmdResult<()> {
    let time = time.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    if let Some(t) = &time {
        bulletin::time_phrase(t).ok_or_else(|| format!("“{t}” is not a time like 08:00 or 10:30"))?;
    }
    engine.edit_service(|s| {
        // A date line typed into the header has the old time in it.
        if s.time != time {
            s.cover_when = None;
        }
        s.time = time;
        s.modified = true;
        Ok(())
    })
}

/// The style each item has by default and now, for the planner's list.
#[derive(serde::Serialize)]
pub struct CueBulletin {
    id: String,
    style: BulletinStyle,
    default: BulletinStyle,
    /// How it appears in the script, and how it would by default.
    script: BulletinStyle,
    script_default: BulletinStyle,
    /// How it appears in the website bulletin, and how it would unless
    /// chosen (as printed).
    web: BulletinStyle,
    web_default: BulletinStyle,
    /// A reading or Gospel (its text can be pasted in).
    reading: bool,
    /// A reading whose text has not been added yet.
    needs_text: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    citation: Option<String>,
    /// The Bible version of the text it has ("NRSVue").
    #[serde(skip_serializing_if = "Option::is_none")]
    bible: Option<String>,
    /// What the item still needs before Sunday, in plain words.
    #[serde(skip_serializing_if = "Option::is_none")]
    todo: Option<String>,
    /// The Prayer Book's own text: it cannot be edited in the preview.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    protected: bool,
}

/// The places for names a Eucharistic Prayer still has, not filled in, as To
/// do says it: Prayer B's saint ("with [N. and] all your saints"; the first
/// bracket may be missing, as in the built-in text), or Prayer D's "(NN.
/// and)", "[Remember N.]" and "(with N.)". An initial in a name ("James N.
/// Smith") has no bracket by it. Rubrics don't count.
fn names_left(doc: &episco_core::LiturgyDocument) -> Option<String> {
    use episco_core::Block;
    let (mut saint, mut others) = (false, false);
    for b in &doc.blocks {
        if !matches!(b, Block::Paragraph { role, .. } if !role.as_ref().is_some_and(|r| r.is_rubric())) {
            continue;
        }
        let text = b.plain_text();
        let words: Vec<&str> = text.split_whitespace().collect();
        for (i, w) in words.iter().enumerate() {
            let name = w.trim_start_matches(['[', '(']);
            let after = name.strip_prefix("NN.").or_else(|| name.strip_prefix("N."));
            let Some(after) = after.filter(|a| !a.starts_with(char::is_alphanumeric)) else { continue };
            let next = words.get(i + 1).copied().unwrap_or("");
            if matches!(*w, "N." | "[N.") && next.starts_with("and]") {
                saint = true;
            } else if name.len() < w.len() || after.starts_with([']', ')']) || next.starts_with("and)") {
                others = true;
            }
        }
    }
    match (saint, others) {
        (_, true) => Some("Fill in the names at “N.” and “NN.”, or take them out".into()),
        (true, false) => Some("Name the saint at “[N. and]”, or take it out".into()),
        _ => None,
    }
}

/// What an item still needs: a reading's text, a hymn chosen, the preacher.
pub fn todo(c: &episco_core::Cue) -> Option<String> {
    use episco_core::{Block, ElementCategory};
    let doc = c.document()?;
    if bulletin::needs_text(c) {
        return Some("Add the reading's text".into());
    }
    match c.category {
        ElementCategory::Hymn => {
            // Only the "Choose this hymn" note: no title, number or verses yet.
            let words = doc
                .blocks
                .iter()
                .any(|b| matches!(b, Block::Paragraph { role, .. } if role.as_ref().is_none_or(|r| !r.is_rubric())));
            let picture = doc.meta.extra(bulletin::HYMN_IMAGE).is_some_and(|v| !v.trim().is_empty());
            (!words && !picture && doc.meta.hymn_number.is_none()).then(|| "Choose the hymn".into())
        }
        ElementCategory::Homily => {
            doc.meta.extra("preacher").is_none_or(|p| p.trim().is_empty()).then(|| "Name the preacher".into())
        }
        // A psalm with no music chosen, unless it is said.
        ElementCategory::Psalm => {
            let said = doc.meta.extra(crate::library::PSALM_SAID) == Some("true");
            let music = doc.blocks.iter().any(|b| matches!(b, Block::Image { src, .. } if !src.trim().is_empty()))
                || doc.meta.extra("setting_image").is_some_and(|v| !v.trim().is_empty());
            (!said && !music).then(|| "Choose the psalm's music".into())
        }
        // An anthem added with no title yet (its title is the piece's own).
        ElementCategory::Anthem => {
            (doc.meta.title.trim().is_empty() && doc.meta.extra("composer").is_none()).then(|| "Name the anthem".into())
        }
        ElementCategory::EucharisticPrayer => names_left(doc),
        _ => None,
    }
}

#[tauri::command]
pub fn bulletin_styles(engine: State<'_, Engine>) -> Vec<CueBulletin> {
    engine
        .service()
        .map(|s| {
            s.cues
                .iter()
                .map(|c| CueBulletin {
                    id: c.id.clone(),
                    style: bulletin::style_of(c),
                    default: bulletin::default_style(c),
                    script: bulletin::script_style_of(c),
                    script_default: bulletin::script_default(c),
                    web: bulletin::web_style_of(c),
                    web_default: bulletin::web_default(c),
                    reading: matches!(
                        c.category,
                        episco_core::ElementCategory::Reading | episco_core::ElementCategory::Gospel
                    ),
                    needs_text: bulletin::needs_text(c),
                    citation: c.document().and_then(|d| d.meta.citation.clone()).filter(|x| !x.trim().is_empty()),
                    bible: c.document().and_then(|d| d.meta.extra("bible")).map(String::from),
                    todo: todo(c),
                    protected: c.document().is_some_and(|d| d.meta.is_prayer_book_text()),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Writes an edit typed into the bulletin or script preview back to the
/// item (so the slides change too).
#[tauri::command]
pub fn bulletin_edit(
    engine: State<'_, Engine>,
    id: String,
    block: usize,
    line: Option<usize>,
    edit: bulletin::LineEdit,
) -> CmdResult<()> {
    engine.edit_service(|s| {
        let doc = s.cue(&id).and_then(|c| c.document()).ok_or("no such item")?;
        let new = bulletin::edit_line(doc, block, line, edit)?;
        if &new != doc {
            s.set_document(&id, new).map_err(|e| e.to_string())?;
        }
        Ok(())
    })
}

/// Renames an item from the preview (empty: back to the item's own title).
#[tauri::command]
pub fn bulletin_set_title(engine: State<'_, Engine>, id: String, title: String) -> CmdResult<()> {
    engine.edit_service(|s| {
        let cue = s.cue(&id).ok_or("no such item")?;
        let own = cue.document().map(|d| d.meta.service_title()).unwrap_or_default();
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut overrides = cue.overrides.clone();
        overrides.title = (!title.is_empty() && title != own).then_some(title);
        if overrides != cue.overrides {
            s.set_overrides(&id, overrides).map_err(|e| e.to_string())?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_left_to_do() {
        let hymn = crate::services::hymn_cue("Entrance Hymn").unwrap();
        assert_eq!(todo(&hymn).as_deref(), Some("Choose the hymn"));
        let mut sermon = crate::services::sermon_cue();
        assert_eq!(todo(&sermon).as_deref(), Some("Name the preacher"));
        let psalm = |extra: &str| {
            let doc: episco_core::LiturgyDocument = format!(
                "---\ntitle: Psalm 126\ntype: psalm\n{extra}---\n[1] When the Lord restored the fortunes of Zion\n"
            )
            .parse()
            .unwrap();
            episco_core::Cue::liturgy("psalm", doc, None, Default::default())
        };
        assert_eq!(todo(&psalm("")).as_deref(), Some("Choose the psalm's music"));
        assert_eq!(todo(&psalm("psalm_said: true\n")), None, "said, with no music");
        assert_eq!(todo(&psalm("setting_image: tone.png\n")), None);
        if let episco_core::CueContent::Liturgy { document, .. } = &mut sermon.content {
            document.meta.extra.push(("preacher".into(), "Jane Doe".into()));
        }
        assert_eq!(todo(&sermon), None);
        let chosen: episco_core::LiturgyDocument =
            "---\ntitle: Lift Up Your Heads\ntype: hymn\nhymn_number: 436\n---\n[1] Lift up your heads\n"
                .parse()
                .unwrap();
        let chosen = episco_core::Cue::liturgy("h", chosen, None, Default::default());
        assert_eq!(todo(&chosen), None);
    }

    #[test]
    fn names_not_filled_in_a_eucharistic_prayer_are_left_to_do() {
        let left = Some("Name the saint at “[N. and]”, or take it out");
        let built_in = |id: &str| {
            let doc = crate::library::builtin_doc(id).unwrap();
            todo(&episco_core::Cue::liturgy("ep", doc, None, Default::default()))
        };
        assert_eq!(built_in("eucharistic-prayer-b").as_deref(), left);
        let names = Some("Fill in the names at “N.” and “NN.”, or take them out");
        assert_eq!(built_in("eucharistic-prayer-d").as_deref(), names);
        for id in
            ["eucharistic-prayer-a", "eucharistic-prayer-c", "rite1/eucharistic-prayer-1", "rite1/eucharistic-prayer-2"]
        {
            assert_eq!(built_in(id), None, "{id}");
        }
        assert_eq!(built_in("sursum-corda"), None);

        let prayer = |words: &str| {
            let doc: episco_core::LiturgyDocument =
                format!("---\ntitle: Prayer\ntype: eucharistic_prayer\n---\n{words}\n").parse().unwrap();
            todo(&episco_core::Cue::liturgy("ep", doc, None, Default::default()))
        };
        assert_eq!(prayer("[Celebrant] where, with [*N.* and] all your saints").as_deref(), left);
        assert_eq!(prayer("[Celebrant] where, with [N.\nand] all your saints").as_deref(), left);
        assert_eq!(prayer("[Celebrant] where, with James and all your saints"), None);
        assert_eq!(prayer("[Celebrant] where, with all your saints"), None);
        // Each of Prayer D's places on its own.
        assert_eq!(prayer("[Celebrant] [Remember (NN. and) all who minister in your Church.]").as_deref(), names);
        assert_eq!(prayer("[Celebrant] [Remember all your people.] [Remember *N.*]").as_deref(), names);
        assert_eq!(prayer("[Celebrant] apostles, and martyrs, (with N.) and] all the saints").as_deref(), names);
        assert_eq!(prayer("[Celebrant] [Remember James N. Smith and all who minister]"), None, "an initial");
        assert_eq!(prayer("[Rubric] *Name a saint at [N. and]*"), None);
    }
}
