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

/// The title names in a group take where several groups share one place:
/// one, and more than one ("our Bishop", "our Bishops").
pub type Title = Option<(&'static str, &'static str)>;

/// The prayer-list groups: key, label, and [`Title`].
pub const GROUPS: [(&str, &str, Title); 9] = [
    ("presiding_bishop", "Our Presiding Bishop", Some(("our Presiding Bishop", "our Presiding Bishops"))),
    ("bishop", "Our Bishop(s)", Some(("our Bishop", "our Bishops"))),
    ("clergy", "Clergy", None),
    ("leaders", "Those in authority", None),
    ("community", "This community", None),
    ("sick", "The sick and those in need", None),
    ("departed", "The departed", None),
    ("thanksgivings", "Thanksgivings", None),
    ("saints", "Saints remembered", None),
];

/// Whether `group` is one of [`GROUPS`].
pub fn is_group(group: &str) -> bool {
    GROUPS.iter().any(|(k, ..)| *k == group)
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
    /// When it was put on the list (or kept again), `YYYY-MM-DD`.
    pub added: String,
    /// Who put it on the list.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub added_by: String,
}

impl ListedName {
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
}

impl ListSettings {
    /// The usual settings (not written to `parish.json`).
    pub fn is_default(&self) -> bool {
        *self == ListSettings::default()
    }

    /// The weeks after which a name in `group` is dropped, if it is.
    pub fn drop_after(&self, group: &str) -> Option<u32> {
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
                out.entry(n.group.clone()).or_default().push(n.name.trim().to_string());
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
    let names: Vec<&str> = names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()).collect();
    let semi = names.iter().any(|n| n.contains(','));
    match names.as_slice() {
        [] => String::new(),
        [one] => one.to_string(),
        [a, b] if !semi => format!("{a} and {b}"),
        [rest @ .., last] => {
            let sep = if semi { "; " } else { ", " };
            format!("{}{sep}and {last}", rest.join(sep))
        }
    }
}

/// The names that go in `place`, read aloud; empty when there are none.
pub fn names_for(place: &NamePlace, names: &Names) -> String {
    let groups: Vec<(&String, &Vec<String>)> = place
        .groups
        .iter()
        .filter_map(|g| names.get(g).map(|n| (g, n)))
        .filter(|(_, n)| n.iter().any(|n| !n.trim().is_empty()))
        .collect();
    if place.groups.len() == 1 {
        return groups.first().map(|(_, n)| join_names(n)).unwrap_or_default();
    }
    // Several groups share the place: each group's names with its title.
    let mut items = Vec::new();
    for (g, n) in groups {
        let title = GROUPS.iter().find(|(k, ..)| *k == g.as_str()).and_then(|(.., t)| *t);
        let n: Vec<String> = n.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        match title {
            Some((one, many)) => items.push(format!("{}, {}", join_names(&n), if n.len() > 1 { many } else { one })),
            None => items.extend(n),
        }
    }
    join_names(&items)
}

/// `doc` with `names` in its places for names. A place with no names keeps
/// the Prayer Book's wording exactly. The result has no places left in it.
pub fn weave(doc: &LiturgyDocument, names: &Names) -> LiturgyDocument {
    let mut out = doc.clone();
    for block in &mut out.blocks {
        if let Block::Paragraph { lines, .. } = block {
            for line in lines.iter_mut() {
                *line = weave_line(line, names);
            }
        }
    }
    out
}

fn weave_line(line: &Line, names: &Names) -> Line {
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
                match names_for(p, names) {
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
    GROUPS.iter().map(|(k, ..)| *k).filter(|k| used.iter().any(|u| u == k)).collect()
}

/// Whether `doc` has any place for names.
pub fn has_places(doc: &LiturgyDocument) -> bool {
    !places(doc).is_empty()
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
        for name in split_names(text) {
            let (group, name) = match group {
                "bishop" => bishop_of(&name),
                _ => (group, name),
            };
            out.push(ListedName { group: group.into(), name, added: added.into(), added_by: added_by.into() });
        }
    }
    Ok(out)
}

/// "Michael, our Presiding Bishop" → the Presiding Bishop, "Michael".
fn bishop_of(item: &str) -> (&'static str, String) {
    let first = || item.split(',').next().unwrap_or(item).trim().to_string();
    let lower = item.to_lowercase();
    if lower.contains("presiding bishop") {
        ("presiding_bishop", first())
    } else if lower.contains("our bishop") {
        ("bishop", first())
    } else {
        ("bishop", item.trim().to_string())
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
        let n = names(&[("presiding_bishop", &["Sean"]), ("bishop", &["Douglas"]), ("clergy", &["Fr. Thomas"])]);
        assert_eq!(
            text(&weave(&d, &n)),
            "We pray for all bishops, priests, and deacons, especially Sean, our Presiding Bishop; Douglas, our Bishop; and Fr. Thomas;"
        );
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
        let n = ListedName {
            group: "sick".into(),
            name: "Mary".into(),
            added: "2026-11-01".into(),
            added_by: String::new(),
        };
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
            added_by: String::new(),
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
        let got: Vec<(String, String)> =
            from_weaver(json, "2026-12-04", "").unwrap().into_iter().map(|n| (n.group, n.name)).collect();
        let want = |g: &str, n: &str| (g.to_string(), n.to_string());
        assert!(got.contains(&want("presiding_bishop", "Michael")));
        assert!(got.contains(&want("bishop", "Douglas")));
        assert!(got.contains(&want("bishop", "Justin, Archbishop of Canterbury")));
        assert!(got.contains(&want("clergy", "Fr. Thomas, Rector")));
        assert_eq!(got.iter().filter(|(g, _)| g == "sick").count(), 4);
        assert!(got.contains(&want("departed", "Susan Vance")));
        assert!(got.iter().all(|(_, n)| !n.starts_with("all")));
        assert!(from_weaver("{}", "2026-12-04", "").is_err());
    }
}
