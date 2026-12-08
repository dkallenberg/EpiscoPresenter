//! Names in the Prayers of the People: the parish prayer list, and weaving
//! its names into a prayer's places for names.
//!
//! A prayer marks each place for names in its text as
//! `{{groups:with names|without}}` (see `docs/ewm-format.md`): `groups` are
//! the prayer-list groups whose names go there, `with names` the words used
//! when there are some (`N.` stands for the names), and `without` the Prayer
//! Book's own wording, used, exactly as it is, when there are none.
//!
//! ```text
//! [Leader] I ask your prayers for the departed {{departed:especially N.|[especially *N.*]}}. Pray for those who have died.
//! [Leader] We pray for all bishops, priests, and deacons{{presiding_bishop+bishop+clergy:, especially N.|}};
//! ```

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::calendar::Date;
use crate::document::{Block, Line, LiturgyDocument, NamePlace, Span};

/// A prayer-list group: its key, its label, whether its names change week
/// to week, and the title its names are read with when they have none of
/// their own ("our Presiding Bishop").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Group {
    pub key: &'static str,
    pub label: &'static str,
    /// The sick, the departed and thanksgivings: checked each week,
    /// with weeks on the list, and dropped after a number of weeks if the
    /// parish says so. The others change only after years.
    pub weekly: bool,
    /// The usual title, read after the name ("Michael, our Presiding
    /// Bishop"); a name may have its own ("Mtr. Sarah, Assistant Priest").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<&'static str>,
    /// Its names can have a title (not the weekly groups, the town or the saints).
    pub titled: bool,
}

const fn group(key: &'static str, label: &'static str, weekly: bool, title: Option<&'static str>) -> Group {
    Group { key, label, weekly, title, titled: !weekly }
}

/// The prayer-list groups, in the order they are listed.
pub const GROUPS: [Group; 10] = [
    group("sick", "The sick and those in need", true, None),
    group("departed", "The departed", true, None),
    group("thanksgivings", "Thanksgivings", true, None),
    group("archbishop", "Archbishop", false, Some("Archbishop of Canterbury")),
    group("presiding_bishop", "Our Presiding Bishop", false, Some("our Presiding Bishop")),
    group("bishop", "Our Bishop(s)", false, Some("our Bishop")),
    group("clergy", "Clergy", false, None),
    group("leaders", "Those in authority", false, None),
    // The town or city's name: "For Riverton, for every city and community".
    Group { titled: false, ..group("community", "Our town or city", false, None) },
    // The parish's saints (a patron, the saint of the day): "In the
    // communion of Thomas and of all the saints".
    Group { titled: false, ..group("saints", "Saints remembered", false, None) },
];

/// The group `key`, if there is one.
pub fn group_of(key: &str) -> Option<&'static Group> {
    GROUPS.iter().find(|g| g.key == key)
}

/// Whether names in `key` change week to week (see [`Group::weekly`]).
pub fn is_weekly(key: &str) -> bool {
    group_of(key).is_some_and(|g| g.weekly)
}

/// Whether `group` is a bishop's (the Archbishop, the Presiding Bishop,
/// our Bishop): their titles are read as the parish chooses
/// ([`TitleStyle`]).
pub fn is_bishop(group: &str) -> bool {
    matches!(group, "archbishop" | "presiding_bishop" | "bishop")
}

/// How bishops' titles are read (a parish setting). Clergy and others
/// always read name, then title: "Fr. Thomas, Rector".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitleStyle {
    /// "Douglas, our Bishop".
    #[default]
    NameCommaTitle,
    /// "Douglas our Bishop".
    NameTitle,
    /// "our Bishop Douglas".
    TitleName,
}

/// How several names are joined (a parish setting).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Joining {
    /// "Mary, Robert, and David".
    #[default]
    Commas,
    /// "Mary, Robert and David".
    NoSerialComma,
    /// "Mary; Robert; David".
    Semicolons,
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// Whether `group` is one of [`GROUPS`].
pub fn is_group(group: &str) -> bool {
    group_of(group).is_some()
}

/// The names for a service, by group (`"sick" → ["Mary", "Robert"]`).
pub type Names = BTreeMap<String, Vec<String>>;

/// A service's names (`[prayer_names]` in its plan): those read in its
/// Prayers of the People, and whether the list was checked for it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ServiceNames {
    /// The list was checked for this service (To do asks until it is).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub checked: bool,
    /// Who checked it, and when (`YYYY-MM-DD`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub checked_by: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub checked_on: String,
    pub names: Names,
}

/// The key of a regular service in [`PrayerList::by_service`]: its day and
/// time, "sunday 08:00".
pub fn service_key(day: crate::regular::Weekday, time: &str) -> String {
    let day = serde_json::to_value(day).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
    format!("{day} {}", time.trim())
}

/// The parish prayer list (`prayer-list.json` in the library folder).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PrayerList {
    pub names: Vec<ListedName>,
    /// With a list for each regular service (see [`ListSettings`]): the
    /// names of each, by [`service_key`]. `names` is then the
    /// list for services that are not one of them.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub by_service: BTreeMap<String, Vec<ListedName>>,
}

/// A name on the prayer list.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ListedName {
    /// One of [`GROUPS`].
    pub group: String,
    /// As it is to be read: "Mary", "the Williams family", "Fr. Thomas".
    pub name: String,
    /// The bishops', clergy's and leaders' title, read after the name:
    /// "Rector", "Archbishop of Canterbury". Empty: the group's usual one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// When it was put on the list (or kept again), `YYYY-MM-DD`.
    pub added: String,
    /// Who put it on the list.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub added_by: String,
}

impl ListedName {
    /// The name as it is read: with its title for the groups that change
    /// only after years ("Michael, our Presiding Bishop").
    pub fn read_as(&self) -> String {
        self.read_with(TitleStyle::default())
    }

    /// [`read_as`](Self::read_as), with bishops' titles read as `style`
    /// says ("Douglas our Bishop", "our Bishop Douglas").
    pub fn read_with(&self, style: TitleStyle) -> String {
        let name = self.name.trim();
        let group = group_of(&self.group);
        if !group.is_some_and(|g| g.titled) {
            return name.to_string();
        }
        let title = Some(self.title.trim()).filter(|t| !t.is_empty()).or(group.and_then(|g| g.title));
        match title {
            Some(t) if is_bishop(&self.group) => match style {
                TitleStyle::NameCommaTitle => format!("{name}, {t}"),
                TitleStyle::NameTitle => format!("{name} {t}"),
                TitleStyle::TitleName => format!("{t} {name}"),
            },
            Some(t) => format!("{name}, {t}"),
            None => name.to_string(),
        }
    }

    /// Whole weeks on the list by `date` (0 in its first week, or before it
    /// was added).
    pub fn weeks_on(&self, date: Date) -> u32 {
        match self.added.parse::<Date>() {
            Ok(added) => (added.days_until(date).max(0) / 7) as u32,
            Err(_) => 0,
        }
    }

    /// "new this week", "1 week", "6 weeks".
    pub fn weeks_label(&self, date: Date) -> String {
        match self.weeks_on(date) {
            0 => "new this week".into(),
            1 => "1 week".into(),
            n => format!("{n} weeks"),
        }
    }
}

/// The parish's prayer-list settings (in `parish.json`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ListSettings {
    /// Drop a name after this many weeks on the list; `None`: keep names
    /// until they are removed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drop_after_weeks: Option<u32>,
    /// A group's own rule, in place of `drop_after_weeks`: weeks, or `None`
    /// to keep its names until removed. A group not here follows the parish.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub drop_after_by_group: BTreeMap<String, Option<u32>>,
    /// A list for each regular service, in place of one for the parish.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub list_per_service: bool,
    /// Leave the names of the sick out of the website bulletin.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sick_off_website: bool,
    /// How bishops' titles are read.
    #[serde(skip_serializing_if = "is_default")]
    pub titles: TitleStyle,
    /// How several names are joined.
    #[serde(skip_serializing_if = "is_default")]
    pub joining: Joining,
}

impl ListSettings {
    /// The usual settings (not written to `parish.json`).
    pub fn is_default(&self) -> bool {
        *self == ListSettings::default()
    }

    /// The weeks after which a name in `group` is dropped, if it is.
    pub fn drop_after(&self, group: &str) -> Option<u32> {
        if !is_weekly(group) {
            return None;
        }
        match self.drop_after_by_group.get(group) {
            Some(rule) => *rule,
            None => self.drop_after_weeks,
        }
    }

    /// Whether `name` has run its weeks by `date`.
    pub fn is_dropped(&self, name: &ListedName, date: Date) -> bool {
        self.drop_after(&name.group).is_some_and(|w| name.weeks_on(date) >= w)
    }

    /// Whether `name` is in its last week on the list by `date`.
    pub fn is_due(&self, name: &ListedName, date: Date) -> bool {
        self.drop_after(&name.group).is_some_and(|w| name.weeks_on(date) + 1 == w)
    }
}

impl PrayerList {
    /// The list for a regular service (`regular`), or the parish's.
    pub fn list_for(&self, settings: &ListSettings, regular: Option<&str>) -> &[ListedName] {
        match regular.filter(|_| settings.list_per_service).and_then(|r| self.by_service.get(r)) {
            Some(list) => list,
            None => &self.names,
        }
    }

    /// The names for a service on `date`, by group: those on the list that
    /// have not run their weeks by then.
    pub fn names_on(&self, settings: &ListSettings, regular: Option<&str>, date: Date) -> Names {
        let mut out = Names::new();
        for n in self.list_for(settings, regular) {
            if !n.name.trim().is_empty() && !settings.is_dropped(n, date) {
                out.entry(n.group.clone()).or_default().push(n.read_with(settings.titles));
            }
        }
        out
    }

    /// Takes off every name that has run its weeks by `today`. Returns
    /// whether any was.
    pub fn drop_expired(&mut self, settings: &ListSettings, today: Date) -> bool {
        let before = self.names.len() + self.by_service.values().map(Vec::len).sum::<usize>();
        self.names.retain(|n| !settings.is_dropped(n, today));
        for list in self.by_service.values_mut() {
            list.retain(|n| !settings.is_dropped(n, today));
        }
        before != self.names.len() + self.by_service.values().map(Vec::len).sum::<usize>()
    }
}

/// Names read aloud: "Mary", "Mary and Robert", "Mary, Robert, and David".
/// Names with commas in them ("Sean, our Presiding Bishop") are kept apart
/// with semicolons.
pub fn join_names(names: &[String]) -> String {
    join_names_with(names, Joining::default())
}

/// [`join_names`], joined as `joining` says.
pub fn join_names_with(names: &[String], joining: Joining) -> String {
    let names: Vec<&str> = names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()).collect();
    if joining == Joining::Semicolons {
        return names.join("; ");
    }
    let semi = names.iter().any(|n| n.contains(','));
    match names.as_slice() {
        [] => String::new(),
        [one] => one.to_string(),
        [a, b] if !semi => format!("{a} and {b}"),
        [rest @ .., last] => {
            let sep = if semi { "; " } else { ", " };
            let before_and = if joining == Joining::NoSerialComma { " " } else { sep };
            format!("{}{before_and}and {last}", rest.join(sep))
        }
    }
}

/// The names that go in `place`, read aloud, its groups' together in
/// order; empty when there are none.
pub fn names_for(place: &NamePlace, names: &Names) -> String {
    names_joined(place, names, Joining::default())
}

fn names_joined(place: &NamePlace, names: &Names, joining: Joining) -> String {
    let all: Vec<String> = place.groups.iter().filter_map(|g| names.get(g)).flatten().cloned().collect();
    join_names_with(&all, joining)
}

/// `doc` with `names` in its places for names. A place with no names keeps
/// the Prayer Book's wording exactly. The result has no places left in it.
pub fn weave(doc: &LiturgyDocument, names: &Names) -> LiturgyDocument {
    weave_joined(doc, names, Joining::default())
}

/// [`weave`], with several names joined as `joining` says.
pub fn weave_joined(doc: &LiturgyDocument, names: &Names, joining: Joining) -> LiturgyDocument {
    let mut out = doc.clone();
    for block in &mut out.blocks {
        if let Block::Paragraph { lines, .. } = block {
            for line in lines.iter_mut() {
                *line = weave_line(line, names, joining);
            }
        }
    }
    out
}

/// `line` with `names` read into its places (see [`weave`]).
pub fn weave_line(line: &Line, names: &Names, joining: Joining) -> Line {
    // Each span, and whether it touches a place (where the text the place
    // split is joined again, as the line reads without it).
    let mut out: Vec<(Span, bool)> = Vec::new();
    let mut i = 0;
    while i < line.len() {
        let place = line[i].place.as_deref();
        let n = line[i..].iter().take_while(|s| s.place.as_deref() == place).count();
        let run = &line[i..i + n];
        match place {
            None => out.extend(run.iter().map(|s| (s.clone(), false))),
            Some(p) => {
                // The text before the place joins what comes after it
                // (an indent stays apart).
                if let Some((before, touches)) = out.last_mut() {
                    *touches |= !before.text.chars().all(|c| c == crate::document::INDENT);
                }
                match names_joined(p, names, joining) {
                    woven if woven.is_empty() => {
                        out.extend(run.iter().map(|s| (Span { place: None, ..s.clone() }, true)))
                    }
                    woven => out.push((
                        Span {
                            text: p.with.replace("N.", &woven),
                            bold: run.first().is_some_and(|s| s.bold),
                            ..Default::default()
                        },
                        true,
                    )),
                }
            }
        }
        i += n;
    }
    let mut merged: Vec<(Span, bool)> = Vec::with_capacity(out.len());
    for (span, touches) in out.into_iter().filter(|(s, _)| !s.text.is_empty()) {
        match merged.last_mut() {
            Some((last, last_touches))
                if (touches || *last_touches)
                    && !last.text.chars().all(|c| c == crate::document::INDENT)
                    && last.bold == span.bold
                    && last.italic == span.italic =>
            {
                last.text.push_str(&span.text);
                *last_touches = touches;
            }
            _ => merged.push((span, touches)),
        }
    }
    merged.into_iter().map(|(s, _)| s).collect()
}

/// The places for names in `doc`, in order, each once.
pub fn places(doc: &LiturgyDocument) -> Vec<NamePlace> {
    let mut out: Vec<NamePlace> = Vec::new();
    for block in &doc.blocks {
        if let Block::Paragraph { lines, .. } = block {
            for span in lines.iter().flatten() {
                if let Some(p) = span.place.as_deref() {
                    if !out.contains(p) {
                        out.push(p.clone());
                    }
                }
            }
        }
    }
    out
}

/// The prayer-list groups `doc` has places for, in [`GROUPS`] order.
pub fn groups_in(doc: &LiturgyDocument) -> Vec<&'static str> {
    let used: Vec<String> = places(doc).into_iter().flat_map(|p| p.groups).collect();
    GROUPS.iter().map(|g| g.key).filter(|k| used.iter().any(|u| u == k)).collect()
}

/// Whether `doc` has any place for names.
pub fn has_places(doc: &LiturgyDocument) -> bool {
    !places(doc).is_empty()
}

// ---- markers ---------------------------------------------------------------

/// The markers a parish types where names go, and the groups each reads:
/// `{Bishops}` is the Archbishop, the Presiding Bishop and our Bishop(s),
/// those of them on the list.
pub const MARKERS: [(&str, &[&str]); 8] = [
    ("Bishops", &["archbishop", "presiding_bishop", "bishop"]),
    ("Clergy", &["clergy"]),
    ("Leaders", &["leaders"]),
    ("City", &["community"]),
    ("Sick", &["sick"]),
    ("Departed", &["departed"]),
    ("Thanksgivings", &["thanksgivings"]),
    ("Saints", &["saints"]),
];

/// The groups `{name}` reads (any letter case), if it is a marker.
fn marker_groups(name: &str) -> Option<&'static [&'static str]> {
    MARKERS.iter().find(|(m, _)| m.eq_ignore_ascii_case(name.trim())).map(|(_, g)| *g)
}

/// The markers in `text`, as (start, end, groups), by byte offset.
fn find_markers(text: &str) -> Vec<(usize, usize, &'static [&'static str])> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(open) = text[from..].find('{').map(|i| from + i) {
        let Some(close) = text[open..].find('}').map(|i| open + i) else { break };
        match marker_groups(&text[open + 1..close]) {
            Some(groups) => {
                out.push((open, close + 1, groups));
                from = close + 1;
            }
            None => from = open + 1,
        }
    }
    out
}

/// Whether `between` only joins two markers into one list: spaces, commas,
/// semicolons and "and" ("{Bishops} and {Clergy}").
fn joins_markers(between: &str) -> bool {
    between.split(|c: char| c.is_whitespace() || c == ',' || c == ';').all(|w| w.is_empty() || w == "and")
}

/// A place a line's markers make: the byte range it covers in the line's
/// text, its groups, and the words read with names (`N.` for them; empty
/// for a bare marker, read as `N.` when there are none).
struct MarkedPlace {
    from: usize,
    to: usize,
    groups: Vec<String>,
    with: String,
    bracketed: bool,
}

fn marked_places(text: &str) -> Vec<MarkedPlace> {
    let found = find_markers(text);
    // Markers next to each other are one list.
    let mut runs: Vec<(usize, usize, Vec<String>)> = Vec::new();
    for (from, to, groups) in found {
        let groups = groups.iter().map(|g| g.to_string());
        match runs.last_mut() {
            Some(run) if joins_markers(&text[run.1..from]) => {
                run.1 = to;
                run.2.extend(groups);
            }
            _ => runs.push((from, to, groups.collect())),
        }
    }
    let mut out: Vec<MarkedPlace> = Vec::new();
    for (i, (from, to, groups)) in runs.iter().enumerate() {
        // In square brackets: the bracket, left out when there are no names.
        let open = text[..*from].rfind('[').filter(|&o| !text[o..*from].contains(']'));
        let close = text[*to..].find(']').map(|c| to + c).filter(|&c| !text[*to..c].contains('['));
        let alone = |o: usize, c: usize| {
            runs.iter().enumerate().all(|(j, r)| j == i || r.1 <= o || r.0 > c) && out.last().is_none_or(|p| p.to <= o)
        };
        match (open, close) {
            (Some(o), Some(c)) if alone(o, c) => {
                let mut with = format!("{}N.{}", &text[o + 1..*from], &text[*to..c]);
                let mut to = c + 1;
                // Between two spaces ("of [{Saints} and of all the] saints"):
                // one goes with the bracket, so none is left doubled.
                if text[..o].ends_with(' ') && text[to..].starts_with(' ') {
                    with.push(' ');
                    to += 1;
                }
                out.push(MarkedPlace { from: o, to, groups: groups.clone(), with, bracketed: true })
            }
            _ => out.push(MarkedPlace {
                from: *from,
                to: *to,
                groups: groups.clone(),
                with: "N.".into(),
                bracketed: false,
            }),
        }
    }
    out
}

/// `doc` with the parish's markers made into places for names (see
/// [`MARKERS`]): `{Sick}` reads the names of the sick, or *N.* when there
/// are none; in square brackets, `[, especially {Sick}]`, the bracketed
/// words are read with the names and left out when there are none.
/// Markers next to each other (`{Bishops} and {Clergy}`) are read as one
/// list. A text without markers is returned as it is.
pub fn markers_to_places(doc: &LiturgyDocument) -> LiturgyDocument {
    let mut out = doc.clone();
    for block in &mut out.blocks {
        if let Block::Paragraph { lines, .. } = block {
            for line in lines.iter_mut() {
                if line.iter().any(|s| s.place.is_none() && s.text.contains('{')) {
                    *line = marked_line(line);
                }
            }
        }
    }
    out
}

fn marked_line(line: &Line) -> Line {
    let text: String = line.iter().map(|s| s.text.as_str()).collect();
    let places = marked_places(&text);
    if places.is_empty() || line.iter().any(|s| s.place.is_some()) {
        return line.clone();
    }
    let mut out: Line = Vec::new();
    let mut at = 0; // byte offset of the span's start
    let mut next = places.iter().peekable();
    for span in line {
        let (start, end) = (at, at + span.text.len());
        at = end;
        let mut pos = start;
        while pos < end {
            match next.peek() {
                Some(p) if p.from < end && p.to > pos => {
                    if p.from > pos {
                        out.push(Span {
                            text: span.text[pos - start..p.from - start].to_string(),
                            place: None,
                            ..span.clone()
                        });
                    }
                    if p.from >= pos {
                        // The place, once, where it starts.
                        let place = Some(Box::new(NamePlace { groups: p.groups.clone(), with: p.with.clone() }));
                        // A bare marker with no names reads N., as the Prayer
                        // Book prints it (N. before a full stop: "for N.").
                        let without = match p.bracketed {
                            true => String::new(),
                            false if text[p.to..].starts_with('.') => "N".into(),
                            false => "N.".into(),
                        };
                        out.push(Span {
                            text: without,
                            italic: !p.bracketed,
                            bold: span.bold,
                            place,
                        });
                    }
                    if p.to <= end {
                        pos = p.to;
                        next.next();
                    } else {
                        pos = end;
                    }
                }
                _ => {
                    out.push(Span { text: span.text[pos - start..].to_string(), place: None, ..span.clone() });
                    pos = end;
                }
            }
        }
    }
    out
}

/// The markers for `groups`: `{Bishops} and {Clergy}`.
fn markers_for(groups: &[String]) -> String {
    let mut names: Vec<&str> = Vec::new();
    for g in groups {
        if let Some((m, _)) = MARKERS.iter().find(|(_, gs)| gs.contains(&g.as_str())) {
            if !names.contains(m) {
                names.push(m);
            }
        }
    }
    names.iter().map(|m| format!("{{{m}}}")).collect::<Vec<_>>().join(" and ")
}

/// `doc` with its places for names written as markers, for a parish copy
/// edited as plain text: a place that is only names becomes its marker
/// (`{Bishops}`), one with words of its own those words in brackets
/// (`[, especially {Sick}]`), left out when there are no names.
pub fn places_to_markers(doc: &LiturgyDocument) -> LiturgyDocument {
    let mut out = doc.clone();
    for block in &mut out.blocks {
        if let Block::Paragraph { lines, .. } = block {
            for line in lines.iter_mut() {
                let mut new: Line = Vec::new();
                let mut i = 0;
                while i < line.len() {
                    let place = line[i].place.clone();
                    let n = line[i..].iter().take_while(|s| s.place == place).count();
                    match place {
                        None => new.extend(line[i..i + n].iter().cloned()),
                        Some(p) => {
                            let marked = p.with.replacen("N..", &format!("{}.", markers_for(&p.groups)), 1);
                            let marked = if marked == p.with {
                                p.with.replacen("N.", &markers_for(&p.groups), 1)
                            } else {
                                marked
                            };
                            // Words besides the names: in brackets, left out
                            // with no names.
                            let text =
                                if marked.trim() == markers_for(&p.groups) { marked } else { format!("[{marked}]") };
                            new.push(Span { text, bold: line[i].bold, ..Default::default() });
                        }
                    }
                    i += n;
                }
                *line = new;
            }
        }
    }
    out
}

/// Names from the Prayers of the People Weaver's JSON export
/// (`{"form": "form3", "data": {"bishops": "…", "sick": "…", …}}`), added
/// on `added`.
pub fn from_weaver(json: &str, added: &str, added_by: &str) -> Result<Vec<ListedName>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("not a Weaver file: {e}"))?;
    let data = v.get("data").and_then(|d| d.as_object()).ok_or("not a Weaver file: it has no prayer list")?;
    let fields = [
        ("bishops", "bishop"),
        ("clergy", "clergy"),
        ("leaders", "leaders"),
        ("sick", "sick"),
        ("departed", "departed"),
        ("thanksgivings", "thanksgivings"),
    ];
    let mut out = Vec::new();
    for (field, group) in fields {
        let Some(text) = data.get(field).and_then(|t| t.as_str()) else { continue };
        for item in split_names(text) {
            let group = if group == "bishop" { bishop_of(&item) } else { group };
            // The groups that change only after years keep a title apart:
            // "Fr. Thomas, Rector".
            let (name, title) = match item.split_once(',') {
                Some((n, t)) if !is_weekly(group) => (n.trim().to_string(), t.trim().to_string()),
                _ => (item.clone(), String::new()),
            };
            out.push(ListedName { group: group.into(), name, title, added: added.into(), added_by: added_by.into() });
        }
    }
    Ok(out)
}

/// Which bishop "Michael, our Presiding Bishop" is: the Presiding Bishop.
fn bishop_of(item: &str) -> &'static str {
    let lower = item.to_lowercase();
    if lower.contains("presiding bishop") {
        "presiding_bishop"
    } else if lower.contains("archbishop") || lower.contains("primate") {
        "archbishop"
    } else {
        "bishop"
    }
}

/// A list as typed ("Mary, Robert, and David"; "Joe, President; and
/// Eric, Governor") split into names. "and all …" endings are left out.
pub fn split_names(text: &str) -> Vec<String> {
    let parts: Vec<&str> = if text.contains(';') {
        text.split(';').collect()
    } else {
        // "and" alone is left joined: "John and Clara" are one couple.
        text.split(',').collect()
    };
    parts
        .into_iter()
        .map(|p| {
            let p = p.trim();
            p.strip_prefix("and ").unwrap_or(p).trim().trim_end_matches('.').trim().to_string()
        })
        .filter(|p| !p.is_empty() && !p.starts_with("all ") && p != "all")
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ewm;

    fn names(pairs: &[(&str, &[&str])]) -> Names {
        pairs.iter().map(|(g, n)| (g.to_string(), n.iter().map(|s| s.to_string()).collect())).collect()
    }

    fn doc(body: &str) -> LiturgyDocument {
        ewm::parse(&format!("---\ntitle: T\n---\n{body}\n")).unwrap().document
    }

    fn text(doc: &LiturgyDocument) -> String {
        doc.blocks.iter().map(|b| b.plain_text()).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn names_are_read_as_the_parish_chooses() {
        let n = |group: &str, name: &str, title: &str| ListedName {
            group: group.into(),
            name: name.into(),
            title: title.into(),
            ..Default::default()
        };
        let douglas = n("bishop", "Douglas", "");
        assert_eq!(douglas.read_with(TitleStyle::NameCommaTitle), "Douglas, our Bishop");
        assert_eq!(douglas.read_with(TitleStyle::NameTitle), "Douglas our Bishop");
        assert_eq!(douglas.read_with(TitleStyle::TitleName), "our Bishop Douglas");
        // Clergy always read name, then title.
        assert_eq!(n("clergy", "Fr. Thomas", "Rector").read_with(TitleStyle::TitleName), "Fr. Thomas, Rector");
        // Semicolons only while a name has a comma in it.
        let j = |n: &[&str], how| join_names_with(&n.iter().map(|s| s.to_string()).collect::<Vec<_>>(), how);
        assert_eq!(j(&["Mary", "Robert", "David"], Joining::Commas), "Mary, Robert, and David");
        assert_eq!(j(&["Mary", "Robert", "David"], Joining::NoSerialComma), "Mary, Robert and David");
        assert_eq!(j(&["Mary", "Robert", "David"], Joining::Semicolons), "Mary; Robert; David");
        assert_eq!(j(&["Mary", "Robert"], Joining::NoSerialComma), "Mary and Robert");
        assert_eq!(
            j(&["Michael our Presiding Bishop", "Douglas our Bishop"], Joining::Commas),
            "Michael our Presiding Bishop and Douglas our Bishop"
        );
        assert_eq!(j(&["A, x", "B, y", "C, z"], Joining::NoSerialComma), "A, x; B, y and C, z");
        // The parish's settings reach the names a service reads.
        let list = PrayerList { names: vec![douglas.clone()], ..Default::default() };
        let settings = ListSettings { titles: TitleStyle::TitleName, ..Default::default() };
        assert_eq!(list.names_on(&settings, None, Date::new(2026, 12, 6))["bishop"], ["our Bishop Douglas"]);
        // And are written to parish.json only when chosen.
        assert!(ListSettings::default().is_default());
        assert_eq!(serde_json::to_string(&ListSettings::default()).unwrap(), "{}");
        let json = serde_json::to_string(&settings).unwrap();
        assert_eq!(json, r#"{"titles":"title_name"}"#);
        assert_eq!(serde_json::from_str::<ListSettings>(&json).unwrap(), settings);
    }

    #[test]
    fn joins_names_as_read_aloud() {
        let j = |n: &[&str]| join_names(&n.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(j(&[]), "");
        assert_eq!(j(&["Mary"]), "Mary");
        assert_eq!(j(&["Mary", "Robert"]), "Mary and Robert");
        assert_eq!(j(&["Mary", "Robert", "the Williams family"]), "Mary, Robert, and the Williams family");
        assert_eq!(j(&["Joe, President", "Eric, Governor"]), "Joe, President; and Eric, Governor");
    }

    #[test]
    fn weaves_names_and_keeps_the_prayer_book_where_there_are_none() {
        let d = doc("[Leader] I ask your prayers for the departed {{departed:especially N.|[especially *N.*]}}. Pray.");
        let with = weave(&d, &names(&[("departed", &["James", "Susan"])]));
        assert_eq!(text(&with), "I ask your prayers for the departed especially James and Susan. Pray.");
        let without = weave(&d, &Names::new());
        assert_eq!(without, doc("[Leader] I ask your prayers for the departed [especially *N.*]. Pray."));
        assert!(!has_places(&with) && !has_places(&without));
    }

    #[test]
    fn a_place_added_to_the_prayer_book_adds_nothing_when_empty() {
        let d = doc("[Leader] We pray for all bishops, priests, and deacons{{presiding_bishop+bishop+clergy:, especially N.|}};");
        assert_eq!(weave(&d, &Names::new()), doc("[Leader] We pray for all bishops, priests, and deacons;"));
        // A service's names are as read, titles and all (ListedName::read_as).
        let n = names(&[
            ("presiding_bishop", &["Sean, our Presiding Bishop"]),
            ("bishop", &["Douglas, our Bishop"]),
            ("clergy", &["Fr. Thomas, Rector"]),
        ]);
        assert_eq!(
            text(&weave(&d, &n)),
            "We pray for all bishops, priests, and deacons, especially Sean, our Presiding Bishop; Douglas, our Bishop; and Fr. Thomas, Rector;"
        );
    }

    #[test]
    fn standing_names_are_read_with_their_titles() {
        let n = |group: &str, name: &str, title: &str| ListedName {
            group: group.into(),
            name: name.into(),
            title: title.into(),
            ..Default::default()
        };
        assert_eq!(n("presiding_bishop", "Michael", "").read_as(), "Michael, our Presiding Bishop");
        assert_eq!(n("bishop", "Mary", "our Bishop Suffragan").read_as(), "Mary, our Bishop Suffragan");
        assert_eq!(n("clergy", "Fr. Thomas", "Rector").read_as(), "Fr. Thomas, Rector");
        assert_eq!(n("clergy", "Deacon John", "").read_as(), "Deacon John");
        assert_eq!(n("sick", "Mary", "ignored").read_as(), "Mary", "weekly names have no title");
        // Names that change only after years are never dropped.
        let s = ListSettings { drop_after_weeks: Some(4), ..Default::default() };
        let old = ListedName { added: "2020-01-05".into(), ..n("bishop", "Douglas", "") };
        assert!(!s.is_dropped(&old, "2026-12-06".parse().unwrap()));
        // Saints remembered and the town change rarely too, read without a title.
        assert!(!is_weekly("saints") && !is_weekly("community"));
        assert_eq!(n("saints", "Thomas", "ignored").read_as(), "Thomas");
        assert_eq!(n("community", "Riverton", "ignored").read_as(), "Riverton");
        let saint = ListedName { added: "2020-01-05".into(), ..n("saints", "Thomas", "") };
        assert!(!s.is_dropped(&saint, "2026-12-06".parse().unwrap()));
    }

    #[test]
    fn the_peoples_bold_stays_bold() {
        // Formatting does not run across a place: each side is marked.
        let d = doc("[People] **For **{{sick:N.|***N.***}}**, we pray.**");
        let w = weave(&d, &names(&[("sick", &["Mary"])]));
        let Block::Paragraph { lines, .. } = &w.blocks[0] else { panic!() };
        assert_eq!(lines[0], vec![Span::bold("For Mary, we pray.")]);
    }

    #[test]
    fn places_round_trip_through_the_file() {
        let src = "---\ntitle: T\n---\n\n[Leader] For {{presiding_bishop:N.|*N.*}} our Presiding Bishop, and deacons{{clergy:, especially N.|}};\n";
        let d = ewm::parse(src).unwrap().document;
        assert_eq!(ewm::to_string(&d), src);
        assert_eq!(groups_in(&d), vec!["presiding_bishop", "clergy"]);
    }

    #[test]
    fn weeks_on_the_list_and_dropping() {
        let n =
            ListedName { group: "sick".into(), name: "Mary".into(), added: "2026-11-01".into(), ..Default::default() };
        let on = |d: &str| d.parse::<Date>().unwrap();
        assert_eq!(n.weeks_label(on("2026-11-07")), "new this week");
        assert_eq!(n.weeks_label(on("2026-11-08")), "1 week");
        assert_eq!(n.weeks_on(on("2026-11-29")), 4);
        let mut s = ListSettings::default();
        assert!(!s.is_dropped(&n, on("2030-01-01")), "kept until removed by default");
        s.drop_after_weeks = Some(4);
        assert!(!s.is_dropped(&n, on("2026-11-22")) && s.is_due(&n, on("2026-11-22")));
        assert!(s.is_dropped(&n, on("2026-11-29")));
        s.drop_after_by_group.insert("sick".into(), None);
        assert!(!s.is_dropped(&n, on("2026-11-29")), "the group's own rule wins");
        let mut list = PrayerList { names: vec![n.clone()], ..Default::default() };
        s.drop_after_by_group.clear();
        assert!(list.names_on(&s, None, on("2026-11-29")).is_empty());
        assert_eq!(list.names_on(&s, None, on("2026-11-22"))["sick"], vec!["Mary"]);
        assert!(list.drop_expired(&s, on("2026-11-29")) && list.names.is_empty());
    }

    #[test]
    fn one_list_or_one_for_each_service() {
        let name = |n: &str| ListedName {
            group: "sick".into(),
            name: n.into(),
            added: "2026-11-01".into(),
            ..Default::default()
        };
        let list =
            PrayerList { names: vec![name("Mary")], by_service: [("10:30".to_string(), vec![name("Ann")])].into() };
        let date = "2026-11-08".parse().unwrap();
        let mut s = ListSettings::default();
        assert_eq!(list.names_on(&s, Some("10:30"), date)["sick"], vec!["Mary"]);
        s.list_per_service = true;
        assert_eq!(list.names_on(&s, Some("10:30"), date)["sick"], vec!["Ann"]);
        assert_eq!(list.names_on(&s, Some("08:00"), date)["sick"], vec!["Mary"]);
    }

    #[test]
    fn reads_a_weaver_export() {
        let json = r#"{"version":"1.0","form":"form3","data":{
            "bishops":"Justin, Archbishop of Canterbury; Michael, our Presiding Bishop; and Douglas, our Bishop",
            "clergy":"Fr. Thomas, Rector; and Mtr. Sarah, Assistant Priest",
            "sick":"Mary, Robert, David, Elizabeth, and all suffering from illness",
            "departed":"James Miller, Susan Vance, and all the faithful departed",
            "thanksgivings":"the birth of Lucas, and the wedding anniversary of John and Clara"}}"#;
        let names = from_weaver(json, "2026-12-04", "").unwrap();
        let got: Vec<(String, String)> = names.iter().map(|n| (n.group.clone(), n.read_as())).collect();
        let want = |g: &str, n: &str| (g.to_string(), n.to_string());
        assert!(got.contains(&want("archbishop", "Justin, Archbishop of Canterbury")));
        assert!(got.contains(&want("presiding_bishop", "Michael, our Presiding Bishop")));
        assert!(got.contains(&want("bishop", "Douglas, our Bishop")));
        assert!(got.contains(&want("clergy", "Fr. Thomas, Rector")));
        assert!(names.iter().any(|n| n.name == "Mtr. Sarah" && n.title == "Assistant Priest"));
        assert_eq!(got.iter().filter(|(g, _)| g == "sick").count(), 4);
        assert!(got.contains(&want("departed", "Susan Vance")));
        assert!(got.iter().all(|(_, n)| !n.starts_with("all")));
        assert!(from_weaver("{}", "2026-12-04", "").is_err());
    }
}
