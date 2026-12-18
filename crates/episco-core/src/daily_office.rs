//! Morning and Evening Prayer: the psalms, lessons and canticles for a date
//! from the Daily Office Lectionary of the 1979 Prayer Book (pp. 934-1001,
//! `library/lectionary/daily-office.txt`), with the Collect of the Day.
//!
//! The lectionary has two years (Year One begins on the First Sunday of
//! Advent before an odd-numbered year) and three readings a day. As the
//! Prayer Book suggests (p. 934) when both Offices are read with two
//! lessons each: in Year One the Old Testament and the Epistle are read in
//! the morning and the Gospel in the evening, in Year Two the Old Testament
//! and the Gospel in the morning and the Epistle in the evening, and the
//! evening's first lesson is the Old Testament reading of the other year.
//! Holy days, their eves, and Holy Week and Easter Day appoint their own.
//! The canticles after the lessons follow the Prayer Book's table of
//! suggested canticles (pp. 144-145).

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::bcp::{self, Rite};
use crate::calendar::{advent_sunday, easter, liturgical_day, Date};
use crate::document::{Block, LiturgyDocument, Span};
use crate::lectionary;
use crate::propers::{self, ProperItem, ProperKind};
use crate::role::Role;
use crate::season::Season;

const SRC: &str = include_str!("../../../library/lectionary/daily-office.txt");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Office {
    Morning,
    Evening,
}

impl Office {
    pub fn label(self) -> &'static str {
        match self {
            Office::Morning => "Morning Prayer",
            Office::Evening => "Evening Prayer",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub citation: String,
    pub alternatives: Vec<String>,
    /// For one office only ("(morning)", "(evening)").
    pub office: Option<Office>,
}

/// One day of the lectionary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Day {
    /// 1 or 2; 0 for the holy days (both years).
    pub year: u8,
    /// "1 Advent", "Christmas", "Proper 12", "Holy Days".
    pub week: String,
    /// "Sunday", "Dec. 29", "Eve of Holy Name", "Saint Andrew (November 30)".
    pub name: String,
    pub morning: Vec<String>,
    pub evening: Vec<String>,
    pub readings: Vec<Reading>,
}

impl Day {
    fn psalms(&self, office: Office) -> &[String] {
        match office {
            Office::Morning => &self.morning,
            Office::Evening => &self.evening,
        }
    }

    /// The fixed date of a holy day ("Saint Andrew (November 30)").
    fn date(&self) -> Option<(u32, u32)> {
        let open = self.name.find('(')?;
        let inner = self.name[open + 1..].trim_end_matches(')');
        let (month, day) = inner.split_once(' ')?;
        let m = MONTHS.iter().position(|x| *x == month)? as u32 + 1;
        Some((m, day.trim().parse().ok()?))
    }

    fn is_eve(&self) -> bool {
        self.name.starts_with("Eve of") || self.name == "Christmas Eve"
    }

    /// The name without its date: "Saint Andrew".
    pub fn title(&self) -> &str {
        self.name.split(" (").next().unwrap_or(&self.name)
    }
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// "113, 114 or 118" → ["Psalm 113", "Psalm 114"]: the first choice, each
/// psalm on its own (bracketed psalms, which may be left out, are kept).
fn psalm_list(field: &str) -> Vec<String> {
    let field = field.trim();
    if field == "-" || field.is_empty() {
        return Vec::new();
    }
    let first = field.split(" or ").next().unwrap_or(field);
    first
        .split(", ")
        .map(|p| p.trim().trim_start_matches('[').trim_end_matches(']').trim())
        .filter(|p| !p.is_empty())
        .map(|p| format!("Psalm {p}"))
        .collect()
}

fn reading(field: &str) -> Reading {
    let mut s = field.trim().to_string();
    let mut office = None;
    for (tag, o) in [(" (morning)", Office::Morning), (" (evening)", Office::Evening)] {
        if let Some(rest) = s.strip_suffix(tag) {
            office = Some(o);
            s = rest.to_string();
        }
    }
    let (citation, alternatives) = match s.find(" (or ") {
        Some(i) => {
            let alts = s[i + 5..].trim_end_matches(')').split("; or ").map(|a| a.trim().to_string()).collect();
            (s[..i].trim().to_string(), alts)
        }
        None => (s, Vec::new()),
    };
    Reading { citation, alternatives, office }
}

pub fn parse(src: &str) -> Vec<Day> {
    let mut out = Vec::new();
    let (mut year, mut week) = (0u8, String::new());
    for line in src.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(h) = line.strip_prefix('[') {
            let h = h.trim_end_matches(']');
            year = match h {
                "Year One" => 1,
                "Year Two" => 2,
                _ => 0,
            };
            week = if year == 0 { "Holy Days".into() } else { String::new() };
            continue;
        }
        if let Some(w) = line.strip_prefix("== ") {
            week = w.trim().to_string();
            continue;
        }
        let fields: Vec<&str> = line.split(" | ").collect();
        if fields.len() < 3 {
            continue;
        }
        out.push(Day {
            year,
            week: week.clone(),
            name: fields[0].trim().to_string(),
            morning: psalm_list(fields[1]),
            evening: psalm_list(fields[2]),
            readings: fields[3..].iter().filter(|f| !f.trim().is_empty()).map(|f| reading(f)).collect(),
        });
    }
    out
}

pub fn days() -> &'static Vec<Day> {
    static D: OnceLock<Vec<Day>> = OnceLock::new();
    D.get_or_init(|| parse(SRC))
}

/// 1 or 2: Year One begins on the First Sunday of Advent before an
/// odd-numbered year.
pub fn office_year(date: Date) -> u8 {
    let start = if date >= advent_sunday(date.year) { date.year } else { date.year - 1 };
    if (start + 1) % 2 == 1 {
        1
    } else {
        2
    }
}

fn find(year: u8, week: Option<&str>, name: &str) -> Option<&'static Day> {
    days().iter().find(|d| d.year == year && week.is_none_or(|w| d.week == w) && d.name == name)
}

fn holy_day_on(date: Date) -> Option<&'static Day> {
    days().iter().find(|d| d.year == 0 && !d.is_eve() && d.date() == Some((date.month, date.day))).or_else(|| {
        // Thanksgiving Day: the fourth Thursday in November.
        (date.month == 11 && date.weekday() == 4 && (22..=28).contains(&date.day))
            .then(|| days().iter().find(|d| d.year == 0 && d.name == "Thanksgiving Day"))
            .flatten()
    })
}

/// Whether a holy day on `date` is kept (BCP pp. 15-17): not in Holy Week
/// or Easter Week; on a Sunday only a feast of our Lord outside Advent,
/// Lent and Easter, or All Saints' Day.
fn holy_day_kept(date: Date, holy: &Day) -> bool {
    let to_easter = easter(date.year).days_until(date);
    if (-7..=7).contains(&to_easter) {
        return false;
    }
    if !date.is_sunday() {
        return true;
    }
    let season = liturgical_day(date).season;
    let t = holy.title();
    let lord = ["Presentation", "Transfiguration", "Holy Cross"].iter().any(|w| t.contains(w));
    t.starts_with("All Saints") || (lord && matches!(season, Season::Epiphany | Season::Pentecost))
}

/// The weekday's entry in the lectionary's weeks: (week, name).
fn week_and_day(date: Date) -> (String, String) {
    let wd = WEEKDAYS[date.weekday() as usize].to_string();
    let y = date.year;
    let (m, d) = (date.month, date.day);
    let sunday = date.is_sunday();
    let last_sunday = date.add_days(-i64::from(date.weekday()));
    let christmas_week = |name: &str| ("Christmas".to_string(), name.to_string());

    let advent = advent_sunday(y);
    if date >= advent && (m, d) < (12, 24) {
        let n = advent.days_until(last_sunday) / 7 + 1;
        return (format!("{n} Advent"), wd);
    }
    // Christmas and the Epiphany go by the date.
    if (m, d) == (12, 24) {
        return ("4 Advent".into(), if sunday { wd } else { "Dec. 24".into() });
    }
    if (m, d) == (12, 25) {
        return christmas_week("Christmas Day");
    }
    if (m, d) == (1, 1) {
        return christmas_week("Holy Name");
    }
    if m == 12 && d > 25 {
        return match (sunday, d) {
            (true, _) => christmas_week("First Sunday after Christmas"),
            (false, 26..=28) => christmas_week("Dec. 29"), // replaced by the holy day
            _ => christmas_week(&format!("Dec. {d}")),
        };
    }
    if m == 1 && d <= 5 {
        return if sunday {
            christmas_week("Second Sunday after Christmas")
        } else {
            christmas_week(&format!("Jan. {d}"))
        };
    }
    if (m, d) == (1, 6) {
        return ("Epiphany".into(), "Epiphany".into());
    }
    let first_epiphany = Date::new(y, 1, 7).next_sunday();
    if m == 1 && d <= 12 && date < first_epiphany {
        return ("Epiphany".into(), format!("Jan. {d}"));
    }

    let east = easter(y);
    let ash = east.add_days(-46);
    let to_easter = east.days_until(date);
    // The week before Lent: the Last Sunday after the Epiphany, Ash Wednesday
    // and the days after it.
    if date >= ash.add_days(-3) && date < ash.add_days(4) {
        let name = if date == ash { "Ash Wednesday".to_string() } else { wd };
        return ("Last Epiphany".into(), name);
    }
    if date >= first_epiphany && date < ash {
        let n = first_epiphany.days_until(last_sunday) / 7 + 1;
        return (format!("{n} Epiphany"), wd);
    }
    if date > ash && to_easter < -7 {
        let first_lent = ash.next_sunday();
        let n = first_lent.days_until(last_sunday) / 7 + 1;
        return (format!("{n} Lent"), wd);
    }
    if (-7..0).contains(&to_easter) {
        let name = match to_easter {
            -7 => "Palm Sunday".to_string(),
            -3 => "Maundy Thursday".into(),
            -2 => "Good Friday".into(),
            -1 => "Holy Saturday".into(),
            _ => wd,
        };
        return ("Holy Week".into(), name);
    }
    if (0..7).contains(&to_easter) {
        return ("Easter Week".into(), if to_easter == 0 { "Easter Day".into() } else { wd });
    }
    if (7..49).contains(&to_easter) {
        if to_easter == 39 {
            return ("6 Easter".into(), "Ascension Day".into());
        }
        let n = to_easter / 7 + 1;
        return (format!("{n} Easter"), wd);
    }
    if to_easter == 49 {
        return ("7 Easter".into(), "The Day of Pentecost".into());
    }
    if to_easter == 56 {
        return ("7 Easter".into(), "Trinity Sunday".into());
    }
    // The Season after Pentecost: the Proper of the week (the weekdays after
    // Pentecost and Trinity Sunday take the Proper nearest those Sundays).
    let p = liturgical_day(date).proper.unwrap_or(1).clamp(1, 29);
    (format!("Proper {p}"), wd)
}

/// The eve an Evening Prayer on `date` keeps, if any: of a holy day kept
/// tomorrow, or of the great feasts in the weeks' tables.
fn eve(date: Date, year: u8) -> Option<&'static Day> {
    let tomorrow = date.add_days(1);
    // The dated eves in the seasons (Christmas Eve, Holy Name, Epiphany,
    // 1 Epiphany, Ascension, Pentecost, Trinity Sunday).
    let east = easter(date.year);
    let seasonal = match (date.month, date.day) {
        (12, 24) => Some("Christmas Eve"),
        (12, 31) => Some("Eve of Holy Name"),
        (1, 5) => Some("Eve of Epiphany"),
        _ if tomorrow == Date::new(date.year, 1, 7).next_sunday() && date.month == 1 && date.day != 6 => {
            Some("Eve of 1 Epiphany")
        }
        _ => match east.days_until(tomorrow) {
            39 => Some("Eve of Ascension"),
            49 => Some("Eve of Pentecost"),
            56 => Some("Eve of Trinity Sunday"),
            _ => None,
        },
    };
    if let Some(name) = seasonal {
        return find(year, None, name);
    }
    // A holy day's eve (dated the day before), when the holy day is kept
    // tomorrow and today is neither a Sunday nor a holy day kept.
    let e = days().iter().find(|e| e.year == 0 && e.is_eve() && e.date() == Some((date.month, date.day)))?;
    holy_day_on(tomorrow).filter(|h| holy_day_kept(tomorrow, h))?;
    if date.is_sunday() || holy_day_on(date).is_some_and(|h| holy_day_kept(date, h)) {
        return None;
    }
    Some(e)
}

/// The psalms, lessons and canticles of one Office on one day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OfficePropers {
    pub date: String,
    pub office: Office,
    /// "Year One" or "Year Two".
    pub year: String,
    /// The lectionary entry used: "Week of 2 Advent: Tuesday",
    /// "Saint Andrew", "Eve of Holy Name".
    pub source: String,
    /// The day's name in the church year, or the holy day's.
    pub title: String,
    /// "Psalm 146", "Psalm 21:1-7(8-14)".
    pub psalms: Vec<String>,
    /// The lessons, each with its alternatives.
    pub lessons: Vec<(String, Vec<String>)>,
    /// The canticle after each lesson (Canticle numbers, contemporary).
    pub canticles: Vec<u32>,
    /// Whose Collect of the Day (the date's, or tomorrow's at an eve).
    pub collect_date: String,
    /// The holy day kept, whose collect is used (Thanksgiving Day).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holy_day: Option<String>,
}

/// Which lessons of `day` are read at `office` (see the module notes).
fn lessons(day: &Day, other: Option<&Day>, year: u8, office: Office) -> Vec<(String, Vec<String>)> {
    let pair = |r: &Reading| (r.citation.clone(), r.alternatives.clone());
    if day.is_eve() {
        return day.readings.iter().map(pair).collect();
    }
    let tagged = day.readings.iter().any(|r| r.office.is_some());
    let alt_ot = || other.and_then(|o| o.readings.iter().find(|r| r.office.is_none()).map(pair));
    if tagged {
        let mine: Vec<(String, Vec<String>)> = day
            .readings
            .iter()
            .filter(|r| match (r.office, office) {
                (Some(o), _) => o == office,
                // Untagged readings beside tagged ones belong to the morning.
                (None, Office::Morning) => true,
                (None, Office::Evening) => false,
            })
            .map(pair)
            .collect();
        if office == Office::Evening && mine.len() == 1 && day.year != 0 {
            return alt_ot().into_iter().chain(mine).collect();
        }
        return mine;
    }
    let r = &day.readings;
    if r.len() < 3 {
        return r.iter().map(pair).collect();
    }
    let (ot, epistle, gospel) = (pair(&r[0]), pair(&r[1]), pair(&r[2]));
    match (year, office) {
        (1, Office::Morning) => vec![ot, epistle],
        (_, Office::Morning) => vec![ot, gospel],
        (1, Office::Evening) => alt_ot().into_iter().chain([gospel]).collect(),
        (_, Office::Evening) => alt_ot().into_iter().chain([epistle]).collect(),
    }
}

/// The suggested canticles (BCP pp. 144-145), after the first and the
/// second lesson. A single lesson at Evening Prayer is followed by the
/// Magnificat.
fn canticles(date: Date, office: Office, feast: bool, n: usize) -> Vec<u32> {
    let season = liturgical_day(date).season;
    let lent = matches!(season, Season::Lent);
    let advent = matches!(season, Season::Advent);
    let easter = matches!(season, Season::Easter);
    let (first, second) = match office {
        Office::Morning if feast => (16, 21),
        Office::Morning => match date.weekday() {
            0 => (
                if advent {
                    11
                } else if lent {
                    14
                } else if easter {
                    8
                } else {
                    16
                },
                if advent || lent { 16 } else { 21 },
            ),
            1 => (9, 19),
            2 => (13, 18),
            3 => (if lent { 14 } else { 11 }, 16),
            4 => (8, if advent || lent { 19 } else { 20 }),
            5 => (if lent { 14 } else { 10 }, 18),
            _ => (12, 19),
        },
        Office::Evening if feast => (15, 17),
        Office::Evening => match date.weekday() {
            0 => (15, 17),
            1 => (if lent { 14 } else { 8 }, 17),
            2 => (10, 15),
            3 => (12, 17),
            4 => (11, 15),
            5 => (13, 17),
            _ => (9, 15),
        },
    };
    match n {
        0 => Vec::new(),
        1 if office == Office::Evening => vec![15],
        1 => vec![first],
        _ => vec![first, second],
    }
}

/// The Office's propers for `date`.
pub fn for_office(date: Date, office: Office) -> OfficePropers {
    let year = office_year(date);
    let other = if year == 1 { 2 } else { 1 };
    let (week, name) = week_and_day(date);
    let holy = holy_day_on(date).filter(|h| holy_day_kept(date, h));
    let eve_day = (office == Office::Evening).then(|| eve(date, year)).flatten();
    let entry = eve_day.or(holy).or_else(|| find(year, Some(&week), &name)).or_else(|| find(year, None, &name));
    let other_entry = entry.and_then(|e| find(other, Some(&e.week), &e.name));
    let day = liturgical_day(date);
    let (title, source) = match entry {
        Some(e) if e.year == 0 || e.is_eve() => (e.title().to_string(), e.title().to_string()),
        Some(e) => (day.name.clone(), format!("Week of {}: {}", e.week, e.name)),
        None => (day.name.clone(), String::new()),
    };
    let psalms = entry.map(|e| e.psalms(office).to_vec()).unwrap_or_default();
    let lessons = entry.map(|e| lessons(e, other_entry, year, office)).unwrap_or_default();
    let feast = holy.is_some()
        || matches!(
            name.as_str(),
            "Christmas Day"
                | "Holy Name"
                | "Epiphany"
                | "Easter Day"
                | "Ascension Day"
                | "The Day of Pentecost"
                | "Trinity Sunday"
        );
    let canticles = canticles(date, office, feast, lessons.len());
    // At an eve, and on Saturday evening, the coming day's collect.
    let collect_date =
        if office == Office::Evening && (eve_day.is_some() || date.weekday() == 6) { date.add_days(1) } else { date };
    OfficePropers {
        date: date.to_string(),
        office,
        year: if year == 1 { "Year One".into() } else { "Year Two".into() },
        source,
        title,
        psalms,
        lessons,
        canticles,
        collect_date: collect_date.to_string(),
        holy_day: holy.map(|h| h.title().to_string()),
    }
}

// ---------------------------------------------------------------------------
// Items for a service
// ---------------------------------------------------------------------------

/// Canticles that end with the Gloria Patri in the Prayer Book.
fn has_gloria(n: u32) -> bool {
    matches!(n, 3 | 4 | 5 | 8 | 9 | 10 | 11 | 15 | 16 | 17 | 19)
}

/// The Gloria Patri as a slide for all to say (the Prayer Book prints this
/// form in the Offices of both rites).
fn gloria_patri() -> Vec<Block> {
    let lines = [
        "Glory to the Father, and to the Son, and to the Holy Spirit: *",
        "as it was in the beginning, is now, and will be for ever. Amen.",
    ];
    vec![
        Block::SlideBreak,
        Block::Paragraph {
            on: None,
            role: Some(Role::People),
            lines: lines.iter().map(|l| vec![Span::bold(*l)]).collect(),
        },
    ]
}

fn psalm_item(citation: String, verses: Vec<propers::PsalmVerse>) -> ProperItem {
    ProperItem {
        kind: ProperKind::Psalm,
        citation,
        text: String::new(),
        variant: None,
        alternative: false,
        verses,
        antiphon: None,
        antiphon_every: 0,
    }
}

/// A lesson as "The First Lesson" / "The Second Lesson".
fn lesson_document(n: usize, citation: &str, rite: Rite) -> LiturgyDocument {
    let item = ProperItem {
        kind: if n == 0 { ProperKind::FirstReading } else { ProperKind::SecondReading },
        citation: citation.to_string(),
        text: String::new(),
        variant: None,
        alternative: false,
        verses: Vec::new(),
        antiphon: None,
        antiphon_every: 0,
    };
    let mut doc = propers::build_document_in(&item, None, rite);
    let (from, to) =
        if n == 0 { ("The First Reading", "The First Lesson") } else { ("The Second Reading", "The Second Lesson") };
    doc.meta.title = to.trim_start_matches("The ").to_string();
    for b in &mut doc.blocks {
        if let Block::Heading { text, .. } = b {
            if text == from {
                *text = to.to_string();
            }
        }
    }
    doc
}

/// The documents for an Office, in order: (kind, document), where kind is
/// "collect", "psalm", "lesson" or "canticle".
pub fn documents(p: &OfficePropers, rite: Rite) -> Vec<(&'static str, LiturgyDocument)> {
    let mut out = Vec::new();
    // The Psalms, with the Gloria Patri after the last.
    let count = p.psalms.len();
    for (i, citation) in p.psalms.iter().enumerate() {
        let verses = bcp::psalm_selection(citation, true).unwrap_or_default();
        let mut doc = propers::build_document_in(&psalm_item(citation.clone(), verses), None, rite);
        if i + 1 == count {
            doc.blocks.extend(gloria_patri());
        }
        out.push(("psalm", doc));
    }
    // Each lesson, then its canticle.
    for (i, (citation, _)) in p.lessons.iter().enumerate() {
        out.push(("lesson", lesson_document(i, citation, rite)));
        if let Some(&n) = p.canticles.get(i) {
            let Some(c) = bcp::canticle(n) else { continue };
            let item = psalm_item(format!("Canticle {n}: {}", c.title), bcp::canticle_verses(n).unwrap_or_default());
            let mut doc = propers::build_document_in(&item, None, rite);
            if has_gloria(n) {
                doc.blocks.extend(gloria_patri());
            }
            out.push(("canticle", doc));
        }
    }
    out
}

/// One item of an Office's propers, as the Propers dialog lists them.
#[derive(Debug, Clone)]
pub struct OfficeItem {
    /// "psalm", "lesson", "canticle" or "collect".
    pub kind: &'static str,
    /// An alternative lesson the lectionary offers ("or …").
    pub alternative: bool,
    pub document: LiturgyDocument,
}

/// The psalms, each lesson (followed by its alternatives) and canticle, and
/// the Collect of the Day, in the order of the Office.
pub fn items(p: &OfficePropers, rite: Rite) -> Vec<OfficeItem> {
    let mut out = Vec::new();
    let mut lesson = 0;
    for (kind, document) in documents(p, rite) {
        out.push(OfficeItem { kind, alternative: false, document });
        if kind == "lesson" {
            for alt in p.lessons.get(lesson).map(|(_, a)| a.as_slice()).unwrap_or_default() {
                out.push(OfficeItem { kind, alternative: true, document: lesson_document(lesson, alt, rite) });
            }
            lesson += 1;
        }
    }
    if let Some(document) = collect(p, rite) {
        out.push(OfficeItem { kind: "collect", alternative: false, document });
    }
    out
}

/// The Collect of the Day for an Office (the Eucharistic lectionary's, in
/// `rite`), if the day has one.
pub fn collect(p: &OfficePropers, rite: Rite) -> Option<LiturgyDocument> {
    // The national days have their own collects (BCP pp. 242, 246), and
    // Holy Saturday's is not in the Sunday lectionary.
    let date: Date = p.collect_date.parse().ok()?;
    let holy_saturday = (easter(date.year).days_until(date) == -1).then_some("Holy Saturday");
    let own = p.holy_day.as_deref().filter(|h| matches!(*h, "Thanksgiving Day" | "Independence Day")).or(holy_saturday);
    if let Some(c) = own.and_then(bcp::find_collect) {
        let item = ProperItem {
            kind: ProperKind::Collect,
            citation: String::new(),
            text: c.texts(rite).first()?.clone(),
            variant: None,
            alternative: false,
            verses: Vec::new(),
            antiphon: None,
            antiphon_every: 0,
        };
        return Some(propers::build_document_in(&item, own, rite));
    }
    let day = lectionary::for_date(date, None);
    let item = day
        .items
        .iter()
        .find(|i| i.kind == ProperKind::Collect && !i.alternative && i.variant.as_deref() == Some(rite.label()))?;
    Some(propers::build_document_in(item, day.title.as_deref(), rite))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Date {
        s.parse().unwrap()
    }

    #[test]
    fn parses_both_years_and_the_holy_days() {
        let all = days();
        for y in [1, 2] {
            for w in ["1 Advent", "4 Advent", "1 Lent", "Holy Week", "Easter Week", "7 Easter", "Proper 1", "Proper 29"]
            {
                assert!(all.iter().any(|x| x.year == y && x.week == w), "Year {y} {w}");
            }
        }
        assert!(all.iter().filter(|x| x.year == 0).count() >= 38);
        let andrew = holy_day_on(d("2026-11-30")).unwrap();
        assert_eq!(andrew.title(), "Saint Andrew");
    }

    #[test]
    fn years_one_and_two() {
        assert_eq!(office_year(d("2026-11-29")), 1, "Advent 2026 begins Year One (2027 is odd)");
        assert_eq!(office_year(d("2026-11-28")), 2);
        assert_eq!(office_year(d("2027-11-28")), 2);
    }

    #[test]
    fn a_week_of_advent() {
        // Monday of 1 Advent, Year One: Isaiah 1:10-20, 1 Thess. 1:1-10, Luke 20:1-8.
        let mp = for_office(d("2026-11-30").add_days(7), Office::Morning); // Monday of 2 Advent
        assert_eq!(mp.source, "Week of 2 Advent: Monday");
        assert_eq!(mp.psalms, vec!["Psalm 25"]);
        assert_eq!(mp.lessons[0].0, "Isaiah 5:8-12, 18-23");
        assert_eq!(mp.lessons[1].0, "1 Thessalonians 5:1-11", "Year One: the Epistle in the morning");
        assert_eq!(mp.canticles, vec![9, 19], "Monday: Ecce, Deus and Magna et mirabilia");
        let ep = for_office(d("2026-12-07"), Office::Evening);
        assert_eq!(ep.psalms, vec!["Psalm 9", "Psalm 15"]);
        assert_eq!(ep.lessons[0].0, "Amos 7:1-9", "the other year's Old Testament");
        assert_eq!(ep.lessons[1].0, "Luke 21:20-28", "Year One: the Gospel in the evening");
        assert_eq!(ep.canticles, vec![8, 17]);
        assert!(collect(&ep, Rite::Two).is_some());
    }

    #[test]
    fn holy_days_eves_and_feasts() {
        // Saint Andrew (Monday 2026-11-30) and its eve on Sunday: the Sunday stays.
        let mp = for_office(d("2026-11-30"), Office::Morning);
        assert_eq!(mp.title, "Saint Andrew");
        assert_eq!(mp.lessons, vec![("Isaiah 49:1-6".into(), vec![]), ("1 Corinthians 4:1-16".into(), vec![])]);
        let ep = for_office(d("2026-11-29"), Office::Evening);
        assert_eq!(ep.source, "Week of 1 Advent: Sunday");
        // Christmas Eve, the Eve of the Epiphany, Holy Week, Easter Day.
        let ep = for_office(d("2026-12-24"), Office::Evening);
        assert_eq!(ep.title, "Christmas Eve");
        assert_eq!(ep.psalms, vec!["Psalm 89:1-29"]);
        assert_eq!(ep.collect_date, "2026-12-25");
        let mp = for_office(d("2026-12-24"), Office::Morning);
        assert_eq!(mp.psalms, vec!["Psalm 45", "Psalm 46"]);
        let ep = for_office(d("2027-01-05"), Office::Evening);
        assert_eq!(ep.title, "Eve of Epiphany");
        let p = for_office(d("2027-03-26"), Office::Evening);
        assert_eq!(p.lessons.last().unwrap().0, "John 19:38-42");
        let p = for_office(d("2027-03-28"), Office::Morning);
        assert_eq!(p.lessons[0].0, "Exodus 12:1-14");
        assert_eq!(p.canticles, vec![16, 21]);
        // The Eve of the Annunciation (Wednesday 2026-03-24).
        let ep = for_office(d("2026-03-24"), Office::Evening);
        assert_eq!(ep.title, "Eve of the Annunciation");
        // The Transfiguration on a Sunday after Pentecost (2028-08-06) is kept.
        assert_eq!(for_office(d("2028-08-06"), Office::Morning).title, "The Transfiguration");
        let t = for_office(d("2027-11-25"), Office::Morning);
        let c = collect(&t, Rite::Two).unwrap();
        let text: String = c.blocks.iter().map(Block::plain_text).collect();
        assert!(text.contains("fruits of the earth"), "the Thanksgiving Day collect: {text}");
    }

    #[test]
    fn every_day_for_years_has_both_offices() {
        let mut date = d("2025-11-30");
        let mut bad = Vec::new();
        while date < d("2031-12-01") {
            for office in [Office::Morning, Office::Evening] {
                let p = for_office(date, office);
                let psalms_ok = !p.psalms.is_empty()
                    && p.psalms.iter().all(|c| bcp::psalm_selection(c, true).is_some_and(|v| !v.is_empty()));
                if !psalms_ok || p.lessons.is_empty() || p.canticles.len() != p.lessons.len().min(2) {
                    bad.push(format!("{date} {office:?} {} {:?} {:?}", p.source, p.psalms, p.lessons));
                }
            }
            date = date.add_days(1);
        }
        assert!(bad.is_empty(), "{} offices incomplete:\n{}", bad.len(), bad.join("\n"));
    }

    #[test]
    fn every_citation_reads_as_a_citation() {
        let mut bad = Vec::new();
        for day in days() {
            for p in day.morning.iter().chain(&day.evening) {
                if bcp::psalm_selection(p, true).is_none() {
                    bad.push(format!("{} {}: psalm {p}", day.week, day.name));
                }
            }
            for r in &day.readings {
                for c in std::iter::once(&r.citation).chain(&r.alternatives) {
                    let words: Vec<&str> = c.split_whitespace().collect();
                    let at = words
                        .iter()
                        .skip(1)
                        .position(|w| w.trim_start_matches(['[', '(']).starts_with(|ch: char| ch.is_ascii_digit()));
                    let ok = at.is_some_and(|at| {
                        let book = words[..at + 1].join(" ");
                        let mut spec = words[at + 1..].join(" ");
                        // One-chapter books: "Jude 17-25".
                        if ["Obadiah", "Philemon", "2 John", "3 John", "Jude"].contains(&book.as_str()) {
                            spec = format!("1:{spec}");
                        }
                        let known = propers::BOOKS.contains(&book.as_str()) || book == "2 Esdras";
                        known && crate::bible::spec_reads(&spec)
                    });
                    if !ok {
                        bad.push(format!("{} {} (Year {}): {c}", day.week, day.name, day.year));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{}:\n{}", bad.len(), bad.join("\n"));
    }

    #[test]
    fn documents_have_psalms_lessons_and_canticles() {
        let p = for_office(d("2026-12-08"), Office::Morning);
        let docs = documents(&p, Rite::Two);
        let kinds: Vec<&str> = docs.iter().map(|(k, _)| *k).collect();
        assert_eq!(kinds, vec!["psalm", "psalm", "lesson", "canticle", "lesson", "canticle"]);
        assert_eq!(docs[2].1.meta.title, "First Lesson");
        assert!(docs[3].1.meta.title.starts_with("Canticle 13"));
        // Rite I: the traditional canticle.
        let docs = documents(&p, Rite::One);
        assert!(docs[3].1.meta.title.starts_with("Canticle 2"), "{}", docs[3].1.meta.title);
    }

    #[test]
    fn items_list_the_alternative_lessons() {
        // Sunday of 1 Advent, Year One: Morning Prayer's first lesson is
        // Isaiah 1:1-9 (no alternative); find a day with "or".
        let mut found = false;
        let mut d: Date = "2026-11-29".parse().unwrap();
        for _ in 0..400 {
            for office in [Office::Morning, Office::Evening] {
                let p = for_office(d, office);
                let items = items(&p, Rite::Two);
                let collect = usize::from(collect(&p, Rite::Two).is_some());
                assert_eq!(items.iter().filter(|i| !i.alternative).count(), documents(&p, Rite::Two).len() + collect);
                assert!(collect == 0 || items.last().unwrap().kind == "collect", "{d} {office:?}");
                assert_eq!(collect, 1, "{d} {office:?} has a Collect of the Day");
                if let Some(i) = items.iter().position(|i| i.alternative) {
                    assert_eq!(items[i - 1].kind, "lesson");
                    assert_eq!(items[i].document.meta.title, items[i - 1].document.meta.title);
                    found = true;
                }
            }
            d = d.add_days(1);
        }
        assert!(found, "some lesson has an alternative");
    }
}
