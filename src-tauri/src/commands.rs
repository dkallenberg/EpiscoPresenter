//! Tauri commands invoked from the web front-end.

use episco_core::bulletin::BulletinStyle;
use episco_core::music::Music;
use std::path::{Path, PathBuf};

use episco_core::ewm::{self, Parsed};
use episco_core::look::{default_look, BUILTIN_BACKGROUNDS, DEFAULT_KEY_COLOR};
use episco_core::role::RoleStyle;
use episco_core::service::Loaded;
use episco_core::{
    AnnouncementMode, Command, Cue, CueLooks, CueOverrides, ElementCategory, Layout, LiturgicalColor, LiturgyDocument,
    Look, Output, Role, Season, Service,
};
use episco_sync::NodeConfig;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::engine::{Engine, Snapshot};

type CmdResult<T> = Result<T, String>;

// ---- node & presentation -------------------------------------------------

#[tauri::command]
pub fn get_node_config(config: State<'_, NodeConfig>) -> NodeConfig {
    config.inner().clone()
}

/// This computer's part in a two-computer setup, and how the other one
/// finds it.
#[derive(Serialize)]
pub struct NodeInfo {
    config: NodeConfig,
    /// This computer's addresses on the local network (for the other one).
    addresses: Vec<String>,
    /// Its Bonjour name (`Sanctuary-Mac-mini.local`), on a Mac.
    host: Option<String>,
    /// The tablet remote's address, on a computer that serves it.
    remote: Option<RemoteInfo>,
}

/// Where a tablet finds the remote (see `episco_sync::remote`).
#[derive(Serialize)]
pub struct RemoteInfo {
    /// `http://192.168.1.20:7878/` (with the access code, if there is one).
    url: String,
    /// The same as a QR code (SVG), for a tablet's camera.
    qr_svg: Option<String>,
}

#[tauri::command]
pub fn node_info(config: State<'_, NodeConfig>, engine: State<'_, Engine>) -> NodeInfo {
    let config = config.inner().clone();
    let (addresses, host) = (local_addresses(), local_host());
    let serving = config.role.hosts_sync() && engine.snapshot().link.online;
    let remote = serving.then(|| addresses.first().or(host.as_ref()).cloned()).flatten().map(|at| {
        let url = episco_sync::remote_url(&at, config.sync_listen.port(), config.access_token.as_deref());
        RemoteInfo { qr_svg: qr_svg(&url), url }
    });
    NodeInfo { config, addresses, host, remote }
}

/// `text` as a QR code, drawn as SVG.
fn qr_svg(text: &str) -> Option<String> {
    let code = qrcode::QrCode::new(text.as_bytes()).ok()?;
    Some(
        code.render::<qrcode::render::svg::Color>()
            .min_dimensions(180, 180)
            .dark_color(qrcode::render::svg::Color("#000000"))
            .light_color(qrcode::render::svg::Color("#ffffff"))
            .build(),
    )
}

/// The local network address this computer would use (no packet is sent).
fn local_addresses() -> Vec<String> {
    let probe = || -> std::io::Result<std::net::IpAddr> {
        let s = std::net::UdpSocket::bind("0.0.0.0:0")?;
        s.connect("192.0.2.1:9")?;
        Ok(s.local_addr()?.ip())
    };
    probe()
        .ok()
        .filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
        .map(|ip| vec![ip.to_string()])
        .unwrap_or_default()
}

fn local_host() -> Option<String> {
    let out = std::process::Command::new("scutil").args(["--get", "LocalHostName"]).output().ok()?;
    let name = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !name.is_empty()).then(|| format!("{name}.local"))
}

/// The sync URL for what the operator typed: an address (`192.168.1.20`),
/// a name (`Sanctuary-Mac-mini.local`), either with a port, or a full
/// `ws://…` URL.
pub fn master_url(input: &str) -> CmdResult<String> {
    let t = input.trim();
    if t.is_empty() {
        return Err("type the sanctuary computer's address".into());
    }
    if t.starts_with("ws://") {
        return Ok(t.to_string());
    }
    let host = t.trim_start_matches("http://").trim_start_matches("https://").trim_end_matches('/');
    let host = host.split('/').next().unwrap_or(host);
    if host.is_empty() || host.contains(char::is_whitespace) {
        return Err(format!("`{t}` is not an address"));
    }
    let with_port = if host.rsplit_once(':').is_some_and(|(_, p)| p.parse::<u16>().is_ok()) {
        host.to_string()
    } else {
        format!("{host}:{}", episco_sync::DEFAULT_SYNC_PORT)
    };
    Ok(format!("ws://{with_port}/ws"))
}

/// A made-up access code for the tablet remote and the live-stream computer.
pub fn new_access_code() -> String {
    let mut random = [0u8; 6];
    // Fails only if the system has no source of randomness at all.
    getrandom::getrandom(&mut random).expect("no random numbers on this computer");
    episco_sync::config::access_code(random)
}

/// The node config as saved, else (no file, or one that can't be read) as
/// this run of the app started with.
fn saved_config(path: &std::path::Path, running: &NodeConfig) -> NodeConfig {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| running.clone())
}

fn write_config(path: &std::path::Path, config: &NodeConfig) -> CmdResult<()> {
    config.validate()?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    }
    let json = serde_json::to_string_pretty(config).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| format!("could not save {}: {e}", path.display()))
}

/// Turns the access code on (`code`, or a new one made up when there is
/// none) or off, then restarts the app so the change takes effect.
#[tauri::command]
pub fn access_code_save(app: AppHandle, running: State<'_, NodeConfig>, on: bool, code: Option<String>) -> CmdResult<()> {
    let path = crate::config_path(&app).ok_or("no settings folder")?;
    let mut config = saved_config(&path, &running);
    config.access_token = match code.filter(|c| !c.trim().is_empty()) {
        _ if !on => None,
        Some(c) => Some(episco_sync::config::check_access_code(&c)?),
        None => Some(new_access_code()),
    };
    write_config(&path, &config)?;
    tracing::info!("access code {}; restarting", if on { "set" } else { "turned off" });
    app.restart()
}

/// Saves this computer's part (`master`, `slave` or `standalone`), the
/// sanctuary computer's address and access code for a slave, and a name, then
/// restarts the app so the change takes effect.
#[tauri::command]
pub fn node_settings_save(
    app: AppHandle,
    running: State<'_, NodeConfig>,
    role: episco_sync::NodeRole,
    master: Option<String>,
    name: Option<String>,
    code: Option<String>,
) -> CmdResult<()> {
    let path = crate::config_path(&app).ok_or("no settings folder")?;
    let mut config = saved_config(&path, &running);
    config.role = role;
    if role == episco_sync::NodeRole::Slave {
        config.master_url = master_url(master.as_deref().unwrap_or(""))?;
        // The sanctuary computer's code, if it has one, whatever its length.
        config.access_token = code.map(|c| c.trim().to_string()).filter(|c| !c.is_empty());
    }
    if let Some(n) = name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()) {
        config.node_name = n;
    }
    write_config(&path, &config)?;
    tracing::info!("node settings saved ({:?}); restarting", role);
    app.restart()
}

#[tauri::command]
pub fn get_snapshot(engine: State<'_, Engine>) -> Snapshot {
    engine.snapshot()
}

#[tauri::command]
pub fn send_command(engine: State<'_, Engine>, command: Command) -> CmdResult<()> {
    engine.send(command)
}

// ---- vocabulary ----------------------------------------------------------

#[derive(Serialize)]
pub struct RoleInfo {
    role: Role,
    congregational: bool,
    style: RoleStyle,
}

#[derive(Serialize)]
pub struct CategoryInfo {
    key: &'static str,
    /// Built-in looks for this type, as the "Default" choice shows them.
    defaults: CueLooks,
}

#[derive(Serialize)]
pub struct ColorInfo {
    key: &'static str,
    swatch: &'static str,
    background: String,
}

#[derive(Serialize)]
pub struct SeasonInfo {
    /// Serialized value as used in documents (e.g. `HolyWeek`).
    key: Season,
    label: &'static str,
}

#[derive(Serialize)]
pub struct Vocabulary {
    roles: Vec<RoleInfo>,
    categories: Vec<CategoryInfo>,
    seasons: Vec<SeasonInfo>,
    colors: Vec<ColorInfo>,
    layouts: Vec<Layout>,
    builtin_backgrounds: Vec<&'static str>,
    default_key_color: &'static str,
    /// The Proper Prefaces, by name (Service settings).
    prefaces: Vec<String>,
}

/// Option lists for the editor's selectors, with their formatting.
#[tauri::command]
pub fn vocabulary() -> Vocabulary {
    Vocabulary {
        roles: Role::STANDARD
            .into_iter()
            .map(|role| RoleInfo { congregational: role.is_congregational(), style: role.style(), role })
            .collect(),
        categories: ElementCategory::ALL
            .into_iter()
            .map(|c| CategoryInfo {
                key: c.key(),
                defaults: CueLooks {
                    sanctuary: default_look(c, Output::Sanctuary),
                    stream: default_look(c, Output::Stream),
                },
            })
            .collect(),
        seasons: Season::ALL.into_iter().map(|s| SeasonInfo { key: s, label: s.label() }).collect(),
        colors: LiturgicalColor::ALL
            .into_iter()
            .map(|c| ColorInfo { key: c.label(), swatch: c.swatch(), background: c.default_background() })
            .collect(),
        layouts: Layout::ALL.to_vec(),
        builtin_backgrounds: BUILTIN_BACKGROUNDS.to_vec(),
        default_key_color: DEFAULT_KEY_COLOR,
        prefaces: episco_core::bcp::prefaces().iter().map(|p| p.name.clone()).collect(),
    }
}

// ---- .ewm text -----------------------------------------------------------

/// Parses `.ewm` source from the editor.
#[tauri::command]
pub fn parse_ewm(source: String) -> CmdResult<Parsed> {
    ewm::parse(&source).map_err(|e| e.to_string())
}

/// Serialises a document to `.ewm` source.
#[tauri::command]
pub fn format_ewm(document: LiturgyDocument) -> String {
    ewm::to_string(&document)
}

// ---- dialogs -------------------------------------------------------------

/// Asks a yes/no question with a native dialog. Returns `true` for the
/// confirming button.
#[tauri::command]
pub async fn confirm(app: AppHandle, title: String, message: String, ok_label: String) -> bool {
    app.dialog()
        .message(message)
        .title(title)
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(ok_label, "Cancel".into()))
        .blocking_show()
}

fn pick_paths(app: &AppHandle, name: &str, ext: &str, multiple: bool) -> CmdResult<Vec<PathBuf>> {
    let dialog = app.dialog().file().add_filter(name, &[ext]);
    let picked = if multiple {
        dialog.blocking_pick_files().unwrap_or_default()
    } else {
        dialog.blocking_pick_file().into_iter().collect()
    };
    picked.into_iter().map(|p| p.into_path().map_err(|e| e.to_string())).collect()
}

pub(crate) fn pick_save_path(
    app: &AppHandle,
    name: &str,
    ext: &str,
    suggested: &str,
    dir: Option<&Path>,
) -> Option<PathBuf> {
    let mut dialog = app.dialog().file().add_filter(name, &[ext]).set_file_name(suggested);
    if let Some(dir) = dir {
        dialog = dialog.set_directory(dir);
    }
    let path = dialog.blocking_save_file()?.into_path().ok()?;
    // Some platforms do not append the extension themselves.
    Some(if path.extension().is_none() { path.with_extension(ext) } else { path })
}

/// Picks an image for a sheet-music block. The path is made relative to the
/// item's `.ewm` file when the image lives beside or below it.
#[tauri::command]
pub async fn pick_image(app: AppHandle, relative_to: Option<PathBuf>) -> Option<String> {
    let mut dialog = app.dialog().file().add_filter("Image", &["png", "jpg", "jpeg", "gif", "svg", "webp"]);
    let base = relative_to.as_deref().and_then(Path::parent);
    if let Some(dir) = base {
        dialog = dialog.set_directory(dir);
    }
    let path = dialog.blocking_pick_file()?.into_path().ok()?;
    let shown = base.and_then(|b| path.strip_prefix(b).ok()).unwrap_or(&path);
    Some(shown.to_string_lossy().replace('\\', "/"))
}

// ---- service: load / new -------------------------------------------------

#[derive(Serialize)]
pub struct OpenResult {
    /// False if the user cancelled the file dialog.
    opened: bool,
    warnings: Vec<String>,
    /// Ids of cues added (for `add_items`).
    ids: Vec<String>,
}

impl OpenResult {
    fn cancelled() -> Self {
        OpenResult { opened: false, warnings: Vec::new(), ids: Vec::new() }
    }
}

/// Opens a service plan (`.toml`), from `path` or a file dialog, and makes it live.
#[tauri::command]
pub async fn open_service(app: AppHandle, engine: State<'_, Engine>, path: Option<PathBuf>) -> CmdResult<OpenResult> {
    let Some(path) = path.or_else(|| pick_paths(&app, "Service plan", "toml", false).ok()?.pop()) else {
        return Ok(OpenResult::cancelled());
    };
    let Loaded { service, warnings } = Service::load_plan(&path).map_err(|e| e.to_string())?;
    engine.load_service(Some(service))?;
    // Not yet checked: the prayer list's names as they are now.
    crate::prayer_list::follow_open(&app, &engine);
    Ok(OpenResult { opened: true, warnings, ids: Vec::new() })
}

/// Starts an empty service.
#[tauri::command]
pub fn new_service(engine: State<'_, Engine>) -> CmdResult<()> {
    engine.load_service(Some(Service { title: "New Service".into(), ..Default::default() }))
}

const EXAMPLE_PLAN: &str = include_str!("../../examples/service.toml");
const EXAMPLE_FILES: &[(&str, &str)] = &[
    ("liturgies/hymn-436.ewm", include_str!("../../examples/liturgies/hymn-436.ewm")),
    ("liturgies/opening-acclamation.ewm", include_str!("../../examples/liturgies/opening-acclamation.ewm")),
    ("liturgies/collect-for-purity.ewm", include_str!("../../examples/liturgies/collect-for-purity.ewm")),
    ("liturgies/first-reading.ewm", include_str!("../../examples/liturgies/first-reading.ewm")),
    ("liturgies/psalm-78.ewm", include_str!("../../examples/liturgies/psalm-78.ewm")),
    ("liturgies/gospel.ewm", include_str!("../../examples/liturgies/gospel.ewm")),
    ("liturgies/sermon.ewm", include_str!("../../examples/liturgies/sermon.ewm")),
    ("liturgies/sursum-corda.ewm", include_str!("../../examples/liturgies/sursum-corda.ewm")),
    ("liturgies/dismissal.ewm", include_str!("../../examples/liturgies/dismissal.ewm")),
];

/// Loads the example service compiled into the app (works on any machine).
#[tauri::command]
pub fn load_example_service(engine: State<'_, Engine>) -> CmdResult<Vec<String>> {
    let Loaded { service, warnings } = Service::from_plan_with(EXAMPLE_PLAN, |file| {
        let key = file.to_string_lossy().replace('\\', "/");
        EXAMPLE_FILES
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, src)| (src.to_string(), None))
            .ok_or_else(|| format!("example file {key} is not embedded"))
    })
    .map_err(|e| e.to_string())?;
    engine.load_service(Some(service))?;
    Ok(warnings)
}

// ---- service: cues -------------------------------------------------------

/// Adds `.ewm` files (from `paths`, or a multi-select dialog) after cue index `after`.
#[tauri::command]
pub async fn add_items(
    app: AppHandle,
    engine: State<'_, Engine>,
    after: Option<usize>,
    paths: Option<Vec<PathBuf>>,
) -> CmdResult<OpenResult> {
    let paths = match paths {
        Some(p) => p,
        None => pick_paths(&app, "Liturgy (.ewm)", ewm::EXTENSION, true)?,
    };
    if paths.is_empty() {
        return Ok(OpenResult::cancelled());
    }
    let mut parsed = Vec::with_capacity(paths.len());
    let mut warnings = Vec::new();
    for path in paths {
        let p = ewm::load_file(&path).map_err(|e| e.to_string())?;
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        warnings.extend(p.warnings.iter().map(|w| format!("{name}:{}: {}", w.line, w.message)));
        parsed.push((path, p.document));
    }
    let ids = engine.edit_service(|s| {
        let start = after.map(|a| a + 1).unwrap_or(s.cues.len());
        let mut ids = Vec::new();
        for (at, (path, doc)) in (start..).zip(parsed) {
            let stem = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let cue = Cue::liturgy(s.unique_id(&stem), doc, Some(path), CueOverrides::default());
            ids.push(s.insert_cue(at, cue));
        }
        Ok(ids)
    })?;
    Ok(OpenResult { opened: true, warnings, ids })
}

/// Starter text for a new item of each type.
fn template(category: ElementCategory) -> &'static str {
    match category {
        ElementCategory::Hymn => "---\ntitle: New Hymn\ntype: hymn\nhymn_number: \n---\n\n# Verse 1\nFirst line of the verse\n",
        ElementCategory::Reading | ElementCategory::Gospel => {
            "---\ntitle: New Reading\ntype: reading\ncitation: \n---\n\n[Reader] A Reading from …\n\n[Reader] The Word of the Lord.\n[People] **Thanks be to God.**\n"
        }
        ElementCategory::Psalm => {
            "---\ntitle: Psalm\ntype: psalm\ncitation: \n---\n\n[Reader] First half-verse; *\nsecond half-verse.\n[People] **First half-verse;** *\n**second half-verse.**\n"
        }
        ElementCategory::Collect => {
            "---\ntitle: The Collect of the Day\ntype: collect\n---\n\n[Celebrant] The Lord be with you.\n[People] **And also with you.**\n[Celebrant] Let us pray.\n\n[Celebrant] Almighty God, …\n[People] **Amen.**\n"
        }
        _ => "---\ntitle: New Item\n---\n\n[Celebrant] \n[People] ****\n",
    }
}

/// Inserts a new, unsaved item after cue index `after` and returns its id.
#[tauri::command]
pub fn new_item(engine: State<'_, Engine>, after: Option<usize>, category: ElementCategory) -> CmdResult<String> {
    engine.edit_service(|s| {
        let at = after.map(|a| a + 1).unwrap_or(s.cues.len());
        let cue = if category == ElementCategory::Announcements {
            Cue::announcements("announcements", AnnouncementMode::SinglePass, CueOverrides::default())
        } else {
            let mut doc: LiturgyDocument = template(category).parse().map_err(|e| format!("{e}"))?;
            doc.meta.category = Some(category);
            let mut cue = Cue::liturgy("", doc, None, CueOverrides::default());
            cue.modified = true;
            cue
        };
        Ok(s.insert_cue(at, cue))
    })
}

/// Replaces a cue's document (live: outputs update immediately).
#[tauri::command]
pub fn update_cue_document(engine: State<'_, Engine>, id: String, document: LiturgyDocument) -> CmdResult<()> {
    engine.edit_service(|s| s.set_document(&id, document).map_err(|e| e.to_string()))
}

#[tauri::command]
pub fn set_cue_overrides(engine: State<'_, Engine>, id: String, overrides: CueOverrides) -> CmdResult<()> {
    engine.edit_service(|s| s.set_overrides(&id, overrides).map_err(|e| e.to_string()))
}

#[tauri::command]
pub fn set_announcement_mode(engine: State<'_, Engine>, id: String, mode: AnnouncementMode) -> CmdResult<()> {
    engine.edit_service(|s| {
        let i = s.index_of(&id).ok_or("no such cue")?;
        match &mut s.cues[i].content {
            episco_core::CueContent::Announcements { mode: m, .. } => *m = mode,
            _ => return Err("not an announcements cue".to_string()),
        }
        s.modified = true;
        s.rebuild_all(); // a single pass steps through the deck's slides
        Ok(())
    })
}

/// Sets a cue's own look on one output (an empty look clears the override).
#[tauri::command]
pub fn set_cue_look(engine: State<'_, Engine>, id: String, output: Output, look: Look) -> CmdResult<()> {
    engine.edit_service(|s| {
        let mut overrides = s.cue(&id).ok_or("no such cue")?.overrides.clone();
        *overrides.looks.get_mut(output) = look;
        s.set_overrides(&id, overrides).map_err(|e| e.to_string())
    })
}

/// Sets the service's default look for every item of a type on one output.
#[tauri::command]
pub fn set_default_look(
    engine: State<'_, Engine>,
    category: ElementCategory,
    output: Output,
    look: Look,
) -> CmdResult<()> {
    engine.edit_service(|s| {
        s.set_default_look(category, output, look);
        Ok(())
    })
}

#[derive(Deserialize)]
pub struct ServiceDetails {
    title: String,
    date: Option<String>,
    season: Option<Season>,
    color: Option<LiturgicalColor>,
    announcements_deck: Option<String>,
    stream_key: Option<String>,
    #[serde(default)]
    deck_slides: Option<u32>,
    #[serde(default)]
    rite: Option<episco_core::bcp::Rite>,
    #[serde(default)]
    track: Option<u8>,
    #[serde(default)]
    bible: Option<episco_core::bible::BibleVersion>,
    /// The prelude (title and composer); none clears it.
    #[serde(default)]
    prelude: Option<episco_core::music::Music>,
    /// The postlude, likewise.
    #[serde(default)]
    postlude: Option<episco_core::music::Music>,
    /// The Proper Preface: a name, "none", or empty for the date's.
    #[serde(default)]
    preface: Option<String>,
}

/// The parish background set the service uses (Service settings); none
/// chooses by the colour and season.
#[tauri::command]
pub fn set_service_background_set(engine: State<'_, Engine>, id: Option<String>) -> CmdResult<()> {
    let id = id.map(|i| i.trim().to_string()).filter(|i| !i.is_empty());
    engine.edit_service(|s| {
        if s.background_set != id {
            s.background_set = id;
            s.modified = true;
        }
        Ok(())
    })
}

/// The announcements' Google Slides link alone (To do). A new link forgets
/// the old deck's slide count.
#[tauri::command]
pub fn set_announcements_deck(engine: State<'_, Engine>, url: Option<String>) -> CmdResult<()> {
    let url = url.map(|u| u.trim().to_string()).filter(|u| !u.is_empty());
    engine.edit_service(|s| {
        if s.announcements_deck != url {
            s.announcements_deck = url;
            s.deck_slides = None;
            s.modified = true;
            s.rebuild_all();
        }
        Ok(())
    })
}

/// Edits the service's own settings.
#[tauri::command]
pub fn set_service_details(engine: State<'_, Engine>, details: ServiceDetails) -> CmdResult<()> {
    let clean = |v: Option<String>| v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    engine.edit_service(|s| {
        s.title = details.title.trim().to_string();
        let date = clean(details.date);
        // Lines typed into the bulletin's header name the old day.
        if s.date != date {
            s.cover_day = None;
            s.cover_when = None;
        }
        s.date = date;
        s.season = details.season;
        s.color = details.color.or_else(|| details.season.map(Season::default_color));
        s.announcements_deck = clean(details.announcements_deck);
        s.stream_key = clean(details.stream_key).filter(|k| !k.eq_ignore_ascii_case(DEFAULT_KEY_COLOR));
        s.deck_slides = details.deck_slides.filter(|n| *n > 0);
        s.rite = details.rite;
        s.track = details.track.filter(|t| matches!(t, 1 | 2));
        s.bible = details.bible;
        let named = |m: Option<Music>| m.unwrap_or_default();
        let prelude = named(details.prelude);
        let postlude = named(details.postlude);
        s.prelude = music(s.prelude.as_ref(), &prelude.title, &prelude.composer, prelude.bulletin);
        s.postlude = music(s.postlude.as_ref(), &postlude.title, &postlude.composer, postlude.bulletin);
        s.preface = details.preface.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
        s.modified = true;
        s.rebuild_all();
        Ok(())
    })
}

/// The prelude or postlude as it will be: the new title and composer, and
/// the bulletin's choice (`None` keeps the one it had). Nothing to keep is
/// none.
fn music(old: Option<&Music>, title: &str, composer: &str, bulletin: Option<BulletinStyle>) -> Option<Music> {
    let style = bulletin.or_else(|| old.map(Music::style)).unwrap_or(BulletinStyle::Reference);
    Some(Music::new(title, composer).with_bulletin(style)).filter(|m| !m.is_unset())
}

/// Sets the service's prelude (title and composer, and how the bulletin
/// shows it: `reference`, `title` or `hidden`; unset keeps it).
#[tauri::command]
pub fn set_prelude(
    engine: State<'_, Engine>,
    title: String,
    composer: String,
    bulletin: Option<BulletinStyle>,
) -> CmdResult<()> {
    engine.edit_service(|s| {
        s.prelude = music(s.prelude.as_ref(), &title, &composer, bulletin);
        s.modified = true;
        Ok(())
    })
}

/// Sets the service's postlude, as [`set_prelude`].
#[tauri::command]
pub fn set_postlude(
    engine: State<'_, Engine>,
    title: String,
    composer: String,
    bulletin: Option<BulletinStyle>,
) -> CmdResult<()> {
    engine.edit_service(|s| {
        s.postlude = music(s.postlude.as_ref(), &title, &composer, bulletin);
        s.modified = true;
        Ok(())
    })
}

// ---- background library --------------------------------------------------

const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "svg", "webp"];

#[derive(Serialize)]
pub struct BackgroundFile {
    /// What to store in a look: relative to the plan folder when inside it.
    value: String,
    name: String,
    /// Absolute path, for thumbnails.
    path: PathBuf,
}

/// Library folders: `backgrounds/` beside the service plan (if saved) and
/// the app's own `backgrounds/` folder (created on demand).
fn library_dirs(app: &AppHandle, engine: &Engine) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dir) = plan_dir(engine) {
        dirs.push(dir.join("backgrounds"));
    }
    if let Ok(d) = crate::storage::local_root(app) {
        dirs.push(d.join("backgrounds"));
        // Images in the media library can be backgrounds too.
        dirs.push(d.join("media"));
    }
    dirs
}

fn plan_dir(engine: &Engine) -> Option<PathBuf> {
    engine.service()?.plan_path.as_deref()?.parent().map(Path::to_path_buf)
}

/// How a picked file is referenced from the service.
fn background_value(engine: &Engine, path: &Path) -> String {
    let rel = plan_dir(engine).and_then(|d| path.strip_prefix(d).ok().map(Path::to_path_buf));
    rel.as_deref().unwrap_or(path).to_string_lossy().replace('\\', "/")
}

fn is_image(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| IMAGE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Images in the background library folders.
#[tauri::command]
pub fn list_backgrounds(app: AppHandle, engine: State<'_, Engine>) -> Vec<BackgroundFile> {
    let mut out = Vec::new();
    for dir in library_dirs(&app, &engine) {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        let mut files: Vec<PathBuf> =
            entries.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| is_image(p)).collect();
        files.sort();
        for path in files {
            let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            out.push(BackgroundFile { value: background_value(&engine, &path), name, path });
        }
    }
    out
}

/// Copies images chosen in a file dialog into the library (beside the plan
/// if it has been saved, else the app's folder). Returns the new entries.
#[tauri::command]
pub async fn import_backgrounds(app: AppHandle, engine: State<'_, Engine>) -> CmdResult<Vec<BackgroundFile>> {
    crate::sync::soon();
    let picked = app.dialog().file().add_filter("Image", &IMAGE_EXTENSIONS).blocking_pick_files().unwrap_or_default();
    let dir = library_dirs(&app, &engine).into_iter().next().ok_or("no library folder is available")?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let mut out = Vec::new();
    for file in picked {
        let src = file.into_path().map_err(|e| e.to_string())?;
        let name = src.file_name().ok_or("bad file name")?;
        let dest = dir.join(name);
        if src != dest {
            std::fs::copy(&src, &dest).map_err(|e| format!("could not copy {}: {e}", src.display()))?;
        }
        let stem = dest.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        out.push(BackgroundFile { value: background_value(&engine, &dest), name: stem, path: dest });
    }
    Ok(out)
}

/// Picks any image file as a background without copying it.
#[tauri::command]
pub async fn pick_background(app: AppHandle, engine: State<'_, Engine>) -> CmdResult<Option<String>> {
    let mut dialog = app.dialog().file().add_filter("Image", &IMAGE_EXTENSIONS);
    if let Some(dir) = plan_dir(&engine) {
        dialog = dialog.set_directory(dir);
    }
    let Some(file) = dialog.blocking_pick_file() else { return Ok(None) };
    let path = file.into_path().map_err(|e| e.to_string())?;
    Ok(Some(background_value(&engine, &path)))
}

#[tauri::command]
pub fn move_cue(engine: State<'_, Engine>, id: String, to: usize) -> CmdResult<()> {
    engine.edit_service(|s| s.move_cue(&id, to).map_err(|e| e.to_string()))
}

#[tauri::command]
pub fn remove_cue(engine: State<'_, Engine>, id: String) -> CmdResult<()> {
    engine.edit_service(|s| s.remove_cue(&id).map(drop).map_err(|e| e.to_string()))
}

// ---- saving --------------------------------------------------------------

pub(crate) fn slug_file_name(title: &str, ext: &str) -> String {
    let stem: String = title
        .chars()
        .map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    format!("{}.{ext}", if stem.is_empty() { "untitled" } else { &stem })
}

fn write_cue(path: &Path, document: &LiturgyDocument) -> CmdResult<()> {
    std::fs::write(path, ewm::to_string(document)).map_err(|e| format!("could not save {}: {e}", path.display()))
}

/// Saves a cue's document to its `.ewm` file (asking for a path if it has
/// none, or if `save_as`). Returns the path, or `None` if cancelled.
#[tauri::command]
pub async fn save_cue(
    app: AppHandle,
    engine: State<'_, Engine>,
    id: String,
    save_as: bool,
) -> CmdResult<Option<PathBuf>> {
    let service = engine.service().ok_or("no service is loaded")?;
    let cue = service.cue(&id).ok_or("no such cue")?;
    let document = cue.document().ok_or("announcements cues have no file")?;
    let plan_dir = service.plan_path.as_deref().and_then(Path::parent);
    let path = match cue.source() {
        Some(p) if !save_as => p.to_path_buf(),
        existing => {
            let dir = existing.and_then(Path::parent).or(plan_dir);
            match pick_save_path(
                &app,
                "Liturgy (.ewm)",
                ewm::EXTENSION,
                &slug_file_name(&document.meta.title, "ewm"),
                dir,
            ) {
                Some(p) => p,
                None => return Ok(None),
            }
        }
    };
    write_cue(&path, document)?;
    let saved = path.clone();
    engine.edit_service(|s| s.mark_cue_saved(&id, saved).map_err(|e| e.to_string()))?;
    Ok(Some(path))
}

/// Saves the service now: to its plan file, or (with `save_as`, or if it has
/// none) to a path chosen in a dialog. Items that have never been saved are
/// written to `liturgies/` beside the plan. (Services in the app's own
/// folder are also saved automatically; see autosave.rs.)
/// Returns the plan path, or `None` if cancelled.
#[tauri::command]
pub async fn save_service(app: AppHandle, engine: State<'_, Engine>, save_as: bool) -> CmdResult<Option<PathBuf>> {
    let service = engine.service().ok_or("no service is loaded")?;
    let path = match &service.plan_path {
        Some(p) if !save_as => p.clone(),
        existing => {
            let dir = existing.as_deref().and_then(Path::parent);
            match pick_save_path(&app, "Service plan", "toml", &slug_file_name(&service.title, "toml"), dir) {
                Some(p) => p,
                None => return Ok(None),
            }
        }
    };
    let saved = path.clone();
    engine.edit_service(|s| s.save_to(&saved).map_err(|e| e.to_string()))?;
    crate::drive::changed(&app);
    Ok(Some(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sanctuary_computers_address() {
        assert_eq!(master_url("192.168.1.20").unwrap(), "ws://192.168.1.20:7878/ws");
        assert_eq!(master_url(" Sanctuary-Mac-mini.local ").unwrap(), "ws://Sanctuary-Mac-mini.local:7878/ws");
        assert_eq!(master_url("10.0.0.5:9000").unwrap(), "ws://10.0.0.5:9000/ws");
        assert_eq!(master_url("http://10.0.0.5/").unwrap(), "ws://10.0.0.5:7878/ws");
        assert_eq!(master_url("ws://10.0.0.5:7878/ws").unwrap(), "ws://10.0.0.5:7878/ws");
        assert!(master_url("").is_err() && master_url("two words").is_err());
        assert!(!local_addresses().iter().any(|a| a == "127.0.0.1"));
    }

    #[test]
    fn the_remote_address_as_a_qr_code() {
        let svg = qr_svg("http://192.168.1.20:7878/").unwrap();
        assert!(svg.starts_with("<?xml") || svg.starts_with("<svg"), "{}", &svg[..40]);
        assert!(svg.contains("<path") || svg.contains("<rect"));
    }
}
