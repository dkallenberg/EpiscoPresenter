//! The parish prayer list (`prayer-list.json` in the library folder) and
//! the names read in each service's Prayers of the People.
//!
//! A service keeps its own names (`[prayer_names]` in its plan), taken from
//! the prayer list when the service is made and again when the list is
//! checked for it. Its Prayers of the People are woven from the form's text
//! in the library (`woven_from` on the item: a built-in name or a parish
//! item's `user:` id) and those names; a place with no names keeps the
//! Prayer Book's wording (see `episco_core::names`).

use std::hash::{Hash, Hasher};
use std::path::PathBuf;

use episco_core::calendar::Date;
use episco_core::names::{self, Joining, ListSettings, ListedName, Names, PrayerList, ServiceNames};
use episco_core::{LiturgyDocument, Service};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::engine::Engine;

type CmdResult<T> = Result<T, String>;

/// The list's file, at the top of the library folder.
pub const FILE: &str = "prayer-list.json";

/// Emitted when the prayer list changes.
pub const EVENT: &str = "episco://prayer-list";

/// Front matter of a woven Prayers of the People: the library item it was
/// woven from.
pub const WOVEN_FROM: &str = "woven_from";
/// Front matter of a woven Prayers of the People: a fingerprint of its text
/// as woven, to tell whether it was changed by hand since.
const WOVEN: &str = "woven";

fn list_path(app: &AppHandle) -> CmdResult<PathBuf> {
    crate::storage::data_dir(app, FILE)
}

/// The prayer list as saved (empty if there is none).
pub fn load(app: &AppHandle) -> PrayerList {
    list_path(app)
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save(app: &AppHandle, list: &PrayerList) -> CmdResult<()> {
    let path = list_path(app)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, serde_json::to_string_pretty(list).map_err(|e| e.to_string())?)
        .map_err(|e| format!("could not save {}: {e}", path.display()))?;
    crate::sync::soon();
    let _ = app.emit(EVENT, ());
    Ok(())
}

/// The parish's prayer-list settings.
pub fn settings(app: &AppHandle) -> ListSettings {
    crate::bulletin::parish(app).prayer_list
}

fn today() -> Date {
    crate::library::today().parse().unwrap_or_else(|_| Date::new(2026, 1, 1))
}

/// The list with names that have run their weeks taken off (and saved so,
/// by the planner only: the presentation computer never changes the list).
fn load_current(app: &AppHandle, settings: &ListSettings) -> PrayerList {
    let mut list = load(app);
    if !crate::storage::is_presenter() && list.drop_expired(settings, today()) {
        if let Err(e) = save(app, &list) {
            tracing::warn!("could not take expired names off the prayer list: {e}");
        }
    }
    list
}

/// The regular service a service is (its day and time), as
/// [`names::service_key`].
fn regular_key(service: &Service) -> Option<String> {
    let date: Date = service.date.as_deref()?.parse().ok()?;
    let time = service.time.as_deref().filter(|t| !t.trim().is_empty())?;
    let day = episco_core::regular::Weekday::ALL[date.weekday() as usize % 7];
    Some(names::service_key(day, time))
}

fn service_date(service: &Service) -> Date {
    service.date.as_deref().and_then(|d| d.parse().ok()).unwrap_or_else(today)
}

/// The names on the list for `service` now.
fn list_names(app: &AppHandle, settings: &ListSettings, service: &Service) -> Names {
    load_current(app, settings).names_on(settings, regular_key(service).as_deref(), service_date(service))
}

// ---- weaving --------------------------------------------------------------

/// Where the service's Prayers of the People are.
fn prayers_at(service: &Service) -> Option<usize> {
    service.cues.iter().position(crate::services::is_prayers)
}

fn fingerprint(doc: &LiturgyDocument) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for b in &doc.blocks {
        b.plain_text().hash(&mut h);
    }
    format!("{:016x}", h.finish())
}

fn extra<'a>(doc: &'a LiturgyDocument, key: &str) -> Option<&'a str> {
    doc.meta.extra(key)
}

fn set_extra(doc: &mut LiturgyDocument, key: &str, value: &str) {
    doc.meta.extra.retain(|(k, _)| k != key);
    doc.meta.extra.push((key.into(), value.into()));
}

/// Where a Prayers of the People's text comes from (a library item by id:
/// a built-in name or a parish `user:` id), and how the parish has several
/// names joined.
pub(crate) struct Lib<'a> {
    load: &'a dyn Fn(&str) -> Option<LiturgyDocument>,
    joining: Joining,
}

impl<'a> Lib<'a> {
    #[cfg(test)]
    fn new(load: &'a dyn Fn(&str) -> Option<LiturgyDocument>) -> Self {
        Lib { load, joining: Joining::default() }
    }
}

type Loader<'a, 'b> = &'a Lib<'b>;

/// Runs `f` with the app's library and the parish's way of reading names.
fn with_lib<R>(app: &AppHandle, f: impl FnOnce(&Lib) -> R) -> R {
    let load = library(app);
    f(&Lib { load: &load, joining: settings(app).joining })
}

/// The app's library.
fn library(app: &AppHandle) -> impl Fn(&str) -> Option<LiturgyDocument> + '_ {
    move |id: &str| {
        if id.starts_with("user:") {
            crate::library::load(app, id).ok()
        } else {
            crate::library::builtin_doc(id)
        }
    }
}

/// The text a Prayers of the People is woven from: the library item it
/// names, or itself while it still has its places; with the parish's
/// markers (`[, especially {Sick}]`) as places for names.
fn template(lib: Loader, doc: &LiturgyDocument) -> Option<(LiturgyDocument, Option<String>)> {
    let from = extra(doc, WOVEN_FROM).or_else(|| extra(doc, "based_on")).map(String::from);
    let loaded = from.as_deref().and_then(|f| (lib.load)(f)).map(|t| names::markers_to_places(&t));
    let own = || names::markers_to_places(doc);
    match loaded {
        Some(t) => Some((t, from)),
        None if names::has_places(&own()) => Some((own(), from)),
        None => None,
    }
}

/// Whether the service's prayers were changed by hand since they were
/// woven (a weave would lose those changes).
fn edited_by_hand(doc: &LiturgyDocument) -> bool {
    extra(doc, WOVEN).is_some_and(|w| w != fingerprint(doc))
}

/// `doc` (a Prayers of the People) with `names` woven in; `None` if it has
/// no places for names.
fn woven(load: Loader, doc: &LiturgyDocument, names: &Names) -> Option<LiturgyDocument> {
    let (template, from) = template(load, doc)?;
    if !names::has_places(&template) {
        return None;
    }
    let mut out = names::weave_joined(&template, names, load.joining);
    // Keep what the service set on the item (its title, bulletin choice …).
    out.meta = doc.meta.clone();
    if let Some(from) = from {
        set_extra(&mut out, WOVEN_FROM, &from);
    }
    let print = fingerprint(&out);
    set_extra(&mut out, WOVEN, &print);
    Some(out)
}

/// Weaves the service's names into its Prayers of the People. Returns
/// whether they changed. Prayers changed by hand are left alone unless
/// `over_hand_edits`.
pub fn weave_service(app: &AppHandle, service: &mut Service, over_hand_edits: bool) -> bool {
    with_lib(app, |lib| weave_with(lib, service, over_hand_edits))
}

fn weave_with(load: Loader, service: &mut Service, over_hand_edits: bool) -> bool {
    let Some(at) = prayers_at(service) else { return false };
    let Some(doc) = service.cues[at].document().cloned() else { return false };
    if edited_by_hand(&doc) && !over_hand_edits {
        return false;
    }
    let names = service.prayer_names.as_ref().map(|n| n.names.clone()).unwrap_or_default();
    let Some(new) = woven(load, &doc, &names) else { return false };
    if new == doc {
        return false;
    }
    let id = service.cues[at].id.clone();
    service.set_woven_document(&id, new).is_ok()
}

/// A service not yet checked follows the prayer list: takes the list's
/// names as they are now and has them read in. Returns whether anything
/// changed. A checked service keeps its own names; the presentation
/// computer changes nothing.
pub fn follow_list(app: &AppHandle, service: &mut Service) -> bool {
    if crate::storage::is_presenter() {
        return false;
    }
    let names = list_names(app, &settings(app), service);
    with_lib(app, |lib| follow_with(lib, service, names))
}

fn follow_with(load: Loader, service: &mut Service, names: Names) -> bool {
    let Some(doc) = prayers_at(service).and_then(|at| service.cues[at].document()) else { return false };
    if !template(load, doc).is_some_and(|(t, _)| names::has_places(&t)) {
        return false;
    }
    let current = service.prayer_names.clone().unwrap_or_default();
    // Checked: the weekly names are the service's own; the bishops, clergy
    // and the rest still follow the list.
    let names = if current.checked { with_standing(&current.names, &names) } else { names };
    if current.names == names {
        return false;
    }
    service.prayer_names = Some(ServiceNames { names, ..current });
    weave_with(load, service, false);
    true
}

/// `weekly`'s weekly groups with `list`'s other groups (bishops, clergy …).
fn with_standing(weekly: &Names, list: &Names) -> Names {
    let mut out: Names =
        weekly.iter().filter(|(g, _)| names::is_weekly(g)).map(|(g, v)| (g.clone(), v.clone())).collect();
    out.extend(list.iter().filter(|(g, _)| !names::is_weekly(g)).map(|(g, v)| (g.clone(), v.clone())));
    out
}

/// The open service follows the prayer list, its form's text and the
/// parish's way of reading names (after any of them changes, or when it is
/// opened).
pub fn follow_open(app: &AppHandle, engine: &Engine) {
    if crate::storage::is_presenter() {
        return;
    }
    let Some(open) = engine.service() else { return };
    let mut copy = (*open).clone();
    // follow_list weaves new names in; with none, the form's text or how
    // names are read may still have changed.
    if !follow_list(app, &mut copy) && !weave_service(app, &mut copy, false) {
        return;
    }
    // Someone else has it open (view only): edit_service says no; fine.
    let _ = engine.edit_service(|s| {
        s.prayer_names = copy.prayer_names.clone();
        weave_service(app, s, false);
        s.modified = true;
        s.rebuild_all();
        Ok(())
    });
}

/// A new service's names, from the list, and its prayers woven with them.
pub fn start_service(app: &AppHandle, service: &mut Service) {
    let settings = settings(app);
    service.prayer_names = Some(ServiceNames { names: list_names(app, &settings, service), ..Default::default() });
    weave_service(app, service, true);
}

/// The service's prayers for the website bulletin: without the names of
/// the sick when the parish leaves them off.
pub fn for_website(app: &AppHandle, service: &Service) -> Option<Service> {
    if !settings(app).sick_off_website {
        return None;
    }
    let names = service.prayer_names.as_ref()?;
    if !names.names.get("sick").is_some_and(|n| !n.is_empty()) {
        return None;
    }
    let mut copy = service.clone();
    if let Some(n) = copy.prayer_names.as_mut() {
        n.names.remove("sick");
    }
    weave_service(app, &mut copy, false).then_some(copy)
}

// ---- commands -------------------------------------------------------------

/// The prayer list, with what the screen needs to show it.
#[derive(Debug, Serialize)]
pub struct ListView {
    pub list: PrayerList,
    pub settings: ListSettings,
    pub groups: Vec<names::Group>,
    /// The regular services (key, label), for a list each.
    pub services: Vec<(String, String)>,
    pub today: String,
    /// How long each name has been on, by list ("" the parish's) and
    /// position: "3 weeks".
    pub weeks: std::collections::BTreeMap<String, Vec<NameState>>,
}

/// How a name on the list stands.
#[derive(Debug, Serialize)]
pub struct NameState {
    pub weeks: String,
    /// In its last week before it is dropped.
    pub due: bool,
}

fn states(list: &[ListedName], settings: &ListSettings, on: Date) -> Vec<NameState> {
    list.iter().map(|n| NameState { weeks: n.weeks_label(on), due: settings.is_due(n, on) }).collect()
}

#[tauri::command]
pub fn prayer_list_get(app: AppHandle) -> ListView {
    let settings = settings(&app);
    let list = load_current(&app, &settings);
    let today = today();
    let mut weeks = std::collections::BTreeMap::new();
    weeks.insert(String::new(), states(&list.names, &settings, today));
    for (k, l) in &list.by_service {
        weeks.insert(k.clone(), states(l, &settings, today));
    }
    let services = crate::bulletin::parish(&app)
        .services
        .iter()
        .filter(|s| !s.time.trim().is_empty())
        .map(|s| {
            let key = names::service_key(s.day, &s.time);
            let label = if s.name.trim().is_empty() { key.clone() } else { format!("{} ({key})", s.name.trim()) };
            (key, label)
        })
        .collect();
    ListView { list, settings, groups: names::GROUPS.to_vec(), services, today: today.to_string(), weeks }
}

/// Saves the prayer list. A name with no date is dated today, by whoever
/// is using this computer.
#[tauri::command]
pub fn prayer_list_set(app: AppHandle, engine: State<'_, Engine>, mut list: PrayerList) -> CmdResult<ListView> {
    let (today, me) = (today().to_string(), crate::storage::settings().name);
    for n in list.names.iter_mut().chain(list.by_service.values_mut().flatten()) {
        n.name = n.name.trim().to_string();
        if n.added.trim().is_empty() {
            n.added = today.clone();
            n.added_by = me.clone();
        }
    }
    list.names.retain(|n| !n.name.is_empty() && names::is_group(&n.group));
    for l in list.by_service.values_mut() {
        l.retain(|n| !n.name.is_empty() && names::is_group(&n.group));
    }
    list.by_service.retain(|_, l| !l.is_empty());
    save(&app, &list)?;
    follow_open(&app, &engine);
    Ok(prayer_list_get(app))
}

/// Adds the names in a Prayers of the People Weaver export (its JSON text)
/// to the list (`service`: a regular service's list, else the parish's).
/// Names already on the list are not added twice. Returns how many were.
#[tauri::command]
pub fn prayer_list_import_weaver(
    app: AppHandle,
    engine: State<'_, Engine>,
    json: String,
    service: Option<String>,
) -> CmdResult<usize> {
    let mut list = load(&app);
    let found = names::from_weaver(&json, &today().to_string(), &crate::storage::settings().name)?;
    let target = match service.filter(|s| !s.is_empty()) {
        Some(k) => list.by_service.entry(k).or_default(),
        None => &mut list.names,
    };
    let mut added = 0;
    for n in found {
        if !target.iter().any(|t| t.group == n.group && t.name.eq_ignore_ascii_case(&n.name)) {
            target.push(n);
            added += 1;
        }
    }
    save(&app, &list)?;
    follow_open(&app, &engine);
    Ok(added)
}

/// One place for names in the service's Prayers of the People.
#[derive(Debug, Serialize)]
pub struct PlaceView {
    pub groups: Vec<String>,
    /// "The sick and those in need".
    pub label: String,
    /// The words read with the names, "…" for them: ", especially …".
    pub with: String,
    /// The petition it is in, with those words: "Give to the departed
    /// eternal rest, especially …."
    pub petition: String,
}

/// The petition a place is in, with its words for names ("…" for them).
fn petition_of(doc: &LiturgyDocument, place: &episco_core::NamePlace) -> String {
    let with = place.with.replace("N..", "….").replace("N.", "…");
    for block in &doc.blocks {
        let episco_core::Block::Paragraph { lines, .. } = block else { continue };
        for line in lines {
            if !line.iter().any(|s| s.place.as_deref() == Some(place)) {
                continue;
            }
            let mut text = String::new();
            let mut in_place = false;
            for s in line {
                match s.place.as_deref() {
                    Some(p) if p == place => {
                        if !in_place {
                            text.push_str(&with);
                        }
                        in_place = true;
                    }
                    _ => {
                        in_place = false;
                        text.push_str(&s.text);
                    }
                }
            }
            return text.trim().trim_start_matches('\t').to_string();
        }
    }
    with
}

/// The open service's names and where they go.
#[derive(Debug, Serialize)]
pub struct ServiceView {
    /// The service has a Prayers of the People with places for names.
    pub has_places: bool,
    pub form: String,
    /// The groups the form has places for, in list order.
    pub groups: Vec<names::Group>,
    pub places: Vec<PlaceView>,
    /// The names the service uses now.
    pub names: ServiceNames,
    /// The names on the prayer list for this service now, with how long
    /// each has been on by the service's date.
    pub list: Vec<ListedNameView>,
    /// The names the list gives this service (to take them again).
    pub list_names: Names,
    /// Its prayers were changed by hand since the names were woven in.
    pub edited_by_hand: bool,
    pub date: String,
}

#[derive(Debug, Serialize)]
pub struct ListedNameView {
    #[serde(flatten)]
    pub name: ListedName,
    pub weeks: String,
    pub due: bool,
    /// Run its weeks by the service's date: not read in.
    pub dropped: bool,
}

fn view(app: &AppHandle, service: &Service) -> ServiceView {
    let settings = settings(app);
    let date = service_date(service);
    let list = load_current(app, &settings);
    let entries = list.list_for(&settings, regular_key(service).as_deref());
    let doc = prayers_at(service).and_then(|at| service.cues[at].document().cloned());
    let template = doc.as_ref().and_then(|d| with_lib(app, |lib| template(lib, d))).map(|(t, _)| t);
    let places = template.as_ref().map(names::places).unwrap_or_default();
    let label = |g: &str| names::group_of(g).map(|x| x.label).unwrap_or("");
    let groups = template
        .as_ref()
        .map(|t| names::groups_in(t).into_iter().filter_map(names::group_of).copied().collect())
        .unwrap_or_default();
    let used: Vec<String> = places.iter().flat_map(|p| p.groups.clone()).collect();
    ServiceView {
        has_places: !places.is_empty(),
        form: doc.as_ref().map(|d| d.meta.title.clone()).unwrap_or_default(),
        groups,
        places: places
            .iter()
            .map(|p| PlaceView {
                groups: p.groups.clone(),
                label: p.groups.iter().map(|g| label(g)).collect::<Vec<_>>().join(", "),
                with: p.with.replace("N..", "….").replace("N.", "…").trim().to_string(),
                petition: template.as_ref().map(|t| petition_of(t, p)).unwrap_or_default(),
            })
            .collect(),
        names: service.prayer_names.clone().unwrap_or_default(),
        list: entries
            .iter()
            .filter(|n| used.contains(&n.group))
            .map(|n| ListedNameView {
                name: n.clone(),
                weeks: n.weeks_label(date),
                due: settings.is_due(n, date),
                dropped: settings.is_dropped(n, date),
            })
            .collect(),
        list_names: list.names_on(&settings, regular_key(service).as_deref(), date),
        edited_by_hand: doc.as_ref().is_some_and(edited_by_hand),
        date: date.to_string(),
    }
}

/// The open service's names and where they go.
#[tauri::command]
pub fn service_prayer_names(app: AppHandle, engine: State<'_, Engine>) -> CmdResult<ServiceView> {
    let service = engine.service().ok_or("no service is open")?;
    Ok(view(&app, &service))
}

/// Sets the open service's names (`checked`: the list has been checked for
/// it) and weaves them into its prayers. Prayers changed by hand are
/// rewoven only with `over_hand_edits`; otherwise this fails with
/// "edited by hand", so the screen can ask first.
#[tauri::command]
pub fn service_set_prayer_names(
    app: AppHandle,
    engine: State<'_, Engine>,
    names: Names,
    checked: bool,
    over_hand_edits: Option<bool>,
) -> CmdResult<ServiceView> {
    let names: Names = names
        .into_iter()
        .filter(|(g, _)| names::is_group(g))
        .map(|(g, v)| (g, v.into_iter().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect::<Vec<_>>()))
        .filter(|(_, v)| !v.is_empty())
        .collect();
    let over = over_hand_edits.unwrap_or(false);
    // The weekly names as checked; the others as the prayer list has them.
    let names = match engine.service() {
        Some(open) => with_standing(&names, &list_names(&app, &settings(&app), &open)),
        None => names,
    };
    engine.edit_service(|s| {
        let edited = prayers_at(s).and_then(|at| s.cues[at].document()).is_some_and(edited_by_hand);
        let old = s.prayer_names.clone().unwrap_or_default();
        if edited && !over && old.names != names {
            return Err("edited by hand".to_string());
        }
        let mut new = ServiceNames { names, ..old.clone() };
        if checked && !old.checked {
            new.checked = true;
            new.checked_by = crate::storage::settings().name;
            new.checked_on = today().to_string();
        }
        s.prayer_names = Some(new);
        weave_service(&app, s, over);
        s.modified = true;
        s.rebuild_all();
        Ok(())
    })?;
    let service = engine.service().ok_or("no service is open")?;
    Ok(view(&app, &service))
}

#[cfg(test)]
mod tests {
    use super::*;
    use episco_core::bcp::Rite;

    fn bcp(id: &str) -> Option<LiturgyDocument> {
        crate::library::bcp_doc(id)
    }

    fn service(form: crate::services::PrayersForm) -> Service {
        let opts = crate::services::ServiceOptions {
            rite: Some(Rite::Two),
            prayers: Some(form),
            propers: Some(false),
            ..Default::default()
        };
        let mut s = crate::services::build_for_test("2026-11-08".parse().unwrap(), opts);
        weave_with(&Lib::new(&bcp), &mut s, true);
        s
    }

    fn prayers(s: &Service) -> LiturgyDocument {
        s.cues[prayers_at(s).unwrap()].document().unwrap().clone()
    }

    fn text(d: &LiturgyDocument) -> String {
        d.blocks.iter().map(|b| b.plain_text()).collect::<Vec<_>>().join("\n")
    }

    fn with_names(s: &mut Service, pairs: &[(&str, &[&str])]) {
        let names = pairs.iter().map(|(g, n)| (g.to_string(), n.iter().map(|x| x.to_string()).collect())).collect();
        s.prayer_names = Some(ServiceNames { names, ..Default::default() });
    }

    #[test]
    fn a_new_service_reads_its_names_in_and_drops_them_again() {
        let mut s = service(crate::services::PrayersForm::III);
        let plain = text(&prayers(&s));
        assert!(plain.contains("Give to the departed eternal rest.\n"), "no names: as the Prayer Book");
        assert_eq!(extra(&prayers(&s), WOVEN_FROM), Some("prayers-of-the-people-3"));
        with_names(&mut s, &[("departed", &["James"]), ("sick", &["Mary", "Robert"])]);
        assert!(weave_with(&Lib::new(&bcp), &mut s, false));
        let t = text(&prayers(&s));
        assert!(t.contains("Give to the departed eternal rest, especially James."), "{t}");
        assert!(t.contains("grief or trouble, especially Mary and Robert;"), "{t}");
        // Names taken off: the Prayer Book's text again, from the library.
        with_names(&mut s, &[]);
        assert!(weave_with(&Lib::new(&bcp), &mut s, false));
        assert_eq!(text(&prayers(&s)), plain);
    }

    #[test]
    fn prayers_changed_by_hand_are_not_rewoven_unless_asked() {
        let mut s = service(crate::services::PrayersForm::III);
        let at = prayers_at(&s).unwrap();
        let mut doc = prayers(&s);
        if let episco_core::Block::Paragraph { lines, .. } = &mut doc.blocks[1] {
            lines[0] = vec![episco_core::Span::plain("Father, we pray for your holy Church, here and everywhere;")];
        }
        // A parish version, changed in the Editor.
        doc.meta.extra.push(("created".into(), "2026-11-01".into()));
        let id = s.cues[at].id.clone();
        s.set_document(&id, doc).unwrap();
        assert!(edited_by_hand(&prayers(&s)));
        with_names(&mut s, &[("departed", &["James"])]);
        assert!(!weave_with(&Lib::new(&bcp), &mut s, false));
        assert!(text(&prayers(&s)).contains("here and everywhere"));
        assert!(weave_with(&Lib::new(&bcp), &mut s, true));
        let t = text(&prayers(&s));
        assert!(!t.contains("here and everywhere") && t.contains("especially James"), "{t}");
        assert!(!edited_by_hand(&prayers(&s)));
    }

    #[test]
    fn a_parish_copy_with_markers_reads_the_names() {
        // The copy as Make a copy saves it, edited as text and saved again.
        let copy = names::places_to_markers(&bcp("prayers-of-the-people-3").unwrap());
        let mut text_of = episco_core::ewm::to_string(&copy);
        assert!(text_of.contains("grief or trouble[, especially {Sick}];"), "{text_of}");
        text_of = text_of.replace("[, especially {Sick}]", "[, and we pray for {Sick}]");
        let edited = episco_core::ewm::parse(&text_of).unwrap().document;
        let load = |id: &str| if id == "user:ours.ewm" { Some(edited.clone()) } else { bcp(id) };
        let lib = Lib { load: &load, joining: Joining::NoSerialComma };
        let mut s = service(crate::services::PrayersForm::III);
        let at = prayers_at(&s).unwrap();
        let mut doc = prayers(&s);
        set_extra(&mut doc, WOVEN_FROM, "user:ours.ewm");
        let id = s.cues[at].id.clone();
        s.set_woven_document(&id, doc).unwrap();
        with_names(&mut s, &[("sick", &["Mary", "Robert", "David"]), ("bishop", &["Douglas, our Bishop"])]);
        assert!(weave_with(&lib, &mut s, true));
        let read = text(&prayers(&s));
        assert!(read.contains("grief or trouble, and we pray for Mary, Robert and David;"), "{read}");
        assert!(read.contains("priests, and deacons, especially Douglas, our Bishop;"), "{read}");
        // No names: the bracketed words are left out.
        with_names(&mut s, &[]);
        assert!(weave_with(&lib, &mut s, false));
        assert!(text(&prayers(&s)).contains("from any grief or trouble;"));
    }

    #[test]
    fn a_new_form_takes_the_same_names() {
        let mut s = service(crate::services::PrayersForm::I);
        with_names(&mut s, &[("bishop", &["Douglas, our Bishop"])]);
        weave_with(&Lib::new(&bcp), &mut s, false);
        assert!(text(&prayers(&s)).contains("For Douglas, our Bishop, and for all the clergy"));
        let mut doc = bcp("prayers-of-the-people-5").unwrap();
        doc.meta.title = "The Prayers of the People (Form V)".into();
        let id = s.cues[prayers_at(&s).unwrap()].id.clone();
        s.set_woven_document(&id, doc).unwrap();
        weave_with(&Lib::new(&bcp), &mut s, true);
        assert!(text(&prayers(&s)).contains("For Douglas, our Bishop, for all bishops"));
    }

    #[test]
    fn a_service_follows_the_list_until_it_is_checked() {
        let mut s = service(crate::services::PrayersForm::III);
        let list = |n: &[&str]| -> Names { [("sick".to_string(), n.iter().map(|x| x.to_string()).collect())].into() };
        assert!(follow_with(&Lib::new(&bcp), &mut s, list(&["Mary"])));
        assert!(text(&prayers(&s)).contains("especially Mary;"));
        assert!(!follow_with(&Lib::new(&bcp), &mut s, list(&["Mary"])), "nothing new");
        assert!(follow_with(&Lib::new(&bcp), &mut s, list(&["Mary", "Ann"])));
        assert!(text(&prayers(&s)).contains("especially Mary and Ann;"));
        s.prayer_names.as_mut().unwrap().checked = true;
        assert!(!follow_with(&Lib::new(&bcp), &mut s, list(&["Robert"])), "a checked service keeps its names");
        assert!(text(&prayers(&s)).contains("especially Mary and Ann;"));
    }

    #[test]
    fn a_checked_service_keeps_its_weekly_names_but_takes_new_clergy() {
        let mut s = service(crate::services::PrayersForm::III);
        let list = |sick: &str, clergy: &str| -> Names {
            [("sick".to_string(), vec![sick.to_string()]), ("clergy".to_string(), vec![clergy.to_string()])].into()
        };
        follow_with(&Lib::new(&bcp), &mut s, list("Mary", "Fr. Thomas, Rector"));
        s.prayer_names.as_mut().unwrap().checked = true;
        assert!(follow_with(&Lib::new(&bcp), &mut s, list("Robert", "Mtr. Sarah, Rector")));
        let t = text(&prayers(&s));
        assert!(t.contains("especially Mary;") && t.contains("especially Mtr. Sarah, Rector;"), "{t}");
    }

    #[test]
    fn an_older_service_with_the_prayer_book_text_follows_too() {
        let mut s = service(crate::services::PrayersForm::III);
        // As made before places for names: the text, no woven marks.
        let at = prayers_at(&s).unwrap();
        let mut doc = names::weave(&bcp("prayers-of-the-people-3").unwrap(), &Names::new());
        doc.meta.extra.retain(|(k, _)| k != WOVEN_FROM && k != WOVEN);
        let id = s.cues[at].id.clone();
        s.set_woven_document(&id, doc).unwrap();
        s.prayer_names = None;
        assert!(!follow_with(&Lib::new(&bcp), &mut s, Names::new()), "no names: left as it is");
        assert!(follow_with(&Lib::new(&bcp), &mut s, [("departed".to_string(), vec!["James".to_string()])].into()));
        assert!(text(&prayers(&s)).contains("eternal rest, especially James."));
    }

    #[test]
    fn each_place_shows_its_petition() {
        let doc = bcp("prayers-of-the-people-3").unwrap();
        let petitions: Vec<String> = names::places(&doc).iter().map(|p| petition_of(&doc, p)).collect();
        assert!(petitions.contains(&"Give to the departed eternal rest, especially ….".to_string()), "{petitions:?}");
        assert!(
            petitions
                .contains(&"We give thanks for ….  Let us pray for our own needs and those of others.".to_string())
                || petitions.iter().any(|p| p.starts_with("We give thanks for …. Let us pray")),
            "{petitions:?}"
        );
    }

    #[test]
    fn regular_service_keys() {
        let mut s = Service { date: Some("2026-11-08".into()), time: Some("10:30".into()), ..Default::default() };
        assert_eq!(regular_key(&s).as_deref(), Some("sunday 10:30"));
        s.time = None;
        assert_eq!(regular_key(&s), None);
    }
}
