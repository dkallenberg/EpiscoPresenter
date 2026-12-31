//! The item library: reusable prayers, collects, hymns and readings that can
//! be browsed by type and added to any service.
//!
//! * **Built-in** items (Rite II texts from the 1979 BCP) are compiled into
//!   the app from `library/`.
//! * **My library** items are `.ewm` files in the app's data folder
//!   (`<app data>/library/`), written by "Save to Library" or by dropping files
//!   there. A saved item with the same title as a built-in one is listed
//!   alongside it, not instead of it.
//!
//! Adding an item to a service copies its document into a new cue; the cue
//! is saved beside the service plan on the next Save Service, so editing it
//! for one Sunday never changes the library.
//!
//! **Versions.** A built-in item is the Prayer Book's text ("BCP"). The
//! parish can make copies of it (each labelled with the day it was made),
//! edit them, and set one as the **default**: new services, and adding the
//! item from the Library, then use the parish's text. A copy is a My Library
//! file whose front matter says what it is a copy of (`based_on`) and when it
//! was made (`created`); the defaults are in `defaults.json` in the library
//! folder.
//!
//! The parish's **own items** can have versions too: copies of one of them
//! name its file in `version_of` (so does the original, once it has a
//! copy), and its default is kept in `defaults.json` under `user:<file>`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use episco_core::ewm;
use episco_core::propers::{self, ProperItem, Propers};
use episco_core::{Cue, CueOverrides, LiturgyDocument};
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::commands::slug_file_name;
use crate::engine::Engine;

type CmdResult<T> = Result<T, String>;

macro_rules! builtin {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../../library/", $name, ".ewm")))),*]
    };
}

/// Built-in items, in the order of the service: Rite II, then Rite I.
const BUILTIN: &[(&str, &str)] = builtin![
    "acclamation-ordinary",
    "acclamation-easter",
    "acclamation-lent",
    "collect-for-purity",
    "gloria-in-excelsis",
    "kyrie",
    "salutation",
    "nicene-creed",
    "confession",
    "absolution",
    "the-peace",
    "sursum-corda",
    "sanctus",
    "eucharistic-prayer-a",
    "eucharistic-prayer-b",
    "eucharistic-prayer-c",
    "eucharistic-prayer-d",
    "lords-prayer",
    "lords-prayer-traditional",
    "fraction-anthem",
    "invitation",
    "postcommunion-eternal-god",
    "postcommunion-almighty",
    "dismissal-go-forth",
    "dismissal-go-in-peace",
    "dismissal-rejoicing",
    "dismissal-bless-the-lord",
    "prayers-of-the-people-1",
    "prayers-of-the-people-2",
    "prayers-of-the-people-3",
    "prayers-of-the-people-4",
    "prayers-of-the-people-5",
    "prayers-of-the-people-6",
    "prayers-of-the-people-collects",
    "rite1/acclamation-ordinary",
    "rite1/acclamation-easter",
    "rite1/acclamation-lent",
    "rite1/collect-for-purity",
    "rite1/summary-of-the-law",
    "rite1/kyrie",
    "rite1/gloria-in-excelsis",
    "rite1/salutation",
    "rite1/nicene-creed",
    "rite1/confession",
    "rite1/confession-short",
    "rite1/absolution",
    "rite1/the-peace",
    "rite1/sursum-corda",
    "rite1/sanctus",
    "rite1/eucharistic-prayer-1",
    "rite1/eucharistic-prayer-2",
    "rite1/lords-prayer",
    "rite1/fraction-anthem",
    "rite1/agnus-dei",
    "rite1/humble-access",
    "rite1/invitation",
    "rite1/postcommunion",
    "rite1/blessing",
    "rite1/prayers-of-the-people",
    // Holy Baptism, Confirmation, the bishop's parts, Holy Week and
    // ordinations (BCP 264-311, 413-419, 512-551).
    "occasions/ash-wednesday-ashes",
    "occasions/ash-wednesday-invitation",
    "occasions/baptism-acclamation",
    "occasions/baptism-chrism",
    "occasions/baptism-confirmation",
    "occasions/baptism-prayers",
    "occasions/baptism-presentation",
    "occasions/baptism-the-baptism",
    "occasions/baptism-water",
    "occasions/baptismal-covenant",
    "occasions/confirmation",
    "occasions/confirmation-prayers",
    "occasions/confirmation-presentation",
    "occasions/episcopal-blessing",
    "occasions/exsultet",
    "occasions/foot-washing",
    "occasions/good-friday-anthems",
    "occasions/good-friday-final-prayer",
    "occasions/good-friday-opening",
    "occasions/good-friday-passion",
    "occasions/in-the-midst-of-life",
    "occasions/litany-for-ordinations",
    "occasions/litany-of-penitence",
    "occasions/liturgy-of-the-palms",
    "occasions/ordination-bishop-after-communion",
    "occasions/ordination-bishop-consecration",
    "occasions/ordination-bishop-examination",
    "occasions/ordination-bishop-opening",
    "occasions/ordination-bishop-presentation",
    "occasions/ordination-collect",
    "occasions/ordination-deacon-after-communion",
    "occasions/ordination-deacon-consecration",
    "occasions/ordination-deacon-examination",
    "occasions/ordination-deacon-opening",
    "occasions/ordination-deacon-presentation",
    "occasions/ordination-priest-after-communion",
    "occasions/ordination-priest-consecration",
    "occasions/ordination-priest-examination",
    "occasions/ordination-priest-opening",
    "occasions/ordination-priest-presentation",
    "occasions/passion-announcement",
    "occasions/renewal-of-vows",
    "occasions/solemn-collects",
    "occasions/vigil-first-eucharist",
    "occasions/vigil-liturgy-of-the-word",
    "occasions/vigil-service-of-light",
    // Marriage (BCP 423-432) and the Burial of the Dead, Rite One and
    // Rite Two (BCP 469-505).
    "occasions/burial-1-additional-prayers",
    "occasions/burial-1-anthems",
    "occasions/burial-1-collects",
    "occasions/burial-1-commendation",
    "occasions/burial-1-committal",
    "occasions/burial-1-creed",
    "occasions/burial-1-grave",
    "occasions/burial-1-postcommunion",
    "occasions/burial-1-prayers",
    "occasions/burial-1-procession",
    "occasions/burial-2-additional-prayers",
    "occasions/burial-2-anthems",
    "occasions/burial-2-collects",
    "occasions/burial-2-commendation",
    "occasions/burial-2-committal",
    "occasions/burial-2-creed",
    "occasions/burial-2-grave",
    "occasions/burial-2-postcommunion",
    "occasions/burial-2-prayers",
    "occasions/burial-2-procession",
    "occasions/marriage-blessing",
    "occasions/marriage-collect",
    "occasions/marriage-consent",
    "occasions/marriage-opening",
    "occasions/marriage-postcommunion",
    "occasions/marriage-prayers",
    "occasions/marriage-vows",
    // Lessons and Carols: the Bidding Prayer and the Nine Lessons.
    "occasions/lessons-and-carols-bidding",
    "occasions/lessons-and-carols-1",
    "occasions/lessons-and-carols-2",
    "occasions/lessons-and-carols-3",
    "occasions/lessons-and-carols-4",
    "occasions/lessons-and-carols-5",
    "occasions/lessons-and-carols-6",
    "occasions/lessons-and-carols-7",
    "occasions/lessons-and-carols-8",
    "occasions/lessons-and-carols-9",
    // Morning and Evening Prayer (tools/bcp/office.py)
    "office/mp-sentences-advent",
    "office/mp-sentences-christmas",
    "office/mp-sentences-epiphany",
    "office/mp-sentences-lent",
    "office/mp-sentences-holy-week",
    "office/mp-sentences-easter",
    "office/mp-sentences-trinity",
    "office/mp-sentences-saints",
    "office/mp-sentences-thanksgiving",
    "office/mp-sentences-any-time",
    "office/ep-sentences",
    "office/confession",
    "office/mp-invitatory",
    "office/mp-invitatory-lent",
    "office/ep-invitatory",
    "office/ep-invitatory-lent",
    "office/venite",
    "office/jubilate",
    "office/pascha-nostrum",
    "office/phos-hilaron",
    "office/apostles-creed",
    "office/mp-prayers",
    "office/ep-prayers",
    "office/mp-collect-sundays",
    "office/mp-collect-fridays",
    "office/mp-collect-saturdays",
    "office/mp-collect-renewal",
    "office/mp-collect-peace",
    "office/mp-collect-grace",
    "office/mp-collect-guidance",
    "office/mp-mission",
    "office/ep-collect-sundays",
    "office/ep-collect-fridays",
    "office/ep-collect-saturdays",
    "office/ep-collect-peace",
    "office/ep-collect-perils",
    "office/ep-collect-protection",
    "office/ep-collect-presence",
    "office/ep-mission",
    "office/general-thanksgiving",
    "office/chrysostom",
    "office/dismissal",
    "office/dismissal-easter",
    "office/rite1/mp-sentences-advent",
    "office/rite1/mp-sentences-christmas",
    "office/rite1/mp-sentences-epiphany",
    "office/rite1/mp-sentences-lent",
    "office/rite1/mp-sentences-holy-week",
    "office/rite1/mp-sentences-easter",
    "office/rite1/mp-sentences-trinity",
    "office/rite1/mp-sentences-saints",
    "office/rite1/mp-sentences-thanksgiving",
    "office/rite1/mp-sentences-any-time",
    "office/rite1/ep-sentences",
    "office/rite1/confession",
    "office/rite1/mp-invitatory",
    "office/rite1/mp-invitatory-lent",
    "office/rite1/ep-invitatory",
    "office/rite1/ep-invitatory-lent",
    "office/rite1/venite",
    "office/rite1/jubilate",
    "office/rite1/pascha-nostrum",
    "office/rite1/phos-hilaron",
    "office/rite1/apostles-creed",
    "office/rite1/mp-prayers",
    "office/rite1/ep-prayers",
    "office/rite1/mp-collect-sundays",
    "office/rite1/mp-collect-fridays",
    "office/rite1/mp-collect-saturdays",
    "office/rite1/mp-collect-renewal",
    "office/rite1/mp-collect-peace",
    "office/rite1/mp-collect-grace",
    "office/rite1/mp-collect-guidance",
    "office/rite1/mp-mission",
    "office/rite1/ep-collect-sundays",
    "office/rite1/ep-collect-fridays",
    "office/rite1/ep-collect-saturdays",
    "office/rite1/ep-collect-peace",
    "office/rite1/ep-collect-perils",
    "office/rite1/ep-collect-protection",
    "office/rite1/ep-collect-presence",
    "office/rite1/ep-mission",
    "office/rite1/general-thanksgiving",
    "office/rite1/chrysostom",
    "office/rite1/dismissal",
    "office/rite1/dismissal-easter",
];

#[derive(Clone, Serialize, serde::Deserialize)]
pub struct LibraryEntry {
    /// `builtin:<name>` or `user:<file name>`.
    id: String,
    title: String,
    category: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    citation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    season: Option<String>,
    /// "I" or "II" for texts that differ between the rites.
    #[serde(skip_serializing_if = "Option::is_none")]
    rite: Option<String>,
    builtin: bool,
    /// For a parish copy: the built-in item it is a version of.
    #[serde(skip_serializing_if = "Option::is_none")]
    base: Option<String>,
    /// For a parish copy: the day it was made (YYYY-MM-DD).
    #[serde(skip_serializing_if = "Option::is_none")]
    created: Option<String>,
    /// What tells this version from the others: a parish copy's own
    /// (`version` in its front matter, e.g. "St. James"), or the Prayer
    /// Book's, from the end of its title ("traditional").
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    /// For one of the parish's own items that has versions: the original's
    /// id (`user:<file>`), the same for the original and its copies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    version_of: Option<String>,
    /// The versions this one is listed with: the built-in item that leads
    /// them (`lords-prayer` for both Lord's Prayers and their copies).
    #[serde(skip_serializing_if = "Option::is_none")]
    group: Option<String>,
    /// This version is what services use (for a built-in item: no parish
    /// copy is the default).
    default: bool,
    /// First words of the text, for the list.
    summary: String,
    slides: usize,
    /// What the parish uses the item for in a service (`prayers_of_the_people`):
    /// it is then offered with the Prayer Book's forms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    uses: Option<String>,
    /// The parish's other items that are the same hymn (same number) or
    /// the same item (same kind and title): copies to merge.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    dupes: Vec<String>,
}

pub(crate) fn user_dir(app: &AppHandle) -> CmdResult<PathBuf> {
    let dir = crate::storage::data_dir(app, "library")?;
    Ok(dir)
}

fn entry(id: String, doc: &LiturgyDocument, builtin: bool) -> LibraryEntry {
    let base = if builtin { None } else { doc.meta.extra(BASED_ON).map(String::from) };
    let version_of =
        if builtin || base.is_some() { None } else { doc.meta.extra(VERSION_OF).map(|f| format!("user:{f}")) };
    let versioned = base.is_some() || version_of.is_some();
    let created = versioned.then(|| doc.meta.extra(CREATED)).flatten().map(String::from);
    let name = if builtin { Some(id.trim_start_matches("builtin:").to_string()) } else { base.clone() };
    let group = name.as_deref().map(|n| group_of(n).to_string());
    let version = if builtin {
        doc.meta.description().map(String::from)
    } else {
        versioned.then(|| doc.meta.extra(VERSION)).flatten().map(String::from)
    };
    let mut summary: String = doc
        .blocks
        .iter()
        .filter(|b| b.role().is_none_or(|r| !r.is_rubric()))
        .map(|b| episco_core::bible::without_verse_numbers(&b.plain_text()).replace('\n', " "))
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    if summary.chars().count() > 140 {
        summary = summary.chars().take(140).collect::<String>() + "…";
    }
    LibraryEntry {
        id,
        title: doc.meta.title.clone(),
        category: doc.meta.effective_category().key().to_string(),
        citation: doc.meta.citation.clone().or_else(|| episco_core::hymn::number_label(&doc.meta)),
        season: doc.meta.season.map(|s| s.label().to_string()),
        rite: doc.meta.extra("rite").map(String::from),
        builtin,
        base,
        created,
        version,
        version_of,
        group,
        default: false,
        summary,
        slides: doc.slides().len(),
        uses: doc.meta.extra(USES).map(String::from),
        dupes: Vec::new(),
    }
}

/// What makes two of the parish's items the same: a hymn's number, else
/// the kind and title (ignoring case, punctuation and "The"). Versions of a
/// Prayer Book item are meant to be several, so they have none.
fn same_key(e: &LibraryEntry) -> Option<String> {
    if e.builtin || e.base.is_some() || e.version_of.is_some() {
        return None;
    }
    let norm = |t: &str| {
        let t = t.trim().to_lowercase();
        let t = t.strip_prefix("the ").unwrap_or(&t).to_string();
        t.chars().filter(|c| c.is_alphanumeric()).collect::<String>()
    };
    // A hymn by its book and number: "Hymn 436" and "WLP 436" differ.
    let number = (e.category == "hymn").then(|| e.citation.as_deref().map(norm)).flatten().filter(|n| !n.is_empty());
    Some(match number {
        Some(n) => format!("hymn#{n}"),
        None => format!("{}:{}", e.category, norm(&e.title)),
    })
}

/// Marks the parish's items that are in the library more than once.
fn mark_dupes(entries: &mut [LibraryEntry]) {
    let keys: Vec<Option<String>> = entries.iter().map(same_key).collect();
    let ids: Vec<String> = entries.iter().map(|e| e.id.clone()).collect();
    for (i, e) in entries.iter_mut().enumerate() {
        let Some(k) = &keys[i] else { continue };
        e.dupes = keys
            .iter()
            .enumerate()
            .filter(|(j, o)| *j != i && o.as_ref() == Some(k))
            .map(|(j, _)| ids[j].clone())
            .collect();
    }
}

// ---- versions -----------------------------------------------------------

/// Front matter: the built-in item a parish copy is a version of.
pub const BASED_ON: &str = "based_on";
/// Front matter: the day a parish copy was made.
pub const CREATED: &str = "created";
/// Front matter: what tells a parish copy from the other versions
/// ("St. James", "Sung").
pub const VERSION: &str = "version";
/// Front matter: the file of the parish's own item that this one is a
/// version of (the original names itself).
pub const VERSION_OF: &str = "version_of";
const DEFAULTS: &str = "defaults.json";

/// Prayer Book texts listed as versions of one another: the first leads
/// them in the Library, and with `true` they share one default (new
/// services use the parish's choice of Lord's Prayer). The Opening
/// Acclamations keep a default each, as each is for its own season.
const VERSION_GROUPS: &[(&[&str], bool)] = &[
    (&["lords-prayer", "lords-prayer-traditional"], true),
    (&["acclamation-ordinary", "acclamation-easter", "acclamation-lent"], false),
];

/// The built-in item that leads `name`'s versions (itself, unless grouped).
pub(crate) fn group_of(name: &str) -> &str {
    VERSION_GROUPS.iter().find(|(g, _)| g.contains(&name)).map_or(name, |(g, _)| g[0])
}

/// Where the default version of `name` is kept: the group's lead when the
/// group shares one, else `name` itself.
fn default_key(name: &str) -> &str {
    match VERSION_GROUPS.iter().find(|(g, _)| g.contains(&name)) {
        Some((g, true)) => g[0],
        _ => name,
    }
}

/// A version's descriptor as typed: trimmed, on one line; none if empty.
fn clean_version(v: Option<String>) -> Option<String> {
    v.map(|v| v.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|v| !v.is_empty())
}

/// Built-in name → the My Library file that is its default version.
fn read_defaults(dir: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(dir.join(DEFAULTS)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write_defaults(dir: &Path, map: &BTreeMap<String, String>) -> CmdResult<()> {
    let path = dir.join(DEFAULTS);
    let json = serde_json::to_string_pretty(map).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| format!("could not save {}: {e}", path.display()))
}

/// The Prayer Book's text of a built-in item, marked with what it is.
pub(crate) fn bcp_doc(name: &str) -> Option<LiturgyDocument> {
    let (_, src) = BUILTIN.iter().find(|(n, _)| *n == name)?;
    let mut doc = ewm::parse(src).ok()?.document;
    doc.meta.extra.push((BASED_ON.into(), name.into()));
    Some(doc)
}

/// The parish's default version of a built-in item, if it set one: one of
/// its copies, or (in a group sharing a default) another Prayer Book text.
fn default_doc(dir: &Path, name: &str) -> Option<LiturgyDocument> {
    let file = read_defaults(dir).remove(default_key(name))?;
    if let Some(other) = file.strip_prefix("builtin:") {
        return bcp_doc(other);
    }
    match ewm::load_file(dir.join(&file)) {
        Ok(p) => Some(p.document),
        Err(e) => {
            tracing::warn!("default version of {name} ({file}) could not be read: {e}");
            None
        }
    }
}

pub(crate) fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    episco_core::calendar::Date::from_days((secs / 86_400) as i64).to_string()
}

/// A file name for a new copy of `name` made on `date`.
fn version_file(dir: &Path, name: &str, date: &str) -> String {
    let stem = format!("{}--{date}", name.replace('/', "_"));
    (1..)
        .map(|n| if n == 1 { format!("{stem}.{}", ewm::EXTENSION) } else { format!("{stem}-{n}.{}", ewm::EXTENSION) })
        .find(|f| !dir.join(f).exists())
        .expect("unbounded")
}

/// Saves `doc` as a new parish copy of built-in item `name`, described as
/// `version` (none: it is known by the day it was made).
fn save_version(dir: &Path, name: &str, mut doc: LiturgyDocument, version: Option<String>) -> CmdResult<String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let date = today();
    doc.meta.extra.retain(|(k, _)| k != BASED_ON && k != CREATED && k != VERSION);
    doc.meta.extra.push((BASED_ON.into(), name.into()));
    doc.meta.extra.push((CREATED.into(), date.clone()));
    if let Some(v) = clean_version(version) {
        doc.meta.extra.push((VERSION.into(), v));
    }
    let file = version_file(dir, name, &date);
    let path = dir.join(&file);
    std::fs::write(&path, ewm::to_string(&doc)).map_err(|e| format!("could not save {}: {e}", path.display()))?;
    Ok(format!("user:{file}"))
}

fn write_doc(path: &Path, doc: &LiturgyDocument) -> CmdResult<()> {
    std::fs::write(path, ewm::to_string(doc)).map_err(|e| format!("could not save {}: {e}", path.display()))
}

/// The original of one of the parish's own items (`file`, with `doc` its
/// text): the file its `version_of` names, if that is still there, else
/// itself.
fn own_lead(dir: &Path, file: &str, doc: &LiturgyDocument) -> String {
    doc.meta
        .extra(VERSION_OF)
        .filter(|f| user_file(&format!("user:{f}")).is_ok() && dir.join(f).is_file())
        .unwrap_or(file)
        .to_string()
}

/// Saves `doc` as a new version of the parish's own item `lead` (a file
/// in `dir`), described as `version`. The original is marked as having
/// versions, if it was not yet.
fn save_own_version(dir: &Path, lead: &str, mut doc: LiturgyDocument, version: Option<String>) -> CmdResult<String> {
    let lead_path = dir.join(lead);
    let mut original = ewm::load_file(&lead_path).map_err(|e| e.to_string())?.document;
    if original.meta.extra(VERSION_OF) != Some(lead) {
        original.meta.extra.retain(|(k, _)| k != VERSION_OF);
        original.meta.extra.push((VERSION_OF.into(), lead.into()));
        write_doc(&lead_path, &original)?;
    }
    let date = today();
    doc.meta.extra.retain(|(k, _)| k != VERSION_OF && k != CREATED && k != VERSION);
    doc.meta.extra.push((VERSION_OF.into(), lead.into()));
    doc.meta.extra.push((CREATED.into(), date.clone()));
    if let Some(v) = clean_version(version) {
        doc.meta.extra.push((VERSION.into(), v));
    }
    let stem = lead.strip_suffix(&format!(".{}", ewm::EXTENSION)).unwrap_or(lead);
    let file = version_file(dir, stem, &date);
    write_doc(&dir.join(&file), &doc)?;
    Ok(format!("user:{file}"))
}

/// The parish's own items that are versions of `lead` (the original
/// first, then the copies by the day they were made): (file, document).
fn own_versions(dir: &Path, lead: &str) -> Vec<(String, LiturgyDocument)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<(String, LiturgyDocument)> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some(ewm::EXTENSION))
        .filter_map(|p| {
            let file = p.file_name()?.to_str()?.to_string();
            let doc = ewm::load_file(&p).ok()?.document;
            (doc.meta.extra(VERSION_OF) == Some(lead) || file == lead).then_some((file, doc))
        })
        .collect();
    out.sort_by(|(fa, a), (fb, b)| {
        (fa != lead)
            .cmp(&(fb != lead))
            .then(a.meta.extra(CREATED).cmp(&b.meta.extra(CREATED)))
            // "…--2026-12-13.ewm" before "…--2026-12-13-2.ewm".
            .then(fa.len().cmp(&fb.len()))
            .then(fa.cmp(fb))
    });
    out
}

/// Which of `lead`'s versions a service's copy of one came from: the one
/// made the same day (the original: none) with the same title.
fn find_own_version(dir: &Path, lead: &str, doc: &LiturgyDocument) -> Option<String> {
    own_versions(dir, lead).into_iter().find_map(|(file, d)| {
        (d.meta.extra(CREATED) == doc.meta.extra(CREATED) && d.meta.title == doc.meta.title).then_some(file)
    })
}

/// The original of the parish's own item `doc` came from, if it has
/// versions and the original is still in `dir`.
fn own_family(dir: &Path, doc: &LiturgyDocument) -> Option<String> {
    if doc.meta.extra(BASED_ON).is_some() {
        return None;
    }
    doc.meta
        .extra(VERSION_OF)
        .filter(|f| user_file(&format!("user:{f}")).is_ok() && dir.join(f).is_file())
        .map(String::from)
}

/// The original as a version: its description, else "Original".
fn own_label(file: &str, lead: &str, doc: &LiturgyDocument) -> String {
    match doc.meta.extra(VERSION) {
        Some(v) => v.to_string(),
        None if file == lead => "Original".into(),
        None => copy_label(doc),
    }
}

/// After the original of the parish's own item is deleted: the oldest of
/// its copies becomes the original, and the default follows.
fn promote_own_versions(dir: &Path, gone: &str) -> CmdResult<()> {
    let rest: Vec<(String, LiturgyDocument)> = own_versions(dir, gone).into_iter().filter(|(f, _)| f != gone).collect();
    let Some((lead, _)) = rest.first().cloned() else { return Ok(()) };
    for (file, mut doc) in rest {
        doc.meta.extra.retain(|(k, _)| k != VERSION_OF);
        doc.meta.extra.push((VERSION_OF.into(), lead.clone()));
        write_doc(&dir.join(&file), &doc)?;
    }
    let mut map = read_defaults(dir);
    if let Some(default) = map.remove(&format!("user:{gone}")) {
        if default != lead {
            map.insert(format!("user:{lead}"), default);
        }
        write_defaults(dir, &map)?;
    }
    Ok(())
}

pub(crate) fn user_file(id: &str) -> CmdResult<&str> {
    let file = id.strip_prefix("user:").ok_or("bad library id")?;
    if file.contains(['/', '\\']) || file.starts_with('.') {
        return Err("bad library id".into());
    }
    Ok(file)
}

/// Makes a copy of a built-in item (or of one of its copies), or of one of
/// the parish's own items (or of one of its versions), for the parish to
/// edit, described as `version` ("St. James"). Returns the copy's id.
#[tauri::command]
pub fn library_copy(app: AppHandle, id: String, version: Option<String>) -> CmdResult<String> {
    crate::sync::soon();
    let doc = load(&app, &id)?;
    let Some(name) = doc.meta.extra(BASED_ON).map(String::from) else {
        let dir = user_dir(&app)?;
        let file = user_file(&id)?;
        return save_own_version(&dir, &own_lead(&dir, file, &doc), doc, version);
    };
    // Places for names as markers ([, especially {Sick}]), which the
    // Editor shows and keeps as text.
    let doc = episco_core::names::places_to_markers(&doc);
    save_version(&user_dir(&app)?, &name, doc, version)
}

/// Describes a parish copy ("St. James", "Sung"), or one of the versions of
/// the parish's own item; empty: it is known by the day it was made again
/// (the original: as the original).
#[tauri::command]
pub fn library_set_version(app: AppHandle, id: String, version: Option<String>) -> CmdResult<()> {
    crate::sync::soon();
    let path = user_dir(&app)?.join(user_file(&id)?);
    let mut doc = ewm::load_file(&path).map_err(|e| e.to_string())?.document;
    if doc.meta.extra(BASED_ON).is_none() && doc.meta.extra(VERSION_OF).is_none() {
        return Err("only an item with versions has a description".into());
    }
    doc.meta.extra.retain(|(k, _)| k != VERSION);
    if let Some(v) = clean_version(version) {
        doc.meta.extra.push((VERSION.into(), v));
    }
    write_doc(&path, &doc)
}

/// One of the versions an item in a service can use (the Editor's
/// Version list).
#[derive(Debug, Serialize)]
pub struct CueVersion {
    /// The library id: `builtin:<name>` or `user:<file>`.
    pub id: String,
    /// "Traditional (BCP)", "St. James", "Copy of 13 Nov 2026".
    pub label: String,
    /// The one the item uses now.
    pub current: bool,
}

/// "13 Nov 2026" from YYYY-MM-DD.
fn day_label(iso: &str) -> String {
    let mut parts = iso.split('-').map(|p| p.parse::<usize>().unwrap_or(0));
    let (y, m, d) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    match MONTHS.get(m.wrapping_sub(1)) {
        Some(month) if y > 0 => format!("{d} {month} {y}"),
        _ => iso.to_string(),
    }
}

fn capitalised(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// The Prayer Book's text of `name` as a version: "Traditional (BCP)", or
/// "BCP" for one without a description.
fn bcp_label(name: &str) -> String {
    match bcp_doc(name).as_ref().and_then(|d| d.meta.description().map(capitalised)) {
        Some(d) if group_of(name) != name || VERSION_GROUPS.iter().any(|(g, _)| g[0] == name) => format!("{d} (BCP)"),
        _ => "BCP".into(),
    }
}

/// A parish copy as a version: its description, else the day it was made.
fn copy_label(doc: &LiturgyDocument) -> String {
    match doc.meta.extra(VERSION) {
        Some(v) => v.to_string(),
        None => format!("Copy of {}", day_label(doc.meta.extra(CREATED).unwrap_or_default())),
    }
}

/// The versions of a service item that is a Prayer Book text or a parish
/// copy of one: the Prayer Book's (both Lord's Prayers, the three Opening
/// Acclamations) and the parish's copies; or, for one of the parish's own
/// items, its original and copies. Empty for any other item.
#[tauri::command]
pub fn cue_versions(app: AppHandle, engine: State<'_, Engine>, id: String) -> CmdResult<Vec<CueVersion>> {
    let service = engine.service().ok_or("no service is loaded")?;
    let doc = service.cue(&id).and_then(|c| c.document()).ok_or("no such item")?;
    let Some(base) = doc.meta.extra(BASED_ON).filter(|b| BUILTIN.iter().any(|(n, _)| n == b)) else {
        // One of the parish's own items with versions.
        let dir = user_dir(&app)?;
        let Some(lead) = own_family(&dir, doc) else { return Ok(Vec::new()) };
        let current = find_own_version(&dir, &lead, doc);
        return Ok(own_versions(&dir, &lead)
            .into_iter()
            .map(|(file, d)| CueVersion {
                label: own_label(&file, &lead, &d),
                current: current.as_deref() == Some(file.as_str()),
                id: format!("user:{file}"),
            })
            .collect());
    };
    let lead = group_of(base);
    let members: Vec<&str> = BUILTIN.iter().map(|(n, _)| *n).filter(|n| group_of(n) == lead).collect();
    let dir = user_dir(&app)?;
    let current_file = (!doc.meta.is_prayer_book_text()).then(|| find_version(&dir, doc)).flatten();
    let mut out: Vec<CueVersion> = members
        .iter()
        .map(|n| CueVersion {
            id: format!("builtin:{n}"),
            label: bcp_label(n),
            current: doc.meta.is_prayer_book_text() && *n == base,
        })
        .collect();
    let mut copies: Vec<(String, String, LiturgyDocument)> = user_files(&app)
        .into_iter()
        .filter_map(|p| {
            let d = ewm::load_file(&p).ok()?.document;
            let file = p.file_name()?.to_str()?.to_string();
            members
                .contains(&d.meta.extra(BASED_ON)?)
                .then(|| (d.meta.extra(CREATED).unwrap_or_default().to_string(), file, d))
        })
        .collect();
    copies.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.len().cmp(&b.1.len())).then(a.1.cmp(&b.1)));
    for (_, file, d) in copies {
        let mut label = copy_label(&d);
        // Copies of different texts with the same description.
        if members.len() > 1 && d.meta.extra(BASED_ON) != Some(base) {
            if let Some(of) =
                bcp_doc(d.meta.extra(BASED_ON).unwrap_or_default()).and_then(|b| b.meta.description().map(String::from))
            {
                label = format!("{label} ({of})");
            }
        }
        out.push(CueVersion {
            current: current_file.as_deref() == Some(file.as_str()),
            id: format!("user:{file}"),
            label,
        });
    }
    Ok(out)
}

/// Puts another version (from [`cue_versions`]) in place of a service
/// item's text, for this service only. The item keeps its place, title
/// and choices; a Prayers of the People takes the service's names again.
#[tauri::command]
pub fn cue_use_version(app: AppHandle, engine: State<'_, Engine>, id: String, version: String) -> CmdResult<()> {
    let service = engine.service().ok_or("no service is loaded")?;
    let doc = service.cue(&id).and_then(|c| c.document()).ok_or("no such item")?;
    let mut new = load(&app, &version)?;
    let prayers = match doc.meta.extra(BASED_ON) {
        Some(base) => {
            if new.meta.extra(BASED_ON).map(group_of) != Some(group_of(base)) {
                return Err("that is not a version of this item".into());
            }
            crate::services::PRAYERS_FORMS.contains(&base)
        }
        // One of the parish's own items: another of its versions.
        None => {
            let lead = own_family(&user_dir(&app)?, doc).ok_or("this item has no other versions")?;
            let file = user_file(&version)?;
            if file != lead && new.meta.extra(VERSION_OF) != Some(lead.as_str()) {
                return Err("that is not a version of this item".into());
            }
            new.meta.extra(USES) == Some(PRAYERS_OF_THE_PEOPLE)
        }
    };
    if prayers && version.starts_with("user:") {
        // Its own places for names, not the Prayer Book form's.
        new.meta.extra.push((crate::prayer_list::WOVEN_FROM.into(), version.clone()));
    }
    engine.edit_service(|s| {
        s.set_woven_document(&id, new).map_err(|e| e.to_string())?;
        if prayers {
            crate::prayer_list::weave_service(&app, s, true);
        }
        s.modified = true;
        Ok(())
    })
}

/// Turns an item that is the Prayer Book's text into a new dated parish
/// version (saved in the library), which can then be edited. Returns the
/// version's library id.
#[tauri::command]
pub fn cue_make_version(app: AppHandle, engine: State<'_, Engine>, id: String) -> CmdResult<String> {
    crate::sync::soon();
    let service = engine.service().ok_or("no service is loaded")?;
    let doc = service.cue(&id).and_then(|c| c.document()).ok_or("no such item")?.clone();
    if !doc.meta.is_prayer_book_text() {
        return Err("this item can already be edited".into());
    }
    let name = doc.meta.extra(BASED_ON).unwrap_or_default().to_string();
    let dir = user_dir(&app)?;
    let lib_id = save_version(&dir, &name, doc, None)?;
    let version = ewm::load_file(dir.join(user_file(&lib_id)?)).map_err(|e| e.to_string())?.document;
    engine.edit_service(|s| s.set_document(&id, version).map_err(|e| e.to_string()))?;
    Ok(lib_id)
}

/// Makes a version the default for its built-in item; `None` (or the
/// built-in item itself) goes back to the Prayer Book's text. For one of
/// the parish's own items (`base` is the original's `user:` id), one of its
/// versions; `None` (or the original) goes back to the original.
#[tauri::command]
pub fn library_set_default(app: AppHandle, base: String, id: Option<String>) -> CmdResult<()> {
    crate::sync::soon();
    if base.starts_with("user:") {
        return set_own_default(&user_dir(&app)?, &base, id.as_deref());
    }
    if !BUILTIN.iter().any(|(n, _)| *n == base) {
        return Err("no such built-in item".into());
    }
    let dir = user_dir(&app)?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let mut map = read_defaults(&dir);
    match id.as_deref().filter(|i| i.starts_with("user:")) {
        Some(id) => {
            let file = user_file(id)?;
            let doc = ewm::load_file(dir.join(file)).map_err(|e| e.to_string())?.document;
            if doc.meta.extra(BASED_ON) != Some(base.as_str()) {
                return Err("that item is not a version of this one".into());
            }
            map.insert(default_key(&base).to_string(), file.to_string());
        }
        // The Prayer Book's text of `base`: in a group sharing a default,
        // one of its other texts may be the one chosen.
        None if default_key(&base) != base => {
            map.insert(default_key(&base).to_string(), format!("builtin:{base}"));
        }
        None => {
            map.remove(&base);
        }
    }
    write_defaults(&dir, &map)
}

/// [`library_set_default`] for the parish's own item `lead` (`user:<file>`).
fn set_own_default(dir: &Path, lead: &str, id: Option<&str>) -> CmdResult<()> {
    let lead_file = user_file(lead)?;
    let mut map = read_defaults(dir);
    match id.filter(|i| *i != lead) {
        Some(id) => {
            let file = user_file(id)?;
            let doc = ewm::load_file(dir.join(file)).map_err(|e| e.to_string())?.document;
            if doc.meta.extra(BASED_ON).is_some() || doc.meta.extra(VERSION_OF) != Some(lead_file) {
                return Err("that item is not a version of this one".into());
            }
            map.insert(lead.to_string(), file.to_string());
        }
        None => {
            map.remove(lead);
        }
    }
    write_defaults(dir, &map)
}

fn user_files(app: &AppHandle) -> Vec<PathBuf> {
    let Ok(dir) = user_dir(app) else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some(ewm::EXTENSION))
        .collect();
    files.sort();
    files
}

/// A built-in item's document by name (e.g. `"collect-for-purity"`): the
/// parish's default version if it set one, else the Prayer Book's text.
pub fn builtin_doc(name: &str) -> Option<LiturgyDocument> {
    if let Some(dir) = crate::storage::root().map(|r| r.join("library")) {
        if let Some(doc) = default_doc(&dir, name) {
            return Some(doc);
        }
    }
    bcp_doc(name)
}

/// Front matter: what the parish uses an item for in a service.
pub const USES: &str = "uses";
/// [`USES`]: a form of the Prayers of the People.
pub const PRAYERS_OF_THE_PEOPLE: &str = "prayers_of_the_people";

/// Marks a library item as used for something in a service (or unmarks
/// it), e.g. a parish's own Prayers of the People.
#[tauri::command]
pub fn library_set_uses(app: AppHandle, id: String, uses: Option<String>) -> CmdResult<()> {
    crate::sync::soon();
    let path = user_dir(&app)?.join(user_file(&id)?);
    let mut doc = ewm::load_file(&path).map_err(|e| e.to_string())?.document;
    doc.meta.extra.retain(|(k, _)| k != USES);
    if let Some(u) = uses.map(|u| u.trim().to_string()).filter(|u| !u.is_empty()) {
        doc.meta.extra.push((USES.into(), u));
    }
    std::fs::write(&path, ewm::to_string(&doc)).map_err(|e| format!("could not save {}: {e}", path.display()))
}

/// Loads a library item's document by id.
pub fn load(app: &AppHandle, id: &str) -> CmdResult<LiturgyDocument> {
    if let Some(name) = id.strip_prefix("builtin:") {
        return bcp_doc(name).ok_or_else(|| "no such built-in item".into());
    }
    let path = user_dir(app)?.join(user_file(id)?);
    ewm::load_file(&path).map(|p| p.document).map_err(|e| e.to_string())
}

/// Every library item: built-in first (service order), then the user's.
/// Run apart from the window, so it opens at once from a slow shared folder.
#[tauri::command]
pub async fn library_list(app: AppHandle) -> Vec<LibraryEntry> {
    tauri::async_runtime::spawn_blocking(move || list_library(&app)).await.unwrap_or_default()
}

/// [`library_list`]. The parish's items are read again only when their
/// file has changed since last time (see [`crate::cache`]).
fn list_library(app: &AppHandle) -> Vec<LibraryEntry> {
    let mut out: Vec<LibraryEntry> = BUILTIN
        .iter()
        .filter_map(|(name, src)| ewm::parse(src).ok().map(|p| entry(format!("builtin:{name}"), &p.document, true)))
        .collect();
    // ("-3": entries now say what an item is used for, and a version's
    // description and group.)
    // ("-4": and which of the parish's own items they are versions of.)
    let mut cache = crate::cache::Cache::open(app, "library-4");
    for path in user_files(app) {
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
        let Some(stamp) = crate::cache::file_stamp(&path) else { continue };
        let read = || match ewm::load_file(&path) {
            Ok(p) => Some(entry(format!("user:{name}"), &p.document, false)),
            Err(e) => {
                tracing::warn!("skipping library file: {e}");
                None
            }
        };
        if let Some(e) = cache.get(&path, &stamp, read) {
            out.push(e);
        }
    }
    cache.save();
    // Which version of each built-in item services use.
    let defaults = user_dir(app).map(|d| read_defaults(&d)).unwrap_or_default();
    let ids: Vec<(String, bool)> = out.iter().map(|e| (e.id.clone(), e.builtin)).collect();
    for e in &mut out {
        e.default = match (&e.base, e.builtin) {
            (Some(base), false) => defaults.get(default_key(base)).is_some_and(|f| e.id == format!("user:{f}")),
            // One of the parish's own items with versions: the one chosen,
            // else (none, or its file is gone) the original.
            (None, false) => match &e.version_of {
                Some(lead) => match defaults.get(lead).map(|f| format!("user:{f}")) {
                    Some(f) if ids.iter().any(|(i, _)| *i == f) => e.id == f,
                    _ => e.id == *lead,
                },
                None => false,
            },
            (None, true) => {
                let name = e.id.trim_start_matches("builtin:");
                let key = default_key(name);
                match defaults.get(key) {
                    Some(f) if f.strip_prefix("builtin:").is_some() => f.strip_prefix("builtin:") == Some(name),
                    // A default whose file is gone falls back to the BCP.
                    Some(f) if ids.iter().any(|(i, _)| *i == format!("user:{f}")) => false,
                    _ => name == key,
                }
            }
            _ => false,
        };
    }
    mark_dupes(&mut out);
    out
}

/// A library item as a cue (resolved against the current service), for previews.
#[tauri::command]
pub fn library_preview(app: AppHandle, engine: State<'_, Engine>, id: String) -> CmdResult<Cue> {
    let doc = load(&app, &id)?;
    let mut cue = Cue::liturgy("preview", doc, None, CueOverrides::default());
    if let Some(service) = engine.service() {
        cue.rebuild(&service.context());
    }
    Ok(cue)
}

/// A library item as the bulletin prints it in full, or as the script
/// prints it (the Library's preview in EpiscoBulletin).
#[tauri::command]
pub fn library_print(
    app: AppHandle,
    engine: State<'_, Engine>,
    id: String,
    kind: episco_core::bulletin::DocKind,
) -> CmdResult<String> {
    let parish = crate::bulletin::parish(&app);
    let fonts = episco_core::fonts::Fonts::of(engine.service().as_deref(), &parish);
    let cue = library_preview(app, engine, id)?;
    Ok(episco_core::bulletin::item_html(&cue, kind, crate::storage::root().as_deref(), fonts))
}

/// Writes an edit typed into the Library's printed preview back to the
/// parish's item (the Prayer Book's own text is not changed).
#[tauri::command]
pub fn library_edit_line(
    app: AppHandle,
    id: String,
    block: usize,
    line: Option<usize>,
    edit: episco_core::bulletin::LineEdit,
) -> CmdResult<()> {
    let path = user_dir(&app)?
        .join(user_file(&id).map_err(|_| "The Prayer Book's text cannot be changed: make a copy to edit.")?);
    let doc = ewm::load_file(&path).map_err(|e| e.to_string())?.document;
    let new = episco_core::bulletin::edit_line(&doc, block, line, edit)?;
    if new != doc {
        crate::sync::soon();
        std::fs::write(&path, ewm::to_string(&new)).map_err(|e| format!("could not save {}: {e}", path.display()))?;
    }
    Ok(())
}

fn insert_documents(engine: &Engine, docs: Vec<LiturgyDocument>, after: Option<usize>) -> CmdResult<Vec<String>> {
    engine.edit_service(|s| {
        let start = after.map(|a| a + 1).unwrap_or(s.cues.len());
        let mut ids = Vec::new();
        for (at, doc) in (start..).zip(docs) {
            let mut cue = Cue::liturgy(s.unique_id(&doc.meta.title), doc, None, CueOverrides::default());
            cue.modified = true; // saved beside the plan on Save Service
            ids.push(s.insert_cue(at, cue));
        }
        Ok(ids)
    })
}

/// Adds library items to the service after cue index `after` (else at the end).
#[tauri::command]
pub fn library_add(
    app: AppHandle,
    engine: State<'_, Engine>,
    ids: Vec<String>,
    after: Option<usize>,
) -> CmdResult<Vec<String>> {
    let docs = ids.iter().map(|id| load(&app, id)).collect::<CmdResult<Vec<_>>>()?;
    insert_documents(&engine, docs, after)
}

/// Saves a cue's current text to My Library. With `replace` false, refuses
/// to overwrite an existing item of the same name (the UI then asks).
#[tauri::command]
pub fn library_save_cue(
    app: AppHandle,
    engine: State<'_, Engine>,
    id: String,
    replace: bool,
    version: Option<VersionSave>,
) -> CmdResult<String> {
    crate::sync::soon();
    let service = engine.service().ok_or("no service is loaded")?;
    let cue = service.cue(&id).ok_or("no such cue")?;
    let doc = cue.document().ok_or("announcements cues cannot be saved to the library")?;
    let dir = user_dir(&app)?;
    // A Prayer Book item (or a copy of one): saved as a version of it.
    if let Some(name) = doc.meta.extra(BASED_ON).filter(|n| BUILTIN.iter().any(|(b, _)| b == n)) {
        let existing = doc.meta.extra(CREATED).and_then(|_| find_version(&dir, doc));
        return match (version, existing) {
            (None, Some(file)) => Err(format!(
                "version:{}|{file}|{}",
                doc.meta.extra(CREATED).unwrap_or_default(),
                doc.meta.extra(VERSION).unwrap_or_default()
            )),
            (Some(VersionSave::Update), Some(file)) => {
                let path = dir.join(&file);
                std::fs::write(&path, ewm::to_string(doc))
                    .map_err(|e| format!("could not save {}: {e}", path.display()))?;
                Ok(format!("user:{file}"))
            }
            _ => save_version(&dir, name, doc.clone(), None),
        };
    }
    // One of the parish's own items with versions: that version, or a new one.
    if let Some(lead) = own_family(&dir, doc) {
        let existing = find_own_version(&dir, &lead, doc);
        return match (version, existing) {
            (None, Some(file)) => Err(format!(
                "version:{}|{file}|{}",
                doc.meta.extra(CREATED).unwrap_or_default(),
                doc.meta.extra(VERSION).unwrap_or_default()
            )),
            (Some(VersionSave::Update), Some(file)) => {
                write_doc(&dir.join(&file), doc)?;
                Ok(format!("user:{file}"))
            }
            _ => save_own_version(&dir, &lead, doc.clone(), None),
        };
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let (mut doc, name) = library_copy_of(doc)?;
    // A version of an item no longer in the library: an item of its own.
    doc.meta.extra.retain(|(k, _)| k != VERSION_OF && k != CREATED && k != VERSION);
    let path = dir.join(&name);
    if path.exists() && !replace {
        return Err(format!("exists:{}", doc.meta.title));
    }
    std::fs::write(&path, ewm::to_string(&doc)).map_err(|e| format!("could not save {}: {e}", path.display()))?;
    Ok(format!("user:{name}"))
}

/// The library's copy of an item and its file name. A hymn is kept under
/// its own number and title ("hymn-436-lift-up-your-heads"), never under its
/// place in the service: this week's entrance hymn may close the service
/// next time.
pub(crate) fn library_copy_of(doc: &LiturgyDocument) -> CmdResult<(LiturgyDocument, String)> {
    if doc.meta.effective_category() != episco_core::ElementCategory::Hymn {
        return Ok((doc.clone(), slug_file_name(&doc.meta.title, ewm::EXTENSION)));
    }
    let title = episco_core::hymn::library_title(doc).ok_or_else(|| {
        format!(
            "“{}” is the hymn's place in the service, not the hymn. Give it the hymn's number or title in the Editor, then save it to the library.",
            doc.meta.title
        )
    })?;
    let mut doc = doc.clone();
    doc.meta.title = title.clone();
    let label = episco_core::hymn::number_label(&doc.meta).unwrap_or_default();
    // "hymn-436-lift-up-your-heads", "hymn-wlp-787-you-are-the-light".
    let tag = label.strip_prefix("Hymn ").unwrap_or(&label);
    let stem = if title == label { format!("hymn {tag}") } else { format!("hymn {tag} {title}") };
    Ok((doc, slug_file_name(&stem, ewm::EXTENSION)))
}

/// Puts a library item into an existing cue in place of its text, keeping
/// the cue's name: a hymn from the library fills the "Entrance Hymn" slot
/// and stays the Entrance Hymn.
#[tauri::command]
pub fn library_fill_cue(
    app: AppHandle,
    engine: State<'_, Engine>,
    id: String,
    cue: String,
    verses: Option<Vec<u32>>,
) -> CmdResult<()> {
    let doc = load(&app, &id)?;
    engine.edit_service(|s| {
        let c = s.cue(&cue).ok_or("no such cue")?;
        let mut overrides = c.overrides.clone();
        // The place's name ("Entrance Hymn"), not a hymn chosen there before.
        overrides.title = Some(c.overrides.title.clone().unwrap_or_else(|| c.title.clone()));
        // The verses sung (To do); none: all of them.
        overrides.verses = verses.filter(|v| !v.is_empty());
        // A hymnal setting (the Sanctus as S 125, say) is sung: shown as a hymn.
        if doc.meta.effective_category() == episco_core::ElementCategory::Hymn && doc.meta.extra(BASED_ON).is_none() {
            overrides.category = None;
        }
        s.set_document(&cue, doc).map_err(|e| e.to_string())?;
        s.set_overrides(&cue, overrides).map_err(|e| e.to_string())
    })
}

/// How "Save to Library" saves a copy of a Prayer Book item that came
/// from one of the parish's versions.
#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionSave {
    /// Overwrite the version it came from.
    Update,
    /// Save another, dated version.
    New,
}

/// The version file a document came from (same item, same day made).
fn find_version(dir: &Path, doc: &LiturgyDocument) -> Option<String> {
    let (base, created) = (doc.meta.extra(BASED_ON)?, doc.meta.extra(CREATED)?);
    let entries = std::fs::read_dir(dir).ok()?;
    let mut files: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    files.sort();
    files.into_iter().find_map(|p| {
        let d = ewm::load_file(&p).ok()?.document;
        (d.meta.extra(BASED_ON) == Some(base)
            && d.meta.extra(CREATED) == Some(created)
            && d.meta.title == doc.meta.title)
            .then(|| p.file_name()?.to_str().map(String::from))
            .flatten()
    })
}

/// Makes a library item from pasted text (e.g. a prayer from the parish's
/// own copy of a supplemental liturgy) and saves it to the parish library.
/// With `replace` false, refuses to overwrite an item of the same name.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn library_create_from_text(
    app: AppHandle,
    title: String,
    category: episco_core::ElementCategory,
    citation: Option<String>,
    text: String,
    replace: bool,
    uses: Option<String>,
    rite: Option<String>,
) -> CmdResult<String> {
    crate::sync::soon();
    if title.trim().is_empty() {
        return Err("give the item a title".into());
    }
    let mut doc = episco_core::paste::document_from_text(&title, category, citation.as_deref(), &text, 70);
    if let Some(u) = uses.filter(|u| !u.trim().is_empty()) {
        doc.meta.extra.push((USES.into(), u));
    }
    // "I" or "II": offered for services in that rite only.
    if let Some(r) = rite.filter(|r| matches!(r.as_str(), "I" | "II")) {
        doc.meta.extra.retain(|(k, _)| k != "rite");
        doc.meta.extra.push(("rite".into(), r));
    }
    if !doc.blocks.iter().any(|b| matches!(b, episco_core::Block::Paragraph { .. })) {
        return Err("paste the text first".into());
    }
    let dir = user_dir(&app)?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let name = slug_file_name(&doc.meta.title, ewm::EXTENSION);
    let path = dir.join(&name);
    if path.exists() && !replace {
        return Err(format!("exists:{}", doc.meta.title));
    }
    std::fs::write(&path, ewm::to_string(&doc)).map_err(|e| format!("could not save {}: {e}", path.display()))?;
    Ok(format!("user:{name}"))
}

/// Deletes an item from My Library (built-in items cannot be deleted).
#[tauri::command]
pub fn library_delete(app: AppHandle, id: String) -> CmdResult<()> {
    crate::sync::soon();
    if id.starts_with("builtin:") {
        return Err("built-in items cannot be deleted".into());
    }
    let file = user_file(&id)?;
    let dir = user_dir(&app)?;
    let path = dir.join(file);
    let was_original = ewm::load_file(&path).is_ok_and(|p| p.document.meta.extra(VERSION_OF) == Some(file));
    std::fs::remove_file(&path).map_err(|e| format!("could not delete {}: {e}", path.display()))?;
    // The original of the parish's own item: its oldest copy takes its place.
    if was_original {
        promote_own_versions(&dir, file)?;
    }
    // A deleted default: back to the Prayer Book's text (or the original).
    let mut map = read_defaults(&dir);
    let before = map.len();
    map.retain(|_, f| f != file);
    if map.len() != before {
        write_defaults(&dir, &map)?;
    }
    Ok(())
}

/// Keeps one of the parish's copies of an item and removes the others
/// (services keep their own text, so nothing else changes).
#[tauri::command]
pub fn library_merge(app: AppHandle, keep: String, remove: Vec<String>) -> CmdResult<usize> {
    crate::sync::soon();
    let dir = user_dir(&app)?;
    let mut removed = 0;
    for id in remove.iter().filter(|id| **id != keep) {
        let path = dir.join(user_file(id)?);
        if path.is_file() {
            std::fs::remove_file(&path).map_err(|e| format!("could not delete {}: {e}", path.display()))?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// The My Library folder, so the operator can open it in Finder.
#[tauri::command]
pub fn library_folder(app: AppHandle) -> CmdResult<PathBuf> {
    let dir = user_dir(&app)?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

// ---- propers -------------------------------------------------------------

/// Finds the day, collect and readings in text pasted from the lectionary.
#[tauri::command]
pub fn parse_propers(text: String) -> Propers {
    propers::parse(&text)
}

/// Adds the chosen propers as cues after cue index `after`.
#[tauri::command]
pub fn add_propers(
    app: AppHandle,
    engine: State<'_, Engine>,
    items: Vec<ProperItem>,
    day: Option<String>,
    after: Option<usize>,
) -> CmdResult<Vec<String>> {
    let service = engine.service();
    let rite = service.as_ref().and_then(|s| s.rite).unwrap_or_default();
    let mut docs: Vec<_> = items.iter().map(|i| propers::build_document_in(i, day.as_deref(), rite)).collect();
    // Reading texts from the parish's Bible file, if it has one.
    crate::scripture::fill_documents(&app, &mut docs, service.and_then(|s| s.bible).unwrap_or_default());
    insert_documents(&engine, docs, after)
}

/// The Gospel's music line (a picture from the media library, sung before
/// it): `src` sets it (`None` removes it). The slides are put in order:
/// music, the announcement, the title, the text, the response.
#[tauri::command]
pub fn gospel_set_music(
    app: AppHandle,
    engine: State<'_, Engine>,
    id: String,
    src: Option<String>,
    alt: Option<String>,
) -> CmdResult<()> {
    crate::sync::soon();
    let music = src.filter(|p| !p.trim().is_empty()).map(|p| (p, alt.unwrap_or_default()));
    // The music chosen becomes the usual one: new services start with it.
    if let Some(m) = &music {
        remember_gospel_music(&app, m);
    }
    engine.edit_service(|s| {
        let doc = s.cue(&id).and_then(|c| c.document()).ok_or("no such item")?;
        let new = propers::arrange_gospel(doc, Some(music));
        s.set_document(&id, new).map_err(|e| e.to_string())
    })
}

/// The parish's usual music line before the Gospel (the last one chosen),
/// kept in the library folder as `gospel-music.json`.
fn gospel_music_file(app: &AppHandle) -> CmdResult<PathBuf> {
    crate::storage::data_dir(app, "gospel-music.json")
}

fn remember_gospel_music(app: &AppHandle, (src, alt): &(String, String)) {
    // Inside the library folder it is saved as `library:…`, which every
    // computer can find.
    let src = crate::storage::root()
        .and_then(|root| episco_core::portable::to_portable(src, &root))
        .unwrap_or_else(|| src.clone());
    if let Ok(path) = gospel_music_file(app) {
        let json = serde_json::json!({ "src": src, "alt": alt });
        if let Err(e) = std::fs::write(&path, json.to_string()) {
            tracing::warn!("could not save {}: {e}", path.display());
        }
    }
}

/// The music line new services put before the Gospel, if the parish has one.
pub fn usual_gospel_music(app: &AppHandle) -> Option<(String, String)> {
    let text = std::fs::read_to_string(gospel_music_file(app).ok()?).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let src = v.get("src")?.as_str()?.to_string();
    let alt = v.get("alt").and_then(|a| a.as_str()).unwrap_or_default().to_string();
    (!src.is_empty()).then_some((src, alt))
}

/// Rebuilds a psalm cue's slides: antiphon (start, end, every N verses),
/// verses per slide. Verses alternate plain (choir) and bold (congregation).
/// With `verses_text`, the verses are replaced by those pasted.
#[tauri::command]
pub fn psalm_arrange(
    engine: State<'_, Engine>,
    id: String,
    options: propers::PsalmOptions,
    verses_text: Option<String>,
) -> CmdResult<usize> {
    engine.edit_service(|s| {
        let doc = s.cue(&id).and_then(|c| c.document()).ok_or("no such item")?.clone();
        let doc = &doc;
        let pasted = verses_text.as_deref().map(str::trim).filter(|t| !t.is_empty());
        let verses = match pasted {
            Some(text) => {
                let v = propers::parse_psalm_text(text);
                if v.is_empty() {
                    return Err(
                        "no numbered verses found in the pasted text (lines should start with 1, 2, 3 …)".to_string()
                    );
                }
                v
            }
            None => propers::psalm_verses(doc),
        };
        if verses.is_empty() {
            return Err("this psalm has no verses yet: paste them into “Paste verses” first".to_string());
        }
        let arranged = propers::rearrange_psalm_with(doc, &options, &verses);
        let count = verses.len();
        s.set_document(&id, arranged).map_err(|e| e.to_string())?;
        Ok(count)
    })
}

// ---- the lectionary --------------------------------------------------------

/// The propers for a date from the lectionary: the observances possible
/// that day and the chosen one's Collect (both rites) and readings (both
/// tracks), with psalm verses from the Prayer Book.
#[tauri::command]
pub fn lectionary_propers(date: String, observance: Option<String>) -> CmdResult<episco_core::lectionary::DayPropers> {
    let date: episco_core::calendar::Date = date.parse()?;
    Ok(episco_core::lectionary::for_date(date, observance.as_deref()))
}

/// One item of the Daily Office's propers, as the Propers dialog lists it.
#[derive(serde::Serialize)]
pub struct OfficeItemInfo {
    /// "psalm", "lesson", "canticle" or "collect".
    kind: &'static str,
    title: String,
    citation: String,
    alternative: bool,
}

/// The Daily Office's propers for a date, for the Propers dialog.
#[derive(serde::Serialize)]
pub struct OfficePropersInfo {
    title: String,
    /// "Year One · Week of 2 Advent: Tuesday".
    info: String,
    items: Vec<OfficeItemInfo>,
}

fn office_items(
    date: &str,
    office: episco_core::daily_office::Office,
    rite: episco_core::bcp::Rite,
) -> CmdResult<(episco_core::daily_office::OfficePropers, Vec<episco_core::daily_office::OfficeItem>)> {
    let p = episco_core::daily_office::for_office(date.parse()?, office);
    let items = episco_core::daily_office::items(&p, rite);
    Ok((p, items))
}

/// The psalms, lessons, canticles and Collect of the Day appointed for
/// Morning or Evening Prayer on a date (the Daily Office Lectionary), in
/// the open service's rite.
#[tauri::command]
pub fn daily_office_propers(
    engine: State<'_, Engine>,
    date: String,
    office: episco_core::daily_office::Office,
) -> CmdResult<OfficePropersInfo> {
    let rite = engine.service().and_then(|s| s.rite).unwrap_or_default();
    let (p, items) = office_items(&date, office, rite)?;
    Ok(OfficePropersInfo {
        title: format!("{}: {}", office.label(), p.title),
        info: format!("{} · {}", p.year, p.source),
        items: items
            .into_iter()
            .map(|i| OfficeItemInfo {
                kind: i.kind,
                citation: i.document.meta.citation.clone().unwrap_or_default(),
                title: i.document.meta.title,
                alternative: i.alternative,
            })
            .collect(),
    })
}

/// Adds the chosen Daily Office items (indexes into
/// [`daily_office_propers`]' list) to the service after cue `after`.
#[tauri::command]
pub fn add_daily_office(
    app: AppHandle,
    engine: State<'_, Engine>,
    date: String,
    office: episco_core::daily_office::Office,
    picks: Vec<usize>,
    after: Option<usize>,
) -> CmdResult<Vec<String>> {
    let service = engine.service();
    let rite = service.as_ref().and_then(|s| s.rite).unwrap_or_default();
    let (_, items) = office_items(&date, office, rite)?;
    let mut docs: Vec<_> =
        items.into_iter().enumerate().filter(|(i, _)| picks.contains(i)).map(|(_, item)| item.document).collect();
    // Lesson texts from the parish's Bible file, if it has one.
    crate::scripture::fill_documents(&app, &mut docs, service.and_then(|s| s.bible).unwrap_or_default());
    insert_documents(&engine, docs, after)
}

/// Sets (or, with empty text, removes) the text of a reading from pasted
/// NRSV / NRSVue text, laid out about `words` words to a slide.
#[tauri::command]
pub fn reading_set_text(
    engine: State<'_, Engine>,
    id: String,
    text: String,
    version: episco_core::bible::BibleVersion,
    words: Option<usize>,
) -> CmdResult<usize> {
    engine.edit_service(|s| {
        let doc = s.cue(&id).and_then(|c| c.document()).ok_or("no such item")?;
        let new = episco_core::bible::set_reading_text(doc, &text, version, words.unwrap_or(40));
        let slides =
            new.blocks.iter().filter(|b| matches!(b, episco_core::Block::Paragraph { role: None, .. })).count();
        s.set_document(&id, new).map_err(|e| e.to_string())?;
        Ok(slides)
    })
}

/// The web page to copy a reading's text from.
#[tauri::command]
pub fn reading_url(citation: String, version: episco_core::bible::BibleVersion) -> String {
    version.passage_url(&citation)
}

/// Opens a reading's page on Bible Gateway / Oremus in the browser.
#[tauri::command]
pub fn open_passage(citation: String, version: episco_core::bible::BibleVersion) -> CmdResult<()> {
    let url = version.passage_url(&citation);
    let status = if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(&url).status()
    } else if cfg!(target_os = "windows") {
        std::process::Command::new("cmd").args(["/C", "start", "", &url]).status()
    } else {
        std::process::Command::new("xdg-open").arg(&url).status()
    };
    status.map(|_| ()).map_err(|e| format!("could not open the browser: {e}"))
}

// ---- hymns ------------------------------------------------------------------

/// Replaces a hymn's words with pasted text (from the parish's licensed
/// source), one stanza per slide. Returns the number of slides.
#[tauri::command]
pub fn hymn_set_text(
    engine: State<'_, Engine>,
    id: String,
    text: String,
    options: Option<episco_core::hymn::HymnOptions>,
) -> CmdResult<usize> {
    let opts = options.unwrap_or_default();
    engine.edit_service(|s| {
        let cue = s.cue(&id).ok_or("no such item")?;
        let doc = cue.document().ok_or("no such item")?;
        let new = episco_core::hymn::set_hymn_text(doc, &text, &opts);
        if new.blocks.is_empty() {
            return Err("no words found in the pasted text".to_string());
        }
        // The item keeps its place's name ("Entrance Hymn") once the hymn
        // has a title of its own.
        let mut overrides = cue.overrides.clone();
        overrides.title.get_or_insert_with(|| cue.title.clone());
        let n = new.slides().len();
        s.set_document(&id, new).map_err(|e| e.to_string())?;
        s.set_overrides(&id, overrides).map_err(|e| e.to_string())?;
        Ok(n)
    })
}

/// The sermon's preacher (To do, and the Editor's preacher panel): their
/// style, name and position, kept with the item and shown on its slide
/// ("The Very Rev. Jane Doe", then "Dean").
#[tauri::command]
pub fn sermon_set_preacher(
    engine: State<'_, Engine>,
    id: String,
    honorific: String,
    name: String,
    title: String,
) -> CmdResult<()> {
    use episco_core::{Block, Span};
    let (honorific, name, title) = (honorific.trim(), name.trim(), title.trim());
    engine.edit_service(|s| {
        let mut doc = s.cue(&id).and_then(|c| c.document()).ok_or("no such item")?.clone();
        doc.meta.extra.retain(|(k, _)| !matches!(k.as_str(), "preacher" | "preacher_honorific" | "preacher_title"));
        for (k, v) in [("preacher_honorific", honorific), ("preacher", name), ("preacher_title", title)] {
            if !v.is_empty() {
                doc.meta.extra.push((k.into(), v.into()));
            }
        }
        let person = [honorific, name].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
        let mut lines: Vec<Vec<Span>> =
            [person.as_str(), title].into_iter().filter(|x| !x.is_empty()).map(|x| vec![Span::plain(x)]).collect();
        if lines.is_empty() {
            lines.push(vec![Span::plain("")]);
        }
        match doc.blocks.iter().position(|b| matches!(b, Block::Paragraph { role: None, .. })) {
            Some(i) => doc.blocks[i] = Block::Paragraph { on: None, role: None, lines },
            None => {
                let at = doc.blocks.iter().position(|b| matches!(b, Block::Heading { .. })).map_or(0, |h| h + 1);
                doc.blocks.insert(at, Block::Paragraph { on: None, role: None, lines });
            }
        }
        s.set_document(&id, doc).map_err(|e| e.to_string())
    })
}

/// What a psalm is sung to (To do): said responsively, with no music; or its
/// antiphon (words and music line) and the musical setting of its verses.
#[derive(Debug, Default, serde::Deserialize)]
pub struct PsalmMusic {
    #[serde(default)]
    pub said: bool,
    /// The antiphon's words, for a psalm that has no antiphon yet.
    #[serde(default)]
    pub antiphon: Option<String>,
    /// A picture of the antiphon's music line.
    #[serde(default)]
    pub antiphon_music: Option<String>,
    /// A picture of the setting the verses are sung to.
    #[serde(default)]
    pub setting: Option<String>,
}

/// Marks a psalm said (it then needs no music), or gives it its antiphon and
/// setting.
#[tauri::command]
pub fn psalm_set_music(engine: State<'_, Engine>, id: String, music: PsalmMusic) -> CmdResult<()> {
    engine.edit_service(|s| {
        let doc = s.cue(&id).and_then(|c| c.document()).ok_or("no such item")?.clone();
        let doc = with_psalm_music(doc, &music);
        s.set_document(&id, doc).map_err(|e| e.to_string())
    })
}

fn with_psalm_music(mut doc: LiturgyDocument, music: &PsalmMusic) -> LiturgyDocument {
    use episco_core::Block;
    let some = |v: &Option<String>| v.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(String::from);
    doc.meta.extra.retain(|(k, _)| k != PSALM_SAID);
    if music.said {
        doc.meta.extra.push((PSALM_SAID.into(), "true".into()));
        return doc;
    }
    if let Some(setting) = some(&music.setting) {
        doc.meta.extra.retain(|(k, _)| k != "setting_image");
        doc.meta.extra.push(("setting_image".into(), setting));
    }
    let is_antiphon =
        |b: &Block| matches!(b, Block::Heading { text, .. } if text.eq_ignore_ascii_case(propers::ANTIPHON));
    let has_antiphon = doc.blocks.iter().any(is_antiphon);
    let image = |src: String| Block::Image { src, alt: propers::ANTIPHON.into(), fit: None, words: false };
    let music_line = some(&music.antiphon_music);
    if has_antiphon {
        if let Some(src) = music_line {
            // Every antiphon shows the same music line, under its heading.
            let mut out = Vec::with_capacity(doc.blocks.len());
            let mut blocks = doc.blocks.into_iter().peekable();
            while let Some(b) = blocks.next() {
                let heading = is_antiphon(&b);
                out.push(b);
                if heading {
                    if matches!(blocks.peek(), Some(Block::Image { .. })) {
                        blocks.next();
                    }
                    out.push(image(src.clone()));
                }
            }
            doc.blocks = out;
        }
        return doc;
    }
    let words = some(&music.antiphon);
    if words.is_none() && music_line.is_none() {
        return doc;
    }
    // A new antiphon at the start and the end, its music line with it.
    if let Some(src) = music_line {
        doc.blocks.retain(|b| !matches!(b, Block::Image { .. }));
        doc.blocks.insert(0, image(src));
    }
    let per = doc.meta.extra("verses_per_slide").and_then(|v| v.parse().ok()).unwrap_or(2);
    let opts = propers::PsalmOptions { antiphon: words, antiphon_every: 0, placed: false, verses_per_slide: per };
    propers::rearrange_psalm(&doc, &opts)
}

/// A psalm said responsively: it needs no antiphon or setting.
pub const PSALM_SAID: &str = "psalm_said";

// ---- anthems -----------------------------------------------------------------

/// Adds a choir anthem after cue index `after`: an item named for its place
/// ("Offertory Anthem") with the piece's title and composer, shown as a
/// lower third on the stream and listed in the bulletin.
#[tauri::command]
pub fn anthem_add(
    engine: State<'_, Engine>,
    after: Option<usize>,
    name: String,
    title: String,
    composer: String,
) -> CmdResult<String> {
    let name = match name.trim() {
        "" => "Anthem".to_string(),
        n => n.to_string(),
    };
    let doc = episco_core::music::anthem_document(&title, &composer);
    engine.edit_service(|s| {
        let at = after.map(|a| a + 1).unwrap_or(s.cues.len());
        let overrides = CueOverrides { title: Some(name.clone()), ..Default::default() };
        let mut cue = Cue::liturgy(s.unique_id(&name), doc, None, overrides);
        cue.modified = true;
        Ok(s.insert_cue(at, cue))
    })
}

/// Changes an anthem's title and composer; the item keeps its name.
#[tauri::command]
pub fn anthem_set(engine: State<'_, Engine>, id: String, title: String, composer: String) -> CmdResult<()> {
    engine.edit_service(|s| {
        let cue = s.cue(&id).ok_or("no such item")?;
        let doc = cue.document().ok_or("not an anthem")?;
        let new = episco_core::music::set_anthem(doc, &title, &composer);
        let mut overrides = cue.overrides.clone();
        overrides.title.get_or_insert_with(|| cue.title.clone());
        s.set_document(&id, new).map_err(|e| e.to_string())?;
        s.set_overrides(&id, overrides).map_err(|e| e.to_string())
    })
}

/// Makes a hymn's place an anthem's: "Offertory Hymn" becomes "Offertory
/// Anthem", waiting for the anthem's title and composer.
#[tauri::command]
pub fn hymn_to_anthem(engine: State<'_, Engine>, id: String) -> CmdResult<()> {
    engine.edit_service(|s| {
        let cue = s.cue(&id).ok_or("no such item")?;
        let place = cue.overrides.title.clone().unwrap_or_else(|| cue.title.clone());
        let name = anthem_place(&place);
        let overrides = CueOverrides { title: Some(name), ..Default::default() };
        s.set_document(&id, episco_core::music::anthem_document("", "")).map_err(|e| e.to_string())?;
        s.set_overrides(&id, overrides).map_err(|e| e.to_string())
    })
}

/// "Offertory Hymn" → "Offertory Anthem"; a name without "Hymn" → "Anthem".
fn anthem_place(place: &str) -> String {
    let place = place.trim();
    match place.len().checked_sub(4).filter(|&i| place.is_char_boundary(i) && place[i..].eq_ignore_ascii_case("hymn")) {
        Some(i) => format!("{}Anthem", &place[..i]),
        None => "Anthem".into(),
    }
}

#[derive(Serialize)]
pub struct HymnImport {
    added: usize,
    skipped: Vec<String>,
}

/// Imports hymns from text files into My Library: one file per hymn, named
/// with its number and title ("436 Lift Up Your Heads.txt"), holding the
/// words as copied from the parish's licensed source.
#[tauri::command]
pub async fn library_import_hymns(app: AppHandle) -> CmdResult<HymnImport> {
    crate::sync::soon();
    use tauri_plugin_dialog::DialogExt;
    let picked = app.dialog().file().add_filter("Hymn words", &["txt"]).blocking_pick_files().unwrap_or_default();
    let dir = user_dir(&app)?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let mut added = 0;
    let mut skipped = Vec::new();
    for file in picked {
        let path = file.into_path().map_err(|e| e.to_string())?;
        let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let Ok(text) = std::fs::read_to_string(&path) else {
            skipped.push(format!("{name} (not UTF-8 text)"));
            continue;
        };
        // "WLP 787 You Are the Light": the book, then the number and title.
        let (book, rest) = episco_core::hymn::split_book(&name);
        let (number, title) = episco_core::hymn::split_file_name(rest);
        let mut doc = episco_core::hymn::hymn_document(&title, number.as_deref(), &text, &Default::default());
        if let Some(b) = book {
            doc.meta.extra.push((episco_core::hymn::HYMNAL.into(), b.into()));
        }
        if doc.blocks.is_empty() {
            skipped.push(format!("{name} (no words)"));
            continue;
        }
        let Ok((doc, file_name)) = library_copy_of(&doc) else {
            skipped.push(format!("{name} (no hymn number or title)"));
            continue;
        };
        std::fs::write(dir.join(&file_name), ewm::to_string(&doc))
            .map_err(|e| format!("could not save {file_name}: {e}"))?;
        added += 1;
    }
    Ok(HymnImport { added, skipped })
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_psalms_music_from_to_do() {
        use episco_core::Block;
        let psalm: LiturgyDocument = "---\ntitle: Psalm 126\ntype: psalm\ncitation: Psalm 126\n---\n# Psalm 126\n\n[1] When the Lord restored the fortunes of Zion, *\nthen were we like those who dream.\n\n[2] **Then was our mouth filled with laughter, ***\n**and our tongue with shouts of joy.**\n".parse().unwrap();
        let images = |d: &LiturgyDocument| d.blocks.iter().filter(|b| matches!(b, Block::Image { .. })).count();
        let antiphons = |d: &LiturgyDocument| {
            d.blocks.iter().filter(|b| matches!(b, Block::Heading { text, .. } if text == propers::ANTIPHON)).count()
        };
        // Said: marked, and nothing else changes.
        let said = with_psalm_music(psalm.clone(), &PsalmMusic { said: true, ..Default::default() });
        assert_eq!(said.meta.extra(PSALM_SAID), Some("true"));
        assert_eq!(said.blocks, psalm.blocks);
        // A new antiphon with its music line, at the start and the end; the setting.
        let sung = with_psalm_music(
            said,
            &PsalmMusic {
                antiphon: Some("The Lord has done great things for us.".into()),
                antiphon_music: Some("library:music/Antiphon/126.png".into()),
                setting: Some("library:music/Setting/tone-8.png".into()),
                ..Default::default()
            },
        );
        assert_eq!(sung.meta.extra(PSALM_SAID), None, "sung now");
        assert_eq!(sung.meta.extra("setting_image"), Some("library:music/Setting/tone-8.png"));
        assert_eq!(antiphons(&sung), 2);
        assert_eq!(images(&sung), 2, "the music line with each antiphon");
        // Changing the music line changes it on every antiphon.
        let again = with_psalm_music(
            sung,
            &PsalmMusic { antiphon_music: Some("library:music/Antiphon/new.png".into()), ..Default::default() },
        );
        assert_eq!(antiphons(&again), 2);
        assert!(again
            .blocks
            .iter()
            .filter_map(|b| if let Block::Image { src, .. } = b { Some(src.as_str()) } else { None })
            .all(|s| s.ends_with("new.png")));
        assert_eq!(images(&again), 2);
    }

    #[test]
    fn a_hymns_place_named_for_an_anthem() {
        assert_eq!(anthem_place("Offertory Hymn"), "Offertory Anthem");
        assert_eq!(anthem_place("Communion hymn"), "Communion Anthem");
        assert_eq!(anthem_place("Hymn of Praise"), "Anthem");
    }

    use super::*;

    #[test]
    fn copies_of_an_item_are_marked() {
        let doc = |src: &str| -> LiturgyDocument { src.parse().unwrap() };
        let mut list = vec![
            entry(
                "user:a.ewm".into(),
                &doc("---\ntitle: Lift Up Your Heads\ntype: hymn\nhymn: \"436\"\n---\n1 Words\n"),
                false,
            ),
            entry(
                "user:b.ewm".into(),
                &doc("---\ntitle: Lift up your heads, ye mighty gates\ntype: hymn\nhymn: \"436\"\n---\n1 Words\n"),
                false,
            ),
            entry("user:c.ewm".into(), &doc("---\ntitle: The Parish Prayer\ntype: prayer\n---\nWords\n"), false),
            entry("user:d.ewm".into(), &doc("---\ntitle: Parish prayer\ntype: prayer\n---\nOther words\n"), false),
            entry(
                "user:e.ewm".into(),
                &doc("---\ntitle: Amazing Grace\ntype: hymn\nhymn: \"671\"\n---\n1 Words\n"),
                false,
            ),
        ];
        mark_dupes(&mut list);
        assert_eq!(list[0].dupes, vec!["user:b.ewm"]);
        assert_eq!(list[1].dupes, vec!["user:a.ewm"]);
        assert_eq!(list[2].dupes, vec!["user:d.ewm"]);
        assert!(list[4].dupes.is_empty());
    }

    #[test]
    fn hymns_are_saved_by_their_own_name() {
        let slot: LiturgyDocument = "---\ntitle: Entrance Hymn\ntype: hymn\n---\n1 Words\n".parse().unwrap();
        assert!(library_copy_of(&slot).is_err(), "only the slot's name");
        let mut hymn = slot.clone();
        hymn.meta.hymn_number = Some("436".into());
        let (doc, file) = library_copy_of(&hymn).unwrap();
        assert_eq!((doc.meta.title.as_str(), file.as_str()), ("Hymn 436", "hymn-436.ewm"));
        hymn.meta.title = "Lift Up Your Heads".into();
        let (doc, file) = library_copy_of(&hymn).unwrap();
        assert_eq!((doc.meta.title.as_str(), file.as_str()), ("Lift Up Your Heads", "hymn-436-lift-up-your-heads.ewm"));
        let prayer: LiturgyDocument = "---\ntitle: A Prayer\n---\nWords\n".parse().unwrap();
        assert_eq!(library_copy_of(&prayer).unwrap().1, "a-prayer.ewm");
    }

    #[test]
    fn parish_versions_of_prayer_book_items() {
        let dir = std::env::temp_dir().join(format!("episco-versions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let bcp = bcp_doc("nicene-creed").unwrap();
        assert_eq!(bcp.meta.extra(BASED_ON), Some("nicene-creed"));
        assert!(default_doc(&dir, "nicene-creed").is_none(), "no default: the BCP");
        // Two copies made today: dated, numbered apart.
        let a = save_version(&dir, "nicene-creed", bcp.clone(), None).unwrap();
        let b = save_version(&dir, "nicene-creed", bcp.clone(), None).unwrap();
        assert_ne!(a, b);
        assert!(a.starts_with(&format!("user:nicene-creed--{}", today())), "{a}");
        let file_a = a.trim_start_matches("user:");
        let mut edited = ewm::load_file(dir.join(file_a)).unwrap().document;
        assert_eq!(edited.meta.extra(CREATED), Some(today().as_str()));
        // The copy it came from is found again for "Update".
        assert!(find_version(&dir, &edited).is_some());
        edited.meta.title = "The Nicene Creed (parish)".into();
        std::fs::write(dir.join(file_a), ewm::to_string(&edited)).unwrap();
        // Set as the default: services get it.
        let mut map = BTreeMap::new();
        map.insert("nicene-creed".to_string(), file_a.to_string());
        write_defaults(&dir, &map).unwrap();
        assert_eq!(default_doc(&dir, "nicene-creed").unwrap().meta.title, "The Nicene Creed (parish)");
        // A missing file falls back.
        std::fs::remove_file(dir.join(file_a)).unwrap();
        assert!(default_doc(&dir, "nicene-creed").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn versions_of_the_parishs_own_items() {
        let dir = std::env::temp_dir().join(format!("episco-own-versions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let original =
            ewm::parse("---\ntitle: Prayer for the Parish\ncategory: prayer\n---\nO God, bless St. James.\n")
                .unwrap()
                .document;
        write_doc(&dir.join("prayer-for-the-parish.ewm"), &original).unwrap();
        let lead = "prayer-for-the-parish.ewm";
        // A copy: dated, described, and the original now has versions.
        let sung = save_own_version(&dir, lead, original.clone(), Some(" Sung ".into())).unwrap();
        assert!(sung.starts_with(&format!("user:prayer-for-the-parish--{}", today())), "{sung}");
        let sung_file = user_file(&sung).unwrap().to_string();
        let sung_doc = ewm::load_file(dir.join(&sung_file)).unwrap().document;
        assert_eq!(sung_doc.meta.extra(VERSION_OF), Some(lead));
        assert_eq!(sung_doc.meta.extra(VERSION), Some("Sung"));
        let lead_doc = ewm::load_file(dir.join(lead)).unwrap().document;
        assert_eq!(lead_doc.meta.extra(VERSION_OF), Some(lead));
        assert_eq!(own_family(&dir, &lead_doc).as_deref(), Some(lead));
        // A copy of a copy belongs to the same original.
        assert_eq!(own_lead(&dir, &sung_file, &sung_doc), lead);
        let plain = save_own_version(&dir, lead, sung_doc.clone(), None).unwrap();
        let plain_file = user_file(&plain).unwrap().to_string();
        // Listed original first, then by the day made; labelled.
        let all = own_versions(&dir, lead);
        assert_eq!(
            all.iter().map(|(f, _)| f.as_str()).collect::<Vec<_>>(),
            [lead, sung_file.as_str(), plain_file.as_str()]
        );
        assert_eq!(own_label(lead, lead, &all[0].1), "Original");
        assert_eq!(own_label(&sung_file, lead, &all[1].1), "Sung");
        assert_eq!(own_label(&plain_file, lead, &all[2].1), format!("Copy of {}", day_label(&today())));
        // A service's copy is traced to its version (for "Update").
        assert_eq!(find_own_version(&dir, lead, &sung_doc).as_deref(), Some(sung_file.as_str()));
        assert_eq!(find_own_version(&dir, lead, &lead_doc).as_deref(), Some(lead));
        // Versions are not duplicates of one another.
        let e = entry(sung.clone(), &sung_doc, false);
        assert_eq!(e.version_of.as_deref(), Some(&*format!("user:{lead}")));
        assert!(same_key(&e).is_none());
        // The default: one of its versions, not anything else.
        let lead_id = format!("user:{lead}");
        set_own_default(&dir, &lead_id, Some(&sung)).unwrap();
        assert_eq!(read_defaults(&dir).get(&lead_id), Some(&sung_file));
        assert!(set_own_default(&dir, &lead_id, Some("user:other.ewm")).is_err());
        // Deleting the original: the oldest copy takes its place, and the
        // default goes with it.
        std::fs::remove_file(dir.join(lead)).unwrap();
        promote_own_versions(&dir, lead).unwrap();
        let rest = own_versions(&dir, &sung_file);
        assert_eq!(rest.len(), 2);
        assert!(rest.iter().all(|(_, d)| d.meta.extra(VERSION_OF) == Some(sung_file.as_str())));
        assert!(read_defaults(&dir).is_empty(), "the new original is the default by itself");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn versions_are_described_and_grouped() {
        let dir = std::env::temp_dir().join(format!("episco-described-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // Both Lord's Prayers are versions of one item, with one default;
        // the Opening Acclamations are versions with a default each.
        assert_eq!(group_of("lords-prayer-traditional"), "lords-prayer");
        assert_eq!(default_key("lords-prayer-traditional"), "lords-prayer");
        assert_eq!(group_of("acclamation-lent"), "acclamation-ordinary");
        assert_eq!(default_key("acclamation-lent"), "acclamation-lent");
        assert_eq!(group_of("prayers-of-the-people-3"), "prayers-of-the-people-3", "each form is its own");
        assert_eq!(bcp_label("lords-prayer-traditional"), "Traditional (BCP)");
        assert_eq!(bcp_label("acclamation-easter"), "Easter (BCP)");
        assert_eq!(bcp_label("prayers-of-the-people-3"), "BCP");
        // A copy keeps its description; one without is known by its day.
        let bcp = bcp_doc("lords-prayer-traditional").unwrap();
        let id = save_version(&dir, "lords-prayer-traditional", bcp.clone(), Some("  St.  James ".into())).unwrap();
        let copy = ewm::load_file(dir.join(user_file(&id).unwrap())).unwrap().document;
        assert_eq!(copy.meta.extra(VERSION), Some("St. James"));
        assert_eq!(copy_label(&copy), "St. James");
        let plain = save_version(&dir, "lords-prayer", bcp_doc("lords-prayer").unwrap(), None).unwrap();
        let plain = ewm::load_file(dir.join(user_file(&plain).unwrap())).unwrap().document;
        assert_eq!(copy_label(&plain), format!("Copy of {}", day_label(&today())));
        // A copy of a copy is described anew.
        let again = save_version(&dir, "lords-prayer-traditional", copy, None).unwrap();
        assert_eq!(ewm::load_file(dir.join(user_file(&again).unwrap())).unwrap().document.meta.extra(VERSION), None);
        // The traditional text as the parish's Lord's Prayer: new services
        // (which ask for "lords-prayer") get it.
        let mut map = BTreeMap::new();
        map.insert("lords-prayer".to_string(), "builtin:lords-prayer-traditional".to_string());
        write_defaults(&dir, &map).unwrap();
        let got = default_doc(&dir, "lords-prayer").unwrap();
        assert_eq!(got.meta.extra(BASED_ON), Some("lords-prayer-traditional"));
        assert_eq!(got.meta.service_title(), "The Lord's Prayer");
        assert_eq!(day_label("2026-11-13"), "13 Nov 2026");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn every_builtin_item_parses_cleanly() {
        for (name, src) in BUILTIN {
            let parsed = ewm::parse(src).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(parsed.warnings.is_empty(), "{name}: {:?}", parsed.warnings);
            assert!(!parsed.document.slides().is_empty(), "{name} has no slides");
        }
        let names: Vec<&str> = BUILTIN.iter().map(|(n, _)| *n).collect();
        for ep in [
            "eucharistic-prayer-a",
            "eucharistic-prayer-b",
            "eucharistic-prayer-c",
            "eucharistic-prayer-d",
            "rite1/eucharistic-prayer-1",
            "rite1/eucharistic-prayer-2",
        ] {
            assert!(names.contains(&ep), "{ep}");
        }
        // Prayer C's people's lines are the people's, in bold.
        let c = builtin_doc("eucharistic-prayer-c").unwrap();
        let people: Vec<String> =
            c.blocks.iter().filter(|b| b.role() == Some(&episco_core::Role::People)).map(|b| b.plain_text()).collect();
        assert!(people.contains(&"Glory to you for ever and ever.".to_string()), "{people:?}");
        assert!(people.contains(&"Risen Lord, be known to us in the breaking of the Bread.".to_string()));
        // Texts said by everyone together are marked All.
        for name in ["nicene-creed", "rite1/nicene-creed", "lords-prayer", "confession", "rite1/humble-access"] {
            let d = builtin_doc(name).unwrap();
            assert!(d.blocks.iter().any(|b| b.role() == Some(&episco_core::Role::All)), "{name}");
            assert!(!d.blocks.iter().any(|b| b.role() == Some(&episco_core::Role::People)), "{name}");
        }
        let one = builtin_doc("rite1/eucharistic-prayer-1").unwrap();
        assert!(one.blocks.iter().any(|b| b.plain_text().starts_with("All glory be to thee, Almighty God")));
    }
}
