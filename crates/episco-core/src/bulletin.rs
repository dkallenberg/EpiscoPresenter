//! Bulletins and officiant scripts, built from a service.
//!
//! [`bulletin`] and [`script`] turn a [`Service`] into a [`Doc`]: a cover, a
//! list of entries (one per item, each a few [`Piece`]s) and, for the
//! bulletin, a back page. The same `Doc` becomes the preview (HTML,
//! [`to_html`]) and the Word file ([`crate::docx`]), so they always agree.
//!
//! Each item appears in the bulletin in one of four [`BulletinStyle`]s:
//! a *reference line* (title, opening words, "BCP 323" on the right), *full
//! text*, *title only*, or *left out*. The defaults follow the parish's
//! bulletins: Prayer Book texts as reference lines, the propers and the
//! Prayers of the People in full, hymns as "title · Hymn 414".

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::calendar::{liturgical_day, Date};
use crate::category::ElementCategory;
use crate::document::{is_blank_line, split_indent, with_indent, Block, LiturgyDocument, Span};
use crate::fonts::Fonts;
use crate::role::Role;
use crate::service::{Cue, CueContent, Service};
use crate::shows::Place;

/// How an item appears in the bulletin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BulletinStyle {
    /// Title, opening words in italics, page or hymn number on the right.
    Reference,
    /// Every word, with speaker labels and the people's parts in bold.
    Full,
    /// The title and only what the people say, each with the short line
    /// that cues it ("The Word of the Lord." / "Thanks be to God.").
    Responses,
    /// Just the title (and reference).
    Title,
    /// Left out of the bulletin.
    Hidden,
}

impl BulletinStyle {
    pub fn parse(s: &str) -> Option<BulletinStyle> {
        match s {
            "reference" => Some(BulletinStyle::Reference),
            "full" => Some(BulletinStyle::Full),
            "responses" => Some(BulletinStyle::Responses),
            "title" => Some(BulletinStyle::Title),
            "hidden" => Some(BulletinStyle::Hidden),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            BulletinStyle::Reference => "reference",
            BulletinStyle::Full => "full",
            BulletinStyle::Responses => "responses",
            BulletinStyle::Title => "title",
            BulletinStyle::Hidden => "hidden",
        }
    }
}

/// The parish's details for covers and back pages (`parish.json` in the
/// parish library folder).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParishInfo {
    /// e.g. "The Cathedral of Saint James".
    pub name: String,
    /// How the prayer list keeps its names (one list or one per service,
    /// dropping names after some weeks, the sick on the website).
    #[serde(skip_serializing_if = "crate::names::ListSettings::is_default")]
    pub prayer_list: crate::names::ListSettings,
    /// A second line under the name, e.g. the city.
    pub place: String,
    /// Street address (lines separated by newlines).
    pub address: String,
    pub phone: String,
    pub website: String,
    pub email: String,
    /// Music licence notice, e.g. "All music in this bulletin is printed under CCLI #… or OneLicense #…".
    pub licence: String,
    /// "To our visitors and guests" text for the back page (paragraphs separated by blank lines).
    pub welcome: String,
    /// A logo image (PNG or JPEG) for the cover and back page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo: Option<PathBuf>,
    /// A Word file (`.docx`) laid out as the bulletin's back page, in place
    /// of the welcome and contact details (a service may have its own).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back_page: Option<PathBuf>,
    /// Where the logo goes on the cover (a service may choose its own).
    #[serde(skip_serializing_if = "CoverLayout::is_above")]
    pub cover_layout: CoverLayout,
    /// The cover title; default "The Holy Eucharist".
    pub liturgy_title: String,
    /// How often a speaker's label is printed in the bulletin and script.
    pub speaker_labels: SpeakerLabels,
    /// The sheet the bulletin is printed on and folded.
    pub paper: BulletinPaper,
    /// The font of the bulletin and script ([`crate::fonts`]; `None`:
    /// Garamond), and of their headers (`None`: the same).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_font: Option<String>,
    /// The parish's regular services: day, time, rite, music, paper.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub services: Vec<crate::regular::RegularService>,
    /// Older parish files: Sunday service times ("08:00"), read into
    /// `services` by [`ParishInfo::normalized`], never written.
    #[serde(skip_serializing)]
    pub service_times: Vec<String>,
    /// The parish's clergy, staff and regular preachers; those who preach
    /// are offered in a sermon's details.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub staff: Vec<StaffMember>,
    /// Older parish files had three fixed places: read into `staff` by
    /// [`ParishInfo::normalized`], never written.
    #[serde(skip_serializing)]
    pub rector: Clergy,
    #[serde(skip_serializing)]
    pub assistant: Clergy,
    #[serde(skip_serializing)]
    pub bishop: Clergy,
}

impl ParishInfo {
    /// The details with an older file's Rector, Assistant and Bishop moved
    /// into the staff list (as preachers).
    pub fn normalized(mut self) -> ParishInfo {
        if self.staff.is_empty() {
            let old = [
                (std::mem::take(&mut self.rector), "Rector"),
                (std::mem::take(&mut self.assistant), "Assistant Rector"),
                (std::mem::take(&mut self.bishop), "Bishop"),
            ];
            for (c, usual) in old {
                if !c.name.trim().is_empty() {
                    let title = if c.title.trim().is_empty() { usual.to_string() } else { c.title };
                    self.staff.push(StaffMember { honorific: c.honorific, name: c.name, title, preaches: true });
                }
            }
        }
        self.rector = Clergy::default();
        self.assistant = Clergy::default();
        self.bishop = Clergy::default();
        if self.services.is_empty() {
            self.services = self.service_times.iter().map(|t| crate::regular::RegularService::sunday_at(t)).collect();
        }
        self.service_times.clear();
        self
    }

    /// Those offered as preachers.
    pub fn preachers(&self) -> impl Iterator<Item = &StaffMember> {
        self.staff.iter().filter(|m| m.preaches && !m.name.trim().is_empty())
    }
}

/// One of the parish's clergy, staff or regular preachers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StaffMember {
    /// Their style or title: "The Rev.", "The Very Rev.", "Dr.".
    pub honorific: String,
    pub name: String,
    /// Their position, printed after the name ("Rector", "Deacon").
    pub title: String,
    /// Offered as a preacher in a sermon's details.
    pub preaches: bool,
}

impl Default for StaffMember {
    fn default() -> Self {
        StaffMember { honorific: String::new(), name: String::new(), title: String::new(), preaches: true }
    }
}

/// The sheet a bulletin is printed on, folded in half into a booklet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BulletinPaper {
    /// 11 × 17 in, folded: 8½ × 11 in pages.
    #[default]
    Tabloid,
    /// 8½ × 11 in, folded: 5½ × 8½ in pages.
    Letter,
    /// 8½ × 14 in (legal), folded: 7 × 8½ in pages.
    Legal,
}

impl BulletinPaper {
    pub fn key(self) -> &'static str {
        match self {
            BulletinPaper::Tabloid => "tabloid",
            BulletinPaper::Letter => "letter",
            BulletinPaper::Legal => "legal",
        }
    }
}

/// Where the bulletin's cover picture (the parish logo, or a service's own
/// picture) goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverLayout {
    /// Centred above the title.
    #[default]
    Above,
    /// To the left of the title, as tall as the title, day and date.
    Beside,
    /// The first page to itself: the picture at the left, the page's full
    /// height, and the title, day and date centred beside it; the service
    /// starts on the next page.
    TitlePage,
    /// The first page to itself: the picture above the title, day and date
    /// (its size: [`CoverSize`]), all centred on the page.
    TitlePageTop,
}

impl CoverLayout {
    pub fn key(self) -> &'static str {
        match self {
            CoverLayout::Above => "above",
            CoverLayout::Beside => "beside",
            CoverLayout::TitlePage => "title_page",
            CoverLayout::TitlePageTop => "title_page_top",
        }
    }

    /// The first page is the cover alone.
    pub fn is_title_page(self) -> bool {
        matches!(self, CoverLayout::TitlePage | CoverLayout::TitlePageTop)
    }

    pub fn is_above(&self) -> bool {
        *self == CoverLayout::Above
    }
}

/// How a bulletin is made to fit whole folded sheets, chosen in "Print pages"
/// (ui/js/print). The Word file is not changed by it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BulletinFit {
    /// The pages it is condensed to (`None`: as it falls).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pages: Option<u32>,
    /// What may not be done to condense it (tighten.js: "pairs", "space",
    /// "lines", "text").
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub without: Vec<String>,
    /// Pictures for pages otherwise blank (`library:…` inside the parish
    /// library folder).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub art: Vec<String>,
}

/// How large the picture above the title on a title page is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl CoverSize {
    pub fn key(self) -> &'static str {
        match self {
            CoverSize::Small => "small",
            CoverSize::Medium => "medium",
            CoverSize::Large => "large",
        }
    }

    /// The picture's height, as a share of the page's (within its margins).
    pub fn share(self) -> f32 {
        match self {
            CoverSize::Small => 0.3,
            CoverSize::Medium => 0.45,
            CoverSize::Large => 0.6,
        }
    }
}

/// One of the parish's clergy: "The Very Rev.", "Jane Doe", "Rector".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Clergy {
    /// Their style or title: "The Rev.", "The Very Rev.", "The Rt. Rev.".
    pub honorific: String,
    pub name: String,
    /// Their position, printed after the name ("Rector").
    pub title: String,
}

/// "The Very Rev. Jane Doe, Rector" from a sermon's details.
pub fn preacher_line(honorific: Option<&str>, name: &str, position: Option<&str>) -> String {
    let mut s = String::new();
    if let Some(h) = honorific.map(str::trim).filter(|h| !h.is_empty()) {
        s.push_str(h);
        s.push(' ');
    }
    s.push_str(name.trim());
    if let Some(p) = position.map(str::trim).filter(|p| !p.is_empty()) {
        s.push_str(", ");
        s.push_str(p);
    }
    s
}

/// How often the bulletin and script print a speaker's label.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeakerLabels {
    /// Once at the start of each block by the same speaker: the Creed's
    /// paragraphs share one "All", a run of "People" responses one label.
    #[default]
    Once,
    /// On every paragraph.
    Every,
}

/// Drops a speaker's label where the same speaker carries on: the label
/// prints at the start of each block of text by one speaker. Rubrics and
/// pictures between do not break the block.
/// With a bishop presiding, the Celebrant's and Priest's parts are the
/// Bishop's; with no deacon, the Deacon's are a Priest's.
fn presider_labels(pieces: &mut [Piece], service: &Service) {
    if !service.bishop && !service.no_deacon {
        return;
    }
    for p in pieces {
        if let Piece::Speech { label: Some(l), .. } = p {
            let role = Role::parse(l);
            let said_by = role.at_service(service.bishop, service.no_deacon);
            if said_by != role {
                *l = said_by.label().to_string();
            }
        }
    }
}

fn speaker_labels(pieces: &mut [Piece], mode: SpeakerLabels) {
    if mode == SpeakerLabels::Every {
        return;
    }
    let mut last: Option<String> = None;
    for p in pieces {
        match p {
            Piece::Speech { label: Some(l), .. } => {
                if last.as_deref() == Some(l.as_str()) {
                    let Piece::Speech { label, .. } = p else { unreachable!() };
                    *label = None;
                } else {
                    last = Some(l.clone());
                }
            }
            Piece::Rubric { .. } | Piece::Image { .. } => {}
            _ => last = None,
        }
    }
}

/// A run of text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Run {
    pub text: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    /// Its colour (`#rrggbb`): a psalm said side to side ([`crate::sides`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<&'static str>,
    /// Where the text comes from in the item, so an edit in the preview can
    /// be written back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub src: Option<Src>,
}

/// A line of an item's document: block `block`, line `line` of it (`None`:
/// the whole block as one line, e.g. a rubric).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Src {
    pub block: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
}

impl Run {
    fn plain(t: impl Into<String>) -> Run {
        Run { text: t.into(), bold: false, italic: false, color: None, src: None }
    }
}

/// A line's runs, marked as coming from block `block`, line `line`. An empty
/// line still gets one (empty) run, so it can be typed into.
fn runs_at(line: &[Span], force_bold: bool, block: usize, line_no: usize) -> Vec<Run> {
    let src = Some(Src { block, line: Some(line_no) });
    // The indent is printed as an indent, not as tabs (see `indents_of`).
    let (_, line) = split_indent(line);
    let mut out: Vec<Run> = line
        .iter()
        .map(|s| Run { text: s.text.clone(), bold: s.bold || force_bold, italic: s.italic, color: None, src })
        .collect();
    if out.is_empty() {
        out.push(Run { text: String::new(), bold: force_bold, italic: false, color: None, src });
    }
    out
}

fn lines_at(lines: &[Vec<Span>], force_bold: bool, block: usize) -> Vec<Vec<Run>> {
    lines.iter().enumerate().map(|(j, l)| runs_at(l, force_bold, block, j)).collect()
}

/// A psalm verse's lines; said side to side, in its side's colour and not
/// bold (the colour says whose it is).
fn verse_lines(lines: &[Vec<Span>], block: usize, sides: Option<&crate::sides::Sides>) -> Vec<Vec<Run>> {
    let mut out = keep_asterisks(lines_at(lines, false, block));
    if let Some(s) = sides {
        let color = s.verse_color(lines);
        for r in out.iter_mut().flatten() {
            r.bold = false;
            r.color = Some(color);
        }
    }
    out
}

/// Each line's indent as written (its leading tabs); empty when none is.
fn indents_of(lines: &[Vec<Span>]) -> Vec<usize> {
    let v: Vec<usize> = lines.iter().map(|l| split_indent(l).0).collect();
    if v.iter().all(|&n| n == 0) {
        Vec::new()
    } else {
        v
    }
}

/// A verse's indents: its lines start level, and every other verse is a
/// step in (psalms and hymns alike).
fn verse_indents(number: &str, lines: &[Vec<Span>]) -> Vec<usize> {
    let even = number.trim_end_matches(|c: char| c.is_ascii_alphabetic()).parse::<u32>().is_ok_and(|n| n % 2 == 0);
    lines.iter().map(|l| split_indent(l).0 + usize::from(even)).collect()
}

/// Where a picture of music (`width` × `height` pixels) can be cut between
/// its lines: the rows, from the top.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MusicLines {
    pub width: u32,
    pub height: u32,
    pub cuts: Vec<u32>,
}

impl MusicLines {
    /// Each line's first row and the row after its last.
    pub fn rows(&self) -> Vec<(u32, u32)> {
        let from = std::iter::once(0).chain(self.cuts.iter().copied());
        let to = self.cuts.iter().copied().chain(std::iter::once(self.height));
        from.zip(to).collect()
    }
}

/// One printed piece of an entry.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Piece {
    /// A section of the service, e.g. "Holy Communion".
    Section { text: String },
    /// Title, opening words and reference on one line.
    Line {
        title: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        incipit: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        reference: Option<String>,
        /// Under the reference, at the right: a preacher's position.
        #[serde(skip_serializing_if = "Option::is_none")]
        position: Option<String>,
    },
    /// An instruction, in italics (red in the script).
    Rubric {
        text: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        src: Option<Src>,
    },
    /// Spoken text: a speaker label (if any) and lines.
    Speech {
        #[serde(skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        lines: Vec<Vec<Run>>,
        /// Lines that run on from the line before (a paragraph the slides
        /// split), printed after a space rather than on a new line.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        joins: Vec<usize>,
        /// Each line's indent in steps (empty: none). Lines too long for the
        /// column hang under themselves.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        indents: Vec<usize>,
    },
    /// A psalm or hymn verse, with each line's indent, and what is set at
    /// the right margin at the end of its last line ("Antiphon": sung next).
    Verse {
        number: String,
        lines: Vec<Vec<Run>>,
        indents: Vec<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tail: Option<String>,
        /// A line too long for the column carries on indented under itself
        /// (a psalm's half-verse); a hymn's carries on level with it.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        hang: bool,
    },
    /// Running text (a reading), one paragraph.
    Prose { runs: Vec<Run> },
    /// A picture, e.g. a line of music.
    Image {
        path: PathBuf,
        alt: String,
        /// Its lines of music, each of which may start a page (`None`: the
        /// picture stays whole). Found by the app, which can read pictures.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lines: Option<MusicLines>,
    },
    /// Where a reading's text belongs but has not been added yet.
    MissingText { citation: String },
    /// Start a new page (script only).
    PageBreak,
}

/// One item of the service in the document.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    /// The cue it comes from (to select it from the preview).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cue: Option<String>,
    pub style: BulletinStyle,
    pub pieces: Vec<Piece>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocKind {
    Bulletin,
    Script,
    /// The bulletin for the parish's website (a Squarespace Code Block).
    Web,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cover {
    pub title: String,
    /// "on the Twenty-Second Sunday after Pentecost".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub day: Option<String>,
    /// "November 9, 2025 at 8 o'clock in the morning".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// The cover picture: the service's own, else the parish logo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo: Option<PathBuf>,
    /// Where the picture goes.
    pub layout: CoverLayout,
    /// Its size, above the title on a title page.
    pub size: CoverSize,
    /// A line or two under the picture ("May angels lead you into
    /// paradise."); not printed without one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    /// Words above the picture, across the top of the header.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub above: Option<String>,
}

impl Cover {
    /// A cover with just a title (no picture).
    pub fn plain(title: impl Into<String>) -> Cover {
        Cover {
            title: title.into(),
            day: None,
            when: None,
            logo: None,
            layout: CoverLayout::Above,
            size: CoverSize::Medium,
            caption: None,
            above: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Doc {
    pub kind: DocKind,
    pub cover: Cover,
    pub entries: Vec<Entry>,
    /// The bulletin's back page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back: Option<ParishInfo>,
    pub fonts: Fonts,
}

// ---------------------------------------------------------------------------
// Dates and times
// ---------------------------------------------------------------------------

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

/// "08:00" → "8 o'clock in the morning"; "10:30" → "10:30 am"; "18:00" → "6 o'clock in the evening".
pub fn time_phrase(time: &str) -> Option<String> {
    let (h, m) = time.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.trim().parse().ok()?, m.trim().get(..2)?.parse().ok()?);
    if h > 23 || m > 59 {
        return None;
    }
    let h12 = match h % 12 {
        0 => 12,
        x => x,
    };
    if m == 0 {
        let part = match h {
            0..=11 => "in the morning",
            12 => "noon",
            13..=16 => "in the afternoon",
            _ => "in the evening",
        };
        if h == 12 {
            return Some("noon".into());
        }
        return Some(format!("{h12} o\u{2019}clock {part}"));
    }
    Some(format!("{h12}:{m:02} {}", if h < 12 { "am" } else { "pm" }))
}

fn long_date(d: Date) -> String {
    format!("{} {}, {}", MONTHS[(d.month - 1) as usize], d.day, d.year)
}

/// A clock time as on a sign: "10:30 a.m.", "8:00 a.m.", "12:00 p.m.".
pub fn clock_time(time: &str) -> Option<String> {
    let (h, m) = time.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.trim().parse().ok()?, m.trim().get(..2)?.parse().ok()?);
    if h > 23 || m > 59 {
        return None;
    }
    let h12 = match h % 12 {
        0 => 12,
        x => x,
    };
    Some(format!("{h12}:{m:02} {}", if h < 12 { "a.m." } else { "p.m." }))
}

/// The stream's welcome slide (before the service).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Welcome {
    /// "The Holy Eucharist on the Twenty-Fourth Sunday after Pentecost,
    /// November 8, 2026, 10:30 a.m."
    pub line: String,
    /// "Welcome to the Cathedral of St. James" (or just "Welcome").
    pub greeting: String,
}

/// The welcome slide's words for a service and parish.
pub fn welcome(service: &Service, parish: &ParishInfo) -> Welcome {
    let c = cover(service, parish);
    let date = service.date.as_deref().and_then(|d| d.parse::<Date>().ok()).map(long_date);
    let time = service.time.as_deref().and_then(clock_time);
    // A service named for its day reads like the bulletin's cover; an
    // event (or a service given its own title) goes by that title.
    let day_name = service.date.as_deref().and_then(|d| d.parse::<Date>().ok()).map(|d| liturgical_day(d).name);
    let title = service.title.trim();
    let own_title = service.liturgy.is_none() && !title.is_empty() && day_name.as_deref() != Some(title);
    let head = match c.day {
        _ if own_title => title.to_string(),
        Some(day) => format!("{} {day}", c.title),
        None => c.title,
    };
    let line = [Some(head), date, time].into_iter().flatten().collect::<Vec<_>>().join(", ");
    let name = parish.name.trim();
    let greeting = match name {
        "" => "Welcome".to_string(),
        // "The Cathedral of St. James" → "Welcome to the Cathedral of St. James".
        n => match n.strip_prefix("The ") {
            Some(rest) => format!("Welcome to the {rest}"),
            None => format!("Welcome to {n}"),
        },
    };
    Welcome { line, greeting }
}

/// A Eucharistic Prayer with the service's Proper Preface in its place (as
/// on the slides); any other item as it is.
fn with_preface<'a>(cue: &'a Cue, service: &Service) -> std::borrow::Cow<'a, Cue> {
    if cue.category == ElementCategory::EucharisticPrayer {
        if let Some(doc) = cue.document().and_then(|d| crate::service::preface_in(d, service.preface_entry())) {
            let mut c = cue.clone();
            if let CueContent::Liturgy { document, .. } = &mut c.content {
                **document = doc;
            }
            return std::borrow::Cow::Owned(c);
        }
    }
    std::borrow::Cow::Borrowed(cue)
}

/// The prelude's or postlude's line (at the head or the end of the
/// bulletin and script): its title and composer, or "Prelude" alone, or
/// nothing (left out, or not named yet). The script names the piece
/// whatever the bulletin shows.
fn music_entry(label: &str, music: Option<&crate::music::Music>, script: bool) -> Option<Entry> {
    let m = music?;
    let style = if script { BulletinStyle::Reference } else { m.style() };
    let named = !m.is_empty();
    let line = |incipit: Option<String>, reference: Option<String>| Piece::Line {
        title: label.into(),
        detail: None,
        incipit,
        reference,
        position: None,
    };
    let piece = match style {
        BulletinStyle::Hidden => return None,
        BulletinStyle::Title => line(None, None),
        _ if !named => return None,
        _ => line(
            (!m.title.trim().is_empty()).then(|| m.title.trim().to_string()),
            (!m.composer.trim().is_empty()).then(|| m.composer.trim().to_string()),
        ),
    };
    Some(Entry { cue: None, style, pieces: vec![piece] })
}

fn prelude_entry(service: &Service, script: bool) -> Option<Entry> {
    music_entry("Prelude", service.prelude.as_ref(), script)
}

fn postlude_entry(service: &Service, script: bool) -> Option<Entry> {
    music_entry("Postlude", service.postlude.as_ref(), script)
}

fn cover(service: &Service, parish: &ParishInfo) -> Cover {
    let date = service.date.as_deref().and_then(|d| d.parse::<Date>().ok());
    // A special service names itself ("Good Friday"); else the parish's
    // title for the Eucharist.
    let title = match service.liturgy.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => t.to_string(),
        None if parish.liturgy_title.trim().is_empty() => "The Holy Eucharist".to_string(),
        None => parish.liturgy_title.trim().to_string(),
    };
    let typed = |line: &Option<String>| line.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(String::from);
    let day = date.and_then(|d| {
        let name = liturgical_day(d).name;
        if name.eq_ignore_ascii_case(&title) {
            return None; // "Good Friday" on Good Friday
        }
        Some(match name.strip_prefix("The ") {
            Some(rest) => format!("on the {rest}"),
            None => format!("on {name}"),
        })
    });
    let when = date.map(|d| match service.time.as_deref().and_then(time_phrase) {
        Some(t) => format!("{} at {t}", long_date(d)),
        None => long_date(d),
    });
    // The lines as typed into the header, if they were.
    let day = typed(&service.cover_day).or(day);
    let when = typed(&service.cover_when).or(when);
    let (caption, above) = (typed(&service.cover_caption), typed(&service.cover_above));
    // The service's own picture, if its file is there; else the parish's.
    let own = service
        .cover_image
        .as_deref()
        .and_then(|v| crate::portable::resolve(v, service.library_root.as_deref()))
        .filter(|p| p.is_file());
    let logo = own.or_else(|| parish.logo.clone());
    let layout = service.cover_layout.unwrap_or(parish.cover_layout);
    Cover { title, day, when, logo, layout, size: service.cover_size.unwrap_or_default(), caption, above }
}

// ---------------------------------------------------------------------------
// Items
// ---------------------------------------------------------------------------

fn is_bcp(reference: &str) -> bool {
    let r = reference.trim();
    r.starts_with("BCP") || r.starts_with("Book of Common Prayer")
}

/// The style an item has unless the plan says otherwise.
pub fn default_style(cue: &Cue) -> BulletinStyle {
    let Some(doc) = cue.document() else {
        return BulletinStyle::Title; // announcements
    };
    let meta = &doc.meta;
    if meta.screen_only() {
        return BulletinStyle::Hidden;
    }
    // An item can say how it is usually printed (`bulletin: full`), e.g.
    // the occasional rites, whose words the congregation does not know.
    if let Some(style) = meta.extra("bulletin").and_then(BulletinStyle::parse) {
        return style;
    }
    match cue.category {
        ElementCategory::Hymn | ElementCategory::Anthem => BulletinStyle::Reference,
        ElementCategory::Homily | ElementCategory::Announcements => BulletinStyle::Title,
        ElementCategory::EucharisticPrayer => BulletinStyle::Reference,
        _ if meta.citation.as_deref().is_some_and(is_bcp) => BulletinStyle::Reference,
        _ => BulletinStyle::Full,
    }
}

/// The style an item has in the bulletin.
pub fn style_of(cue: &Cue) -> BulletinStyle {
    cue.overrides.bulletin.unwrap_or_else(|| default_style(cue))
}

/// The opening words of an item: "Almighty God, unto whom all hearts are open…".
pub fn incipit(cue: &Cue) -> Option<String> {
    let doc = cue.document()?;
    let text = doc.blocks.iter().find_map(|b| match b {
        Block::Paragraph { role, .. } if !role.as_ref().is_some_and(Role::is_rubric) => {
            let t = crate::bible::without_verse_numbers(&b.plain_text()).replace('\n', " ");
            (!t.trim().is_empty()).then_some(t)
        }
        _ => None,
    })?;
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut out = Vec::new();
    for (i, w) in words.iter().enumerate() {
        let clean = w.trim_matches(|c: char| c == '*' || c == '_');
        out.push(clean);
        let ends = clean.ends_with([',', ':', ';', '.', '?', '!']);
        if (ends && i >= 2) || out.len() >= 8 {
            break;
        }
    }
    let mut s = out.join(" ");
    while s.ends_with([',', ':', ';', '.', '?', '!']) {
        s.pop();
    }
    (!s.is_empty()).then(|| format!("{s}\u{2026}"))
}

/// What goes on the right of an item's line: "BCP 323", "Hymn 414", a composer, a preacher.
fn reference(cue: &Cue) -> Option<String> {
    let meta = &cue.document()?.meta;
    // A hymn: its number, and the verses sung when not all ("Hymn 436, vs. 1–3 & 5").
    let verses = cue
        .overrides
        .verses
        .as_deref()
        .filter(|_| cue.category == ElementCategory::Hymn)
        .and_then(|v| crate::hymn::verses_label(v, &crate::hymn::verse_numbers(cue.document()?)));
    match (crate::hymn::number_label(meta), verses) {
        (Some(n), Some(v)) => return Some(format!("{n}, {v}")),
        (Some(n), None) => return Some(n),
        (None, Some(v)) => return Some(v),
        (None, None) => {}
    }
    // The preacher: "The Rev. Jane Doe" (their position goes under it).
    if let Some(p) = meta.extra("preacher").filter(|v| !v.trim().is_empty()) {
        return Some(preacher_line(meta.extra("preacher_honorific"), p, None));
    }
    if let Some(v) = meta.extra("composer").filter(|v| !v.is_empty()) {
        return Some(v.to_string());
    }
    meta.citation.as_deref().filter(|c| is_bcp(c)).map(String::from)
}

/// A preacher's position ("Rector"), printed under their name at the right.
fn position(cue: &Cue) -> Option<String> {
    let meta = &cue.document()?.meta;
    meta.extra("preacher").filter(|v| !v.trim().is_empty())?;
    meta.extra("preacher_title").map(str::trim).filter(|t| !t.is_empty()).map(String::from)
}

/// Scripture (not a prayer book page) shown after the title: "Job 19:23-27a".
fn scripture(cue: &Cue) -> Option<String> {
    let c = cue.document()?.meta.citation.as_deref()?;
    (!is_bcp(c) && !c.is_empty() && !cue.title.contains(c)).then(|| c.to_string())
}

/// For a hymn or anthem, its own title in italics after the slot's name.
fn work_title(cue: &Cue) -> Option<String> {
    let meta = &cue.document()?.meta;
    // A sermon's own title.
    if let Some(t) = meta.extra("sermon_title").map(str::trim).filter(|t| !t.is_empty()) {
        return Some(t.to_string());
    }
    // (A text's description, "(traditional)", is for the Library only.)
    (!meta.title.is_empty() && meta.service_title() != cue.title).then(|| meta.service_title())
}

fn resolve(src: &str, cue: &Cue, root: Option<&Path>) -> Option<PathBuf> {
    let p = crate::portable::resolve(src, root)?;
    let full = if p.is_absolute() { p } else { cue.source()?.parent()?.join(p) };
    full.is_file().then_some(full)
}

/// The congregation's directions for a psalm with an antiphon.
pub const PSALM_ANTIPHON_RUBRIC: &str = "The Cantor introduces the antiphon, which is then repeated by the People.";
pub const PSALM_VERSES_RUBRIC: &str =
    "The People are invited to join the Choir singing the verses printed in boldface.";

/// A psalm with an antiphon, as the bulletin and script print it: how it is
/// sung, the antiphon's music and the setting's (or the antiphon's words,
/// without music), then the verses, each verse before an antiphon marked
/// "Antiphon" at the right margin. The antiphon's words are on the
/// sanctuary's slides; here the music says it.
fn psalm_body(cue: &Cue, doc: &LiturgyDocument, root: Option<&Path>) -> Option<Vec<Piece>> {
    use crate::propers::{is_antiphon_role, ANTIPHON};
    let is_antiphon_head = |b: &Block| matches!(b, Block::Heading { text, .. } if text.eq_ignore_ascii_case(ANTIPHON));
    if !doc.blocks.iter().any(is_antiphon_head) {
        return None;
    }
    let mut out = vec![Piece::Rubric { text: PSALM_ANTIPHON_RUBRIC.into(), src: None }];
    // The antiphon's music (the first in the psalm), else its words once.
    let music = doc.blocks.iter().find_map(|b| match b {
        Block::Image { src, alt, .. } => {
            resolve(src, cue, root).map(|path| Piece::Image { path, alt: alt.clone(), lines: None })
        }
        _ => None,
    });
    match music {
        Some(m) => out.push(m),
        None => {
            if let Some((i, lines)) = doc.blocks.iter().enumerate().find_map(|(i, b)| match b {
                Block::Paragraph { on: _, role, lines } if is_antiphon_role(role.as_ref()) => Some((i, lines)),
                _ => None,
            }) {
                out.push(Piece::Speech {
                    label: Some("People".into()),
                    lines: lines_at(lines, true, i),
                    joins: Vec::new(),
                    indents: Vec::new(),
                });
            }
        }
    }
    // The setting the verses are sung to.
    if let Some(path) = doc.meta.extra("setting_image").and_then(|s| resolve(s, cue, root)) {
        out.push(Piece::Image { path, alt: "Setting".into(), lines: None });
    }
    let bold_verse = doc.blocks.iter().any(|b| {
        matches!(b, Block::Paragraph { on: _, role: Some(Role::Custom(n)), lines }
            if n.starts_with(|c: char| c.is_ascii_digit()) && lines.iter().flatten().any(|s| s.bold))
    });
    let sides = crate::sides::Sides::of(doc);
    if let Some(s) = &sides {
        out.push(Piece::Rubric { text: s.rubric(), src: None });
    } else if bold_verse {
        out.push(Piece::Rubric { text: PSALM_VERSES_RUBRIC.into(), src: None });
    }
    for (i, b) in doc.blocks.iter().enumerate() {
        match b {
            Block::Paragraph { on: _, role: Some(Role::Custom(n)), lines }
                if n.starts_with(|c: char| c.is_ascii_digit()) =>
            {
                out.push(Piece::Verse {
                    number: n.clone(),
                    lines: verse_lines(lines, i, sides.as_ref()),
                    indents: verse_indents(n, lines),
                    tail: None,
                    hang: true,
                });
            }
            b if is_antiphon_head(b) => {
                // The verse before an antiphon says so.
                if let Some(Piece::Verse { tail, .. }) = out.last_mut() {
                    *tail = Some(ANTIPHON.into());
                }
            }
            _ => {}
        }
    }
    Some(out)
}

/// A hymn's picture (`hymn_image`: its music and words), printed in the
/// bulletin and script in place of its words. The slides show the words.
pub const HYMN_IMAGE: &str = "hymn_image";

fn hymn_picture(cue: &Cue, doc: &LiturgyDocument, root: Option<&Path>) -> Option<PathBuf> {
    (cue.category == ElementCategory::Hymn).then_some(())?;
    resolve(doc.meta.extra(HYMN_IMAGE)?, cue, root)
}

/// The full text of an item as pieces. `script`: rubrics are kept and
/// slide headings become section lines.
fn body(cue: &Cue, script: bool, root: Option<&Path>) -> Vec<Piece> {
    let Some(doc) = cue.document() else { return Vec::new() };
    // A reading is printed without its verse numbers.
    let numberless = matches!(cue.category, ElementCategory::Reading | ElementCategory::Gospel)
        .then(|| crate::bible::hide_verse_numbers(doc));
    let doc = numberless.as_ref().unwrap_or(doc);
    if let Some(path) = hymn_picture(cue, doc, root) {
        return vec![Piece::Image { path, alt: doc.meta.title.clone(), lines: None }];
    }
    if cue.category == ElementCategory::Psalm {
        if let Some(p) = psalm_body(cue, doc, root) {
            let _ = script; // the bulletin and the script print a psalm alike
            return p;
        }
    }
    let mut out = Vec::new();
    // Where a reading's text goes: the start of its last slide.
    let last_break = doc.blocks.iter().rposition(|b| matches!(b, Block::SlideBreak));
    let mut text_at = 0;
    // Reading text: slides that carry a paragraph on join the one before.
    let continues: Vec<usize> = doc
        .meta
        .extra(crate::bible::TEXT_CONTINUES)
        .map(|v| v.split(',').filter_map(|n| n.trim().parse().ok()).collect())
        .unwrap_or_default();
    let mut text_slide = 0;
    // Only a slide break since the last piece (not a heading, rubric …).
    let mut after_break = false;
    // Music carrying its own words: the music or the words, by the item's rule.
    let mut shown = crate::shows::shown(doc, if script { Place::Script } else { Place::Bulletin });
    // A hymn's verses not sung.
    if let Some(v) = cue.overrides.verses.as_deref().filter(|_| cue.category == ElementCategory::Hymn) {
        for (s, keep) in shown.iter_mut().zip(crate::hymn::verses_kept(doc, v)) {
            *s &= keep;
        }
    }
    // A psalm said side to side: how, before its first verse.
    let sides = crate::sides::Sides::of(doc).filter(|_| cue.category == ElementCategory::Psalm);
    let mut rubric_due = sides.map(|s| s.rubric());
    for (i, b) in doc.blocks.iter().enumerate() {
        if Some(i) == last_break {
            text_at = out.len();
        }
        if !shown[i] {
            continue;
        }
        let was_break = after_break;
        after_break = false;
        match b {
            Block::SlideBreak | Block::OutputBreak { .. } => after_break = true,
            // The music sung before the Gospel: its own heading and, unless
            // the slide has a rubric of its own, how it is sung.
            Block::Heading { text, .. } if text == crate::propers::GOSPEL_MUSIC => {
                out.push(Piece::Line {
                    title: text.clone(),
                    detail: None,
                    incipit: None,
                    reference: None,
                    position: None,
                });
                let slide = doc.blocks[i + 1..].iter().take_while(|b| !matches!(b, Block::SlideBreak));
                let (mut rubric, mut music) = (false, String::new());
                for b in slide {
                    match b {
                        Block::Paragraph { role: Some(r), .. } if r.is_rubric() => rubric = true,
                        Block::Image { src, alt, .. } => music = format!("{src} {alt}"),
                        _ => {}
                    }
                }
                if !rubric {
                    out.push(Piece::Rubric { text: acclamation_rubric(&music).into(), src: None });
                }
            }
            Block::Heading { .. } => {}
            Block::Image { src, alt, .. } => {
                if let Some(path) = resolve(src, cue, root) {
                    out.push(Piece::Image { path, alt: alt.clone(), lines: None });
                }
            }
            Block::Paragraph { on, role, lines } => match role {
                Some(r) if r.is_rubric() => {
                    // A rubric that chose its places is here (`shown`); the
                    // rest by the usual rule.
                    if on.is_some() || script || cue.category != ElementCategory::Psalm {
                        out.push(Piece::Rubric {
                            text: b.plain_text().replace('\n', " "),
                            src: Some(Src { block: i, line: None }),
                        });
                    }
                }
                Some(Role::Custom(n)) if n.chars().next().is_some_and(|c| c.is_ascii_digit()) => {
                    if let Some(text) = rubric_due.take() {
                        out.push(Piece::Rubric { text, src: None });
                    }
                    let new = verse_lines(lines, i, sides.as_ref());
                    match out.last_mut() {
                        // A hymn verse written in two blocks with the same
                        // number (a long verse split for the sanctuary): one
                        // verse, under one number, as on the live stream.
                        Some(Piece::Verse { number, lines: prev, indents, tail: None, .. })
                            if cue.category == ElementCategory::Hymn && number == n =>
                        {
                            let more = verse_indents(n, lines);
                            if !more.is_empty() || !indents.is_empty() {
                                indents.resize(prev.len(), 0);
                                indents.extend(if more.is_empty() { vec![0; new.len()] } else { more });
                            }
                            prev.extend(new);
                        }
                        _ => out.push(Piece::Verse {
                            number: n.clone(),
                            lines: new,
                            indents: verse_indents(n, lines),
                            tail: None,
                            hang: cue.category != ElementCategory::Hymn,
                        }),
                    }
                }
                Some(Role::Custom(a)) if a.eq_ignore_ascii_case("antiphon") || a.eq_ignore_ascii_case("refrain") => {
                    out.push(Piece::Speech {
                        label: None,
                        lines: lines_at(lines, true, i),
                        joins: Vec::new(),
                        indents: indents_of(lines),
                    });
                }
                Some(r) => {
                    let mut new = lines_at(lines, r.is_congregational(), i);
                    // Only the people's parts are bold: never the priest's,
                    // whatever the text was given.
                    if r.is_leader() {
                        new.iter_mut().flatten().for_each(|run| run.bold = false);
                    }
                    // A paragraph the slides split: the same speaker straight
                    // after a slide break runs on in the bulletin and script.
                    match out.last_mut() {
                        Some(Piece::Speech { label: Some(l), lines: prev, joins, indents })
                            if was_break && l == r.label() =>
                        {
                            let more = indents_of(lines);
                            if !more.is_empty() || !indents.is_empty() {
                                indents.resize(prev.len(), 0);
                                indents.extend(if more.is_empty() { vec![0; new.len()] } else { more });
                            }
                            // Prose runs on; text set out in lines (the
                            // Creed) carries on on a new line.
                            let sense = lines.len() > 1 || lines.first().is_some_and(|l| split_indent(l).0 > 0);
                            if !sense {
                                joins.push(prev.len());
                            }
                            prev.extend(new);
                        }
                        _ => out.push(Piece::Speech {
                            label: Some(r.label().to_string()),
                            lines: new,
                            joins: Vec::new(),
                            indents: indents_of(lines),
                        }),
                    }
                }
                None => {
                    if cue.category == ElementCategory::Reading || cue.category == ElementCategory::Gospel {
                        // Reading text: each line a paragraph, except where a
                        // slide carries the one before on.
                        text_slide += 1;
                        for (j, l) in lines.iter().enumerate() {
                            let r = runs_at(l, false, i, j);
                            match out.last_mut() {
                                Some(Piece::Prose { runs: prev }) if j == 0 && continues.contains(&text_slide) => {
                                    prev.push(Run::plain(" "));
                                    prev.extend(r);
                                }
                                _ => out.push(Piece::Prose { runs: r }),
                            }
                        }
                    } else {
                        out.push(Piece::Speech {
                            label: None,
                            lines: lines_at(lines, false, i),
                            joins: Vec::new(),
                            indents: indents_of(lines),
                        });
                    }
                }
            },
        }
    }
    if needs_text(cue) {
        let citation = doc.meta.citation.clone().unwrap_or_default();
        out.insert(text_at.min(out.len()), Piece::MissingText { citation });
    }
    out
}

fn is_reading(cue: &Cue) -> bool {
    matches!(cue.category, ElementCategory::Reading | ElementCategory::Gospel)
}

/// A reading whose scripture text has not been pasted in yet.
pub fn needs_text(cue: &Cue) -> bool {
    is_reading(cue)
        && cue.document().is_some_and(|d| {
            d.meta.citation.as_deref().is_some_and(|c| !c.trim().is_empty())
                && !d.blocks.iter().any(|b| matches!(b, Block::Paragraph { role: None, .. }))
        })
}

fn is_people(p: &Piece) -> bool {
    match p {
        Piece::Speech { label: Some(l), .. } => Role::parse(l).is_congregational(),
        Piece::Speech { label: None, lines, .. } => lines.iter().flatten().all(|r| r.bold || r.text.trim().is_empty()),
        _ => false,
    }
}

fn words(p: &Piece) -> usize {
    match p {
        Piece::Speech { lines, .. } => lines.iter().flatten().map(|r| r.text.split_whitespace().count()).sum(),
        _ => usize::MAX,
    }
}

/// Only what the people say, each with the leader's line before it when that
/// line ("The Lord be with you."), or the end of it when it is long (". . .
/// Therefore we proclaim the mystery of faith:"), so the people know when
/// to answer. A response said after every petition of a litany is printed
/// once, after "At the end of each petition.", with the words every petition
/// ends in (". . . let us pray to the Lord."). When the people have no words
/// (Form II of the Prayers of the People), the rubrics that tell them what to
/// do are printed instead.
fn responses(pieces: Vec<Piece>) -> Vec<Piece> {
    let mut pairs: Vec<(Option<Piece>, Piece)> = Vec::new();
    let mut directions: Vec<Piece> = Vec::new();
    let mut prev: Option<Piece> = None;
    for p in pieces {
        if is_people(&p) {
            pairs.push((prev.take(), p));
        } else if matches!(p, Piece::Speech { .. }) {
            prev = Some(p);
        } else if let Piece::Rubric { text, .. } = &p {
            // A rubric between the leader and the people ("The people
            // stand") doesn't part them; anything else does.
            if text.contains("People") || text.contains("congregation") {
                directions.push(p);
            }
        } else if !matches!(p, Piece::Image { .. }) {
            prev = None;
        }
    }
    if pairs.is_empty() {
        // Only where they answer each bidding: not how a Passion is read.
        let bidden = directions.iter().any(|d| matches!(d, Piece::Rubric { text, .. } if text.contains("bidding")));
        return if bidden { directions } else { Vec::new() };
    }
    let mut out: Vec<Piece> = Vec::new();
    let mut i = 0;
    while i < pairs.len() {
        let (run, call) = match petitions(&pairs[i..]) {
            Some((run, call)) => {
                out.push(Piece::Rubric { text: EACH_PETITION_RUBRIC.into(), src: None });
                (run, Some(call))
            }
            None => (1, pairs[i].0.clone().and_then(lead_in)),
        };
        out.extend(call);
        out.push(pairs[i].1.clone());
        i += run;
    }
    out
}

const EACH_PETITION_RUBRIC: &str = "At the end of each petition.";

/// Before the end of a leader's line whose beginning is left out (kept
/// together on one line by no-break spaces).
const LEFT_OUT: &str = ".\u{a0}.\u{a0}.\u{a0}";

/// The fewest words petitions must all end in to be taken for a litany's.
const CALL_WORDS: usize = 3;

/// How many of the responses from the first on are the same one, said after
/// petitions that are the same or end in the same words, and the call to
/// print before it; `None` when the first stands alone. An "Amen." is never a
/// litany's: collects end alike too.
fn petitions(pairs: &[(Option<Piece>, Piece)]) -> Option<(usize, Piece)> {
    let (Some(first), people) = &pairs[0] else { return None };
    let alike = |same: &dyn Fn(&Piece) -> bool| {
        pairs.iter().take_while(|(l, p)| said(p) == said(people) && l.as_ref().is_some_and(same)).count()
    };
    let same = alike(&|l| said(l) == said(first));
    if said_words(people).trim_end_matches(['.', '!']).eq_ignore_ascii_case("amen") {
        return (same > 1).then(|| lead_in(first.clone())).flatten().map(|call| (same, call));
    }
    let Piece::Speech { label, .. } = first else { return None };
    let text = last_paragraph(first);
    let all: Vec<&str> = text.split_whitespace().collect();
    // Where the words the petitions so far share begin, in the first one.
    let mut from = 0;
    let mut run = 1;
    for (leader, response) in &pairs[1..] {
        let Some(leader @ Piece::Speech { label: l, .. }) = leader else { break };
        if l != label || said(response) != said(people) {
            break;
        }
        let other = last_paragraph(leader);
        let shared = all[from..].iter().rev().zip(other.split_whitespace().rev()).take_while(|(a, b)| *a == b).count();
        let start = all.len() - shared;
        // From a clause, when one begins in the shared words.
        let start = (start..all.len()).find(|&i| i == 0 || ends(all[i - 1], CLAUSE)).unwrap_or(start);
        if start > 0 && all.len() - start < CALL_WORDS {
            break;
        }
        from = start;
        run += 1;
    }
    if same > 1 && same >= run {
        return lead_in(first.clone()).map(|call| (same, call));
    }
    let call = match all.len() - from {
        _ if run == 1 => return None,
        n if n > CUE_WORDS => lead_in(first.clone())?,
        _ if from == 0 => plain_speech(label.clone(), all.join(" ")),
        _ => plain_speech(label.clone(), format!("{LEFT_OUT}{}", all[from..].join(" "))),
    };
    Some((run, call))
}

/// The most of a leader's line printed before the people's response.
const CUE_WORDS: usize = 16;

/// How the music before the Gospel is sung: an Alleluia, or in Lent (music
/// whose file or name says so) the Gospel Acclamation without one.
fn acclamation_rubric(music: &str) -> &'static str {
    if music.to_lowercase().contains("lent") {
        "All stand, as you are able. The Gospel Acclamation is introduced by the Cantor and then repeated by the People."
    } else {
        "All stand, as you are able. The Responsorial Alleluia is introduced by the Cantor and then repeated by the People."
    }
}

/// The music sung before a Gospel ("Gospel Acclamation", how it is sung,
/// the music), printed before the Gospel's own title, and the rest.
fn split_acclamation(pieces: Vec<Piece>) -> (Vec<Piece>, Vec<Piece>) {
    let starts = matches!(pieces.first(), Some(Piece::Line { title, .. }) if title == crate::propers::GOSPEL_MUSIC);
    let n = if starts {
        1 + pieces[1..].iter().take_while(|p| matches!(p, Piece::Rubric { .. } | Piece::Image { .. })).count()
    } else {
        0
    };
    let mut pieces = pieces;
    let rest = pieces.split_off(n);
    (pieces, rest)
}

/// The leader's line before a response: all of it when short, else, after
/// ". . .", its last sentence, or as much of that as fits in [`CUE_WORDS`] from
/// a clause (". . . who for ever sing this hymn to proclaim the glory of your
/// Name:").
fn lead_in(p: Piece) -> Option<Piece> {
    if words(&p) <= CUE_WORDS {
        return Some(p);
    }
    let text = last_paragraph(&p);
    let Piece::Speech { label, .. } = p else { return None };
    let all: Vec<&str> = text.split_whitespace().collect();
    let sentence = (1..all.len()).rev().find(|&i| ends(all[i - 1], SENTENCE)).unwrap_or(0);
    let fits = |i: usize| all.len() - i <= CUE_WORDS;
    // The last sentence if it fits, else the most of it from a clause.
    let from = if fits(sentence) {
        sentence
    } else {
        (sentence + 1..all.len())
            .find(|&i| fits(i) && ends(all[i - 1], CLAUSE))
            .unwrap_or(all.len() - CUE_WORDS * 3 / 4)
    };
    Some(plain_speech(label, format!("{LEFT_OUT}{}", all[from..].join(" "))))
}

const SENTENCE: &[char] = &['.', '!', '?'];
const CLAUSE: &[char] = &['.', '!', '?', ';', ':', ','];

/// Whether a word ends a sentence or clause, a closing quote or bracket
/// allowed after the mark.
fn ends(word: &str, marks: &[char]) -> bool {
    word.trim_end_matches(['"', '\'', '”', '’', ')']).ends_with(marks)
}

/// The words of a speech's last paragraph: from its last line not run on
/// (nor empty, with nothing after it).
fn last_paragraph(p: &Piece) -> String {
    let Piece::Speech { lines, joins, .. } = p else { return String::new() };
    let start = (0..lines.len())
        .rev()
        .find(|&i| !joins.contains(&i) && lines[i..].iter().flatten().any(|r| !r.text.trim().is_empty()))
        .unwrap_or(0);
    join_lines(&lines[start..])
}

fn said_words(p: &Piece) -> String {
    match p {
        Piece::Speech { lines, .. } => join_lines(lines).trim().to_string(),
        _ => String::new(),
    }
}

fn join_lines(lines: &[Vec<Run>]) -> String {
    lines.iter().map(|l| l.iter().map(|r| r.text.as_str()).collect::<String>()).collect::<Vec<_>>().join(" ")
}

fn plain_speech(label: Option<String>, text: String) -> Piece {
    Piece::Speech {
        label,
        lines: vec![vec![Run { text, bold: false, italic: false, color: None, src: None }]],
        joins: Vec::new(),
        indents: Vec::new(),
    }
}

/// Speaker, then each run's text and weight, to compare what is said wherever
/// it stands in the item; `None` for anything but speech.
fn said(p: &Piece) -> Option<String> {
    let Piece::Speech { label, lines, .. } = p else { return None };
    let runs = lines.iter().flatten().map(|r| format!("{}{}{}", u8::from(r.bold), u8::from(r.italic), r.text.trim()));
    Some(std::iter::once(label.clone().unwrap_or_default()).chain(runs).collect::<Vec<_>>().join("\n"))
}

fn title_line(cue: &Cue, style: BulletinStyle) -> Piece {
    let work = work_title(cue);
    Piece::Line {
        title: cue.title.clone(),
        detail: scripture(cue),
        incipit: match style {
            BulletinStyle::Reference => work.or_else(|| incipit(cue)),
            BulletinStyle::Title => work,
            _ => work,
        },
        reference: reference(cue),
        position: position(cue),
    }
}

fn entry(cue: &Cue, style: BulletinStyle, script: bool, root: Option<&Path>) -> Entry {
    let mut pieces = Vec::new();
    match style {
        BulletinStyle::Hidden => {}
        BulletinStyle::Reference | BulletinStyle::Title => pieces.push(title_line(cue, style)),
        BulletinStyle::Full | BulletinStyle::Responses => {
            // The music before a Gospel comes ahead of the Gospel's title.
            let (acclamation, rest) = split_acclamation(body(cue, script, root));
            pieces.extend(acclamation);
            pieces.push(Piece::Line {
                title: cue.title.clone(),
                detail: scripture(cue),
                incipit: work_title(cue),
                reference: reference(cue),
                position: position(cue),
            });
            pieces.extend(if style == BulletinStyle::Full { rest } else { responses(rest) });
        }
    }
    Entry { cue: Some(cue.id.clone()), style, pieces }
}

/// The Word file for the bulletin's back page: the service's own, if its
/// file is there, else the parish's; none if the service says so.
fn back_page(service: &Service, parish: &ParishInfo) -> Option<PathBuf> {
    if service.no_back_page {
        return None;
    }
    service
        .back_page
        .as_deref()
        .and_then(|v| crate::portable::resolve(v, service.library_root.as_deref()))
        .filter(|p| p.is_file())
        .or_else(|| parish.back_page.clone())
}

/// The congregation's bulletin for a service.
pub fn bulletin(service: &Service, parish: &ParishInfo) -> Doc {
    // The service's own paper (from its regular service), else the parish's.
    let parish = &ParishInfo {
        paper: service.paper.unwrap_or(parish.paper),
        back_page: back_page(service, parish),
        ..parish.clone()
    };
    let entries = prelude_entry(service, false)
        .into_iter()
        .chain(
            service
                .cues
                .iter()
                .map(|cue| {
                    let cue = &with_preface(cue, service);
                    let mut e = entry(cue, style_of(cue), false, service.library_root.as_deref());
                    presider_labels(&mut e.pieces, service);
                    speaker_labels(&mut e.pieces, parish.speaker_labels);
                    e
                })
                .filter(|e| e.style != BulletinStyle::Hidden),
        )
        .chain(postlude_entry(service, false))
        .collect();
    Doc {
        kind: DocKind::Bulletin,
        cover: cover(service, parish),
        entries,
        back: Some(parish.clone()),
        fonts: Fonts::of(Some(service), parish),
    }
}

/// The style an item has in the website bulletin unless chosen there: every
/// word, whatever the printed bulletin does (online, nobody has the Prayer
/// Book or hymnal to hand). Items shown only on the screens stay out, and
/// the sermon and announcements, which have no text to give, keep their
/// title.
pub fn web_default(cue: &Cue) -> BulletinStyle {
    match default_style(cue) {
        BulletinStyle::Hidden => BulletinStyle::Hidden,
        _ if matches!(cue.category, ElementCategory::Homily | ElementCategory::Announcements) => BulletinStyle::Title,
        _ if cue.document().is_none() => BulletinStyle::Title,
        _ => BulletinStyle::Full,
    }
}

/// The style an item has in the website bulletin: its own if chosen, else
/// in full ([`web_default`]).
pub fn web_style_of(cue: &Cue) -> BulletinStyle {
    cue.overrides.web.unwrap_or_else(|| web_default(cue))
}

/// The bulletin for the parish's website: as the printed one, with each
/// item as chosen for the website ([`web_style_of`]).
pub fn web(service: &Service, parish: &ParishInfo) -> Doc {
    let entries = prelude_entry(service, false)
        .into_iter()
        .chain(
            service
                .cues
                .iter()
                .map(|cue| {
                    let cue = &with_preface(cue, service);
                    let mut e = entry(cue, web_style_of(cue), false, service.library_root.as_deref());
                    presider_labels(&mut e.pieces, service);
                    speaker_labels(&mut e.pieces, parish.speaker_labels);
                    e
                })
                .filter(|e| e.style != BulletinStyle::Hidden),
        )
        .chain(postlude_entry(service, false))
        .collect();
    // (In the site's own font.)
    Doc {
        kind: DocKind::Web,
        cover: cover(service, parish),
        entries,
        back: Some(parish.clone()),
        fonts: Fonts::default(),
    }
}

/// The style an item has in the script unless the plan says otherwise:
/// every word, except what has no words to print (announcements, a video,
/// a hymn not chosen yet or named only by its number).
pub fn script_default(cue: &Cue) -> BulletinStyle {
    let doc = cue.document();
    match &cue.content {
        CueContent::Announcements { .. } => BulletinStyle::Title,
        _ if doc.is_some_and(|d| d.meta.screen_only()) => BulletinStyle::Title,
        _ if cue.category == ElementCategory::Hymn
            && !doc.is_some_and(|d| {
                d.meta.extra(HYMN_IMAGE).is_some_and(|v| !v.trim().is_empty())
                    || d.blocks.iter().any(|b| {
                        matches!(b, Block::Image { .. })
                            || matches!(b, Block::Paragraph { role, .. } if !role.as_ref().is_some_and(Role::is_rubric))
                    })
            }) =>
        {
            BulletinStyle::Title
        }
        _ => BulletinStyle::Full,
    }
}

/// The style an item has in the script: a hymn's can be chosen, as in the
/// bulletin (its words, a picture of it, its line only, or left out).
pub fn script_style_of(cue: &Cue) -> BulletinStyle {
    match cue.overrides.script {
        Some(s) if cue.category == ElementCategory::Hymn => s,
        _ => script_default(cue),
    }
}

/// One item alone, as the bulletin prints it in full or the script prints
/// it, without a cover: the Library's preview.
pub fn item_html(cue: &Cue, kind: DocKind, root: Option<&Path>, fonts: Fonts) -> String {
    let script = kind == DocKind::Script;
    let style = if script { script_style_of(cue) } else { BulletinStyle::Full };
    let doc = Doc { kind, cover: Cover::plain(""), entries: vec![entry(cue, style, script, root)], back: None, fonts };
    let html = to_html(&doc);
    // No cover for one item.
    match (html.find("<header class=\"cover\">"), html.find("</header>")) {
        (Some(a), Some(b)) if a < b => format!("{}{}", &html[..a], &html[b + "</header>".len()..]),
        _ => html,
    }
}

/// The officiant's script: every word of every item, rubrics included, the
/// Great Thanksgiving starting a new page.
pub fn script(service: &Service, parish: &ParishInfo) -> Doc {
    let mut entries: Vec<Entry> = prelude_entry(service, true).into_iter().collect();
    for cue in &service.cues {
        let style = script_style_of(cue);
        if style == BulletinStyle::Hidden {
            continue;
        }
        let mut e = entry(&with_preface(cue, service), style, true, service.library_root.as_deref());
        if cue.category == ElementCategory::EucharisticPrayer
            && !entries.iter().any(|x: &Entry| x.pieces.contains(&Piece::PageBreak))
        {
            e.pieces.insert(0, Piece::PageBreak);
        }
        presider_labels(&mut e.pieces, service);
        speaker_labels(&mut e.pieces, parish.speaker_labels);
        entries.push(e);
    }
    entries.extend(postlude_entry(service, true));
    // The script's cover never has a page to itself.
    let mut cover = cover(service, parish);
    if cover.layout.is_title_page() {
        cover.layout = CoverLayout::Above;
    }
    // Nor the words around the bulletin's picture.
    (cover.above, cover.caption) = (None, None);
    Doc { kind: DocKind::Script, cover, entries, back: None, fonts: Fonts::of(Some(service), parish) }
}

// ---------------------------------------------------------------------------
// Editing in the preview
// ---------------------------------------------------------------------------

/// A change typed into the bulletin or script preview, to one line of an item.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum LineEdit {
    /// Replace the line's text.
    Set { spans: Vec<Span> },
    /// Enter: the line keeps `spans`, and `rest` becomes a new line after it.
    Split { spans: Vec<Span>, rest: Vec<Span> },
    /// Backspace at the start of a line: join it onto the line before.
    JoinPrevious,
    /// Remove the line (its block too, if it was the last line).
    Remove,
}

/// Joins neighbouring spans with the same formatting; turns non-breaking
/// spaces (from typing in the browser) into spaces.
/// A psalm's half-verse mark stays with the word before it (a no-break
/// space), so a long line never wraps to leave the "*" alone on the next
/// line. (Edits in the preview turn it back into a space: see [`tidy`].)
fn keep_asterisks(mut lines: Vec<Vec<Run>>) -> Vec<Vec<Run>> {
    for line in &mut lines {
        let n = line.len();
        for k in 0..n {
            let text = &mut line[k].text;
            if text.ends_with(" *") {
                let at = text.len() - 2;
                text.replace_range(at..at + 1, "\u{a0}");
            } else if text.trim() == "*" && k > 0 && line[k - 1].text.ends_with(' ') {
                let prev = &mut line[k - 1].text;
                prev.pop();
                prev.push('\u{a0}');
                // (The "*" run itself starts with no space now.)
                let t = line[k].text.trim_start().to_string();
                line[k].text = t;
            }
        }
    }
    lines
}

fn tidy(spans: Vec<Span>) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    for mut s in spans {
        s.text = s.text.replace('\u{a0}', " ").replace(['\n', '\r'], " ");
        if s.text.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.bold == s.bold && last.italic == s.italic => last.text.push_str(&s.text),
            _ => out.push(s),
        }
    }
    out
}

/// A line of the bulletin's header, typed into in the preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoverLine {
    Title,
    Day,
    When,
    Caption,
    Above,
}

/// Sets a line of the header for this service. Cleared, or typed as it
/// would be anyway, the title, day and date go back to the usual ones; the
/// words above and under the picture, cleared, are taken off.
pub fn set_cover_line(service: &mut Service, parish: &ParishInfo, line: CoverLine, text: &str) {
    let tidy = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    if matches!(line, CoverLine::Caption | CoverLine::Above) {
        let lines: Vec<String> = text.lines().map(tidy).filter(|l| !l.is_empty()).collect();
        let words = (!lines.is_empty()).then(|| lines.join("\n"));
        match line {
            CoverLine::Above => service.cover_above = words,
            _ => service.cover_caption = words,
        }
        return;
    }
    let field = |s: &mut Service, v: Option<String>| match line {
        CoverLine::Title => s.liturgy = v,
        CoverLine::Day => s.cover_day = v,
        _ => s.cover_when = v,
    };
    field(service, None);
    let usual = cover(service, parish);
    let usual = match line {
        CoverLine::Title => Some(usual.title),
        CoverLine::Day => usual.day,
        _ => usual.when,
    };
    let text = tidy(text);
    if !text.is_empty() && usual.as_deref() != Some(text.as_str()) {
        field(service, Some(text));
    }
}

/// Applies an edit from the preview to an item's document.
pub fn edit_line(
    doc: &LiturgyDocument,
    block: usize,
    line: Option<usize>,
    edit: LineEdit,
) -> Result<LiturgyDocument, String> {
    // A reading's verse numbers are not in the preview: they are put back.
    let reading = matches!(doc.meta.effective_category(), ElementCategory::Reading | ElementCategory::Gospel);
    let mut doc = doc.clone();
    let stale = || "the item changed while you were typing: try again".to_string();
    let Some(Block::Paragraph { lines, .. }) = doc.blocks.get_mut(block) else { return Err(stale()) };
    let mut remove_block = false;
    match (line, edit) {
        // A rubric: the whole block as one line.
        (None, LineEdit::Set { spans } | LineEdit::Split { spans, .. }) => *lines = vec![tidy(spans)],
        (None, LineEdit::Remove) => remove_block = true,
        (None, LineEdit::JoinPrevious) => {}
        (Some(j), edit) => {
            if j >= lines.len() {
                return Err(stale());
            }
            match edit {
                // The preview shows indents, not tabs: keep the line's.
                LineEdit::Set { spans } => {
                    let (indent, old) = split_indent(&lines[j]);
                    let mut spans = tidy(spans);
                    if reading {
                        crate::bible::restore_verse_numbers(&old, &mut spans);
                    }
                    lines[j] = with_indent(&spans, indent);
                }
                LineEdit::Split { spans, rest } => {
                    let (indent, old) = split_indent(&lines[j]);
                    let (mut spans, rest) = (tidy(spans), tidy(rest));
                    if reading {
                        // Both halves together, with the space between them.
                        let at = spans.len();
                        spans.push(Span::plain(" "));
                        spans.extend(rest);
                        crate::bible::restore_verse_numbers(&old, &mut spans);
                        let rest = spans.split_off(at + 1);
                        spans.truncate(at);
                        lines[j] = with_indent(&spans, indent);
                        lines.insert(j + 1, with_indent(&rest, indent));
                        return Ok(doc);
                    }
                    lines[j] = with_indent(&spans, indent);
                    lines.insert(j + 1, with_indent(&rest, indent));
                }
                LineEdit::JoinPrevious if j > 0 => {
                    let cur = split_indent(&lines.remove(j)).1;
                    let mut joined = std::mem::take(&mut lines[j - 1]);
                    joined.extend(cur);
                    lines[j - 1] = tidy(joined);
                }
                // At the start of a slide's part: an empty line left at the
                // end of the part before it goes.
                LineEdit::JoinPrevious => {
                    let before = doc.blocks[..block].iter_mut().rev().find(|b| !matches!(b, Block::SlideBreak));
                    if let Some(Block::Paragraph { lines, .. }) = before {
                        if lines.len() > 1 && lines.last().is_some_and(|l| is_blank_line(l)) {
                            lines.pop();
                        }
                    }
                }
                LineEdit::Remove => {
                    lines.remove(j);
                    remove_block = lines.is_empty();
                }
            }
        }
    }
    if remove_block {
        doc.blocks.remove(block);
        doc.blocks.dedup_by(|a, b| matches!(a, Block::SlideBreak) && matches!(b, Block::SlideBreak));
    }
    Ok(doc)
}

// ---------------------------------------------------------------------------
// HTML (the preview, and later the web bulletin)
// ---------------------------------------------------------------------------

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Runs as HTML; consecutive runs from the same line of the item go in one
/// `<span data-src="block:line">` that the preview makes editable.
fn html_runs(rs: &[Run]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < rs.len() {
        let src = rs[i].src;
        let mut j = i;
        while j < rs.len() && rs[j].src == src {
            j += 1;
        }
        let inner = html_plain_runs(&rs[i..j]);
        match src {
            Some(s) => out.push_str(&format!("<span class=\"ed\" data-src=\"{}\">{inner}</span>", src_attr(s))),
            None => out.push_str(&inner),
        }
        i = j;
    }
    out
}

/// Lines each on its own (indented, hanging) line; `joins` run on.
fn html_lines(lines: &[Vec<Run>], joins: &[usize], indents: &[usize]) -> String {
    let mut body = String::new();
    for (k, l) in lines.iter().enumerate() {
        if k > 0 && joins.contains(&k) {
            body.push(' ');
            body.push_str(&html_runs(l));
            continue;
        }
        if k > 0 {
            body.push_str("</span>");
        }
        let n = indents.get(k).copied().unwrap_or(0);
        body.push_str(&format!("<span class=\"ln\" style=\"--in:{n}\">"));
        body.push_str(&html_runs(l));
    }
    if !lines.is_empty() {
        body.push_str("</span>");
    }
    body
}

fn src_attr(s: Src) -> String {
    match s.line {
        Some(l) => format!("{}:{l}", s.block),
        None => s.block.to_string(),
    }
}

fn html_plain_runs(rs: &[Run]) -> String {
    rs.iter()
        .map(|r| {
            let mut t = escape(&r.text);
            if r.italic {
                t = format!("<i>{t}</i>");
            }
            if r.bold {
                t = format!("<b>{t}</b>");
            }
            if let Some(c) = r.color {
                t = format!("<span style=\"color:{c}\">{t}</span>");
            }
            t
        })
        .collect()
}

/// A picture of music as its lines, each a window on the same picture, one
/// close under another.
fn music_lines_html(path: &Path, alt: &str, l: &MusicLines) -> String {
    let rows = l.rows();
    let last = rows.len() - 1;
    let mut h = String::new();
    for (i, (from, to)) in rows.into_iter().enumerate() {
        h.push_str(&format!(
            "<p class=\"music part{}{}\" data-part=\"{i}\"><span class=\"music-line\" style=\"width:{w}px;aspect-ratio:{w}/{tall};--shape:{:.5}\">\
<img data-path=\"{}\" alt=\"{}\" style=\"top:{:.4}%\"></span></p>",
            if i == 0 { " first" } else { "" },
            if i == last { " last" } else { "" },
            f64::from(l.width) / f64::from(l.height),
            escape(&path.to_string_lossy()),
            // Read out once.
            if i == 0 { escape(alt) } else { String::new() },
            -100.0 * f64::from(from) / f64::from(to - from),
            w = l.width,
            tall = to - from,
        ));
    }
    h
}

/// The document as HTML (body content only; styles in ui/css/bulletin.css).
/// Pictures carry their file path in `data-path` for the app to load.
pub fn to_html(doc: &Doc) -> String {
    let mut h = String::new();
    let kind = match doc.kind {
        DocKind::Bulletin => "bulletin",
        DocKind::Script => "script",
        DocKind::Web => "web",
    };
    let paper = match (&doc.kind, &doc.back) {
        (DocKind::Bulletin, Some(p)) => format!(" paper-{}", p.paper.key()),
        (DocKind::Bulletin, None) => format!(" paper-{}", BulletinPaper::default().key()),
        _ => String::new(),
    };
    h.push_str(&format!("<article class=\"doc {kind}{paper}\"{}>", doc.fonts.attributes()));
    // Cover
    let c = &doc.cover;
    let layout = if c.logo.is_some() { c.layout } else { CoverLayout::Above };
    let picture = |class: &str| {
        c.logo
            .as_ref()
            .map(|l| format!("<img class=\"{class}\" data-path=\"{}\" alt=\"\">", escape(&l.to_string_lossy())))
            .unwrap_or_default()
    };
    let mut titles = format!("<h1>{}</h1>", escape(&c.title));
    if let Some(d) = &c.day {
        titles.push_str(&format!("<p class=\"day\">{}</p>", escape(d)));
    }
    if let Some(w) = &c.when {
        titles.push_str(&format!("<p class=\"when\">{}</p>", escape(w)));
    }
    // The words above the picture, and its caption (none without a picture).
    let words = |class: &str, t: Option<&str>| {
        t.map(|t| format!("<p class=\"{class}\">{}</p>", t.lines().map(escape).collect::<Vec<_>>().join("<br>")))
            .unwrap_or_default()
    };
    let above = words("cover-above", c.above.as_deref());
    let caption = words("cover-caption", c.caption.as_deref().filter(|_| c.logo.is_some()));
    match layout {
        CoverLayout::Above => {
            h.push_str(&format!("<header class=\"cover\">{above}{}{caption}{titles}</header>", picture("logo")))
        }
        // The picture as tall as the titles: their height in ems (the
        // title on one line; the preview measures it again once drawn).
        CoverLayout::Beside => {
            let lines = usize::from(c.day.is_some()) + usize::from(c.when.is_some());
            let em = 3.1 + 1.7 * lines as f32;
            h.push_str(&format!(
                "<header class=\"cover beside\">{above}<div class=\"cover-side\"><div class=\"cover-pic\" style=\"height:{em:.1}em\">{}</div>{caption}</div><div class=\"titles\">{titles}</div></header>",
                picture("logo")
            ));
        }
        // The page to itself: the picture at the left, the page's height,
        // the titles centred beside it.
        CoverLayout::TitlePage | CoverLayout::TitlePageTop => {
            let side = format!(
                "<div class=\"cover-side\"><div class=\"cover-pic\">{}</div>{caption}</div>",
                picture("cover-art")
            );
            let class = match layout {
                CoverLayout::TitlePage => "left".to_string(),
                _ => format!("top size-{}", c.size.key()),
            };
            h.push_str(&format!(
                "<header class=\"cover title-page {class}\">{above}{side}<div class=\"titles\">{titles}</div></header>"
            ));
            h.push_str("<hr class=\"page-break\">");
        }
    }
    for e in &doc.entries {
        let cue = e.cue.as_deref().map(|c| format!(" data-cue=\"{}\"", escape(c))).unwrap_or_default();
        h.push_str(&format!("<section class=\"entry {}\"{cue}>", e.style.key()));
        for p in &e.pieces {
            match p {
                Piece::Section { text } => h.push_str(&format!("<h2>{}</h2>", escape(text))),
                Piece::Line { title, detail, incipit, reference, position } => {
                    h.push_str("<p class=\"line\"><span class=\"lead\">");
                    h.push_str(&format!("<b class=\"ed-title\">{}</b>", escape(title)));
                    if let Some(d) = detail {
                        h.push_str(&format!(" <span class=\"detail\">{}</span>", escape(d)));
                    }
                    if let Some(i) = incipit {
                        h.push_str(&format!(" <i>{}</i>", escape(i)));
                    }
                    h.push_str("</span>");
                    if let Some(r) = reference {
                        h.push_str(&format!("<span class=\"ref\">{}</span>", escape(r)));
                    }
                    if let Some(pos) = position {
                        h.push_str(&format!("<span class=\"pos\">{}</span>", escape(pos)));
                    }
                    h.push_str("</p>");
                }
                Piece::Rubric { text, src } => match src {
                    Some(s) => h.push_str(&format!(
                        "<p class=\"rubric\"><span class=\"ed\" data-src=\"{}\">{}</span></p>",
                        src_attr(*s),
                        escape(text)
                    )),
                    None => h.push_str(&format!("<p class=\"rubric\">{}</p>", escape(text))),
                },
                Piece::Speech { label, lines, joins, indents } => {
                    h.push_str("<div class=\"speech\">");
                    h.push_str(&format!("<span class=\"who\">{}</span>", escape(label.as_deref().unwrap_or(""))));
                    let body = if indents.is_empty() {
                        let mut body = String::new();
                        for (k, l) in lines.iter().enumerate() {
                            if k > 0 {
                                body.push_str(if joins.contains(&k) { " " } else { "<br>" });
                            }
                            body.push_str(&html_runs(l));
                        }
                        body
                    } else {
                        html_lines(lines, joins, indents)
                    };
                    h.push_str(&format!("<span class=\"said\">{body}</span></div>"));
                }
                Piece::Verse { number, lines, indents, tail, hang } => {
                    let mut body = html_lines(lines, &[], indents);
                    // At the end of the last line, at the right margin.
                    if let Some(t) = tail {
                        if let Some(at) = body.rfind("</span>") {
                            body.insert_str(at, &format!("<b class=\"tail\">{}</b>", escape(t)));
                        }
                    }
                    h.push_str(&format!(
                        "<div class=\"verse{}\"><span class=\"num\">{}</span><span class=\"said\">{body}</span></div>",
                        if *hang { "" } else { " level" },
                        escape(number)
                    ));
                }
                Piece::Prose { runs } => h.push_str(&format!("<p class=\"prose\">{}</p>", html_runs(runs))),
                Piece::Image { path, alt, lines: Some(l) } => h.push_str(&music_lines_html(path, alt, l)),
                Piece::Image { path, alt, lines: None } => h.push_str(&format!(
                    "<p class=\"music\"><img data-path=\"{}\" alt=\"{}\"></p>",
                    escape(&path.to_string_lossy()),
                    escape(alt)
                )),
                Piece::MissingText { citation } => h.push_str(&format!(
                    "<p class=\"missing\" data-missing=\"{}\">[The text of {} goes here. Add it with Reading texts\u{2026}]</p>",
                    escape(citation),
                    escape(citation)
                )),
                Piece::PageBreak => h.push_str("<hr class=\"page-break\">"),
            }
        }
        h.push_str("</section>");
    }
    // A back page from a Word file, drawn near enough.
    if let Some(file) = doc.back.as_ref().and_then(|p| p.back_page.as_ref()).filter(|_| doc.kind == DocKind::Bulletin) {
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let page = std::fs::read(file)
            .map_err(|e| e.to_string())
            .and_then(|b| crate::backpage::preview_html(&b))
            .unwrap_or_else(|e| {
                format!("<p class=\"missing\">Couldn\u{2019}t read {}: {}</p>", escape(&name), escape(&e))
            });
        h.push_str(&format!(
            "<footer class=\"back from-word\" data-file=\"{}\" title=\"The back page, from {}: edit it in Word\">{page}</footer></article>",
            escape(&name),
            escape(&name)
        ));
        return h;
    }
    if let Some(p) = &doc.back {
        h.push_str("<footer class=\"back\">");
        if !p.welcome.trim().is_empty() {
            h.push_str("<h2>To Our Visitors and Guests\u{2026}</h2>");
            for para in p.welcome.split("\n\n").filter(|x| !x.trim().is_empty()) {
                h.push_str(&format!("<p>{}</p>", escape(para.trim())));
            }
        }
        h.push_str("<div class=\"contact\">");
        if let Some(logo) = &p.logo {
            h.push_str(&format!("<img class=\"logo\" data-path=\"{}\" alt=\"\">", escape(&logo.to_string_lossy())));
        }
        for (cls, v) in [("name", &p.name), ("place", &p.place)] {
            if !v.trim().is_empty() {
                h.push_str(&format!("<p class=\"{cls}\">{}</p>", escape(v.trim())));
            }
        }
        for v in [&p.address, &p.phone, &p.website, &p.email] {
            for line in v.lines().filter(|l| !l.trim().is_empty()) {
                h.push_str(&format!("<p>{}</p>", escape(line.trim())));
            }
        }
        if !p.licence.trim().is_empty() {
            h.push_str(&format!("<p class=\"licence\">{}</p>", escape(p.licence.trim())));
        }
        h.push_str("</div></footer>");
    }
    h.push_str("</article>");
    h
}

// ---------------------------------------------------------------------------
// The website bulletin
// ---------------------------------------------------------------------------

/// The class the website bulletin's HTML and styles live under, so the
/// site's theme and the bulletin leave each other alone.
pub const WEB_CLASS: &str = "episco-bulletin";

/// The website bulletin's styles: one column that reads well on a phone,
/// in the site's own font and colours.
const WEB_CSS: &str = "\
.episco-bulletin{max-width:42em;margin:0 auto;line-height:1.5;text-align:left}\
.episco-bulletin *{box-sizing:border-box}\
.episco-bulletin div,.episco-bulletin p,.episco-bulletin h1,.episco-bulletin h2{background:none;border:0;padding:0;margin:0;color:inherit;font-size:inherit;line-height:inherit;letter-spacing:normal;text-transform:none}\
.episco-bulletin .cover{display:block;text-align:center;margin:0 0 2em;padding-bottom:1.2em;border-bottom:1px solid rgba(128,128,128,.35)}\
.episco-bulletin .cover h1{font-size:1.9em;line-height:1.2;margin:0 0 .3em;font-weight:normal}\
.episco-bulletin .cover p{margin:.2em 0;font-size:1.1em}\
.episco-bulletin .cover .when{font-style:italic}\
.episco-bulletin img.logo{display:block;max-width:min(60%,220px);height:auto;margin:0 auto 1em}\
.episco-bulletin .cover-above{flex:0 0 100%}\
.episco-bulletin .cover.beside{display:flex;flex-wrap:wrap;align-items:center;gap:1em}\
.episco-bulletin .cover.beside .cover-side{flex:none;max-width:35%}\
.episco-bulletin .cover.beside img.logo{height:100%;width:auto;max-width:100%;object-fit:contain;margin:0}\
.episco-bulletin .cover.beside .titles{flex:1;min-width:0}\
.episco-bulletin .cover.title-page.left{display:flex;flex-wrap:wrap;align-items:center;gap:1em}\
.episco-bulletin .cover.title-page.left .cover-side{flex:none;max-width:45%}\
.episco-bulletin .cover-caption{font-style:italic;font-size:1.25em;text-align:center;margin:.5em 0 0}\
.episco-bulletin .cover.top .cover-caption{margin-bottom:1em}\
.episco-bulletin .cover.title-page.left .titles{flex:1;min-width:0}\
.episco-bulletin img.cover-art{display:block;max-width:100%;max-height:85vh;height:auto;margin:0 auto}\
.episco-bulletin .cover.top.size-small img.cover-art{max-height:30vh}\
.episco-bulletin .cover.top.size-medium img.cover-art{max-height:45vh}\
.episco-bulletin .cover.top.size-large img.cover-art{max-height:60vh}\
.episco-bulletin h2{font-size:1.15em;font-weight:normal;font-variant:small-caps;letter-spacing:.04em;text-align:center;margin:1.6em 0 .5em}\
.episco-bulletin .entry{margin:0 0 .4em}\
.episco-bulletin .line{display:flex;flex-wrap:wrap;justify-content:space-between;column-gap:1em;margin:1.1em 0 .35em}\
.episco-bulletin .line .ref{white-space:nowrap;margin-left:auto}\
.episco-bulletin .line i,.episco-bulletin .line .detail{margin-left:.3em}\
.episco-bulletin .rubric{font-style:italic;margin:.3em 0;opacity:.85}\
.episco-bulletin .speech,.episco-bulletin .verse{display:grid;grid-template-columns:6.5em 1fr;column-gap:.6em;margin:0 0 .45em}\
.episco-bulletin .verse{grid-template-columns:2em 1fr}\
.episco-bulletin .who{font-style:italic}\
.episco-bulletin .said .ln{display:block;padding-left:calc((var(--in,0) + 1) * 1.2em);text-indent:-1.2em}\
.episco-bulletin .verse.level .said .ln{padding-left:calc(var(--in,0) * 1.2em);text-indent:0}\
.episco-bulletin .verse .tail{float:right;padding-left:1em;text-indent:0}\
.episco-bulletin .prose{margin:0 0 .6em}\
.episco-bulletin .music{text-align:center;margin:.5em 0}\
.episco-bulletin .music img{max-width:100%;height:auto}\
.episco-bulletin .back{display:block;margin-top:2.5em;padding-top:1.2em;border-top:1px solid rgba(128,128,128,.35)}\
.episco-bulletin .back>p{margin:0 0 .6em}\
.episco-bulletin .back .contact{display:block;text-align:center;margin-top:1.5em}\
.episco-bulletin .back .contact p{margin:.1em 0}\
.episco-bulletin .back .name{font-weight:bold}\
.episco-bulletin .back .licence{font-size:.85em;margin-top:1em}\
@media (max-width:600px){\
.episco-bulletin .speech{grid-template-columns:1fr}\
.episco-bulletin .speech .who:empty{display:none}\
.episco-bulletin .cover h1{font-size:1.6em}}";

/// `&amp;` and the rest back to the characters [`escape`] replaced.
fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// The value of attribute `name` in a tag, and where the whole
/// ` name="…"` is.
fn attr(tag: &str, name: &str) -> Option<(String, std::ops::Range<usize>)> {
    let key = format!(" {name}=\"");
    let start = tag.find(&key)?;
    let from = start + key.len();
    let end = from + tag[from..].find('"')?;
    Some((tag[from..end].to_string(), start..end + 1))
}

/// The bulletin as one piece of HTML for a website (e.g. a Squarespace Code
/// Block): its styles with it, under [`WEB_CLASS`]; each picture as
/// `image(path, logo)` gives it (a `data:` URL; `None` leaves it out), the
/// cover picture only once (the back page leaves out the same logo); and nothing that belongs to the
/// preview (what can be edited or clicked, the places for readings still to
/// be added).
pub fn to_web_html(doc: &Doc, mut image: impl FnMut(&Path, bool) -> Option<String>) -> String {
    let html = to_html(doc);
    let mut out = String::with_capacity(html.len() + WEB_CSS.len() + 64);
    out.push_str(&format!("<div class=\"{WEB_CLASS}\"><style>{WEB_CSS}</style>"));
    let mut rest = html.as_str();
    // The cover's picture, once: the back page's logo is left out when it
    // is the same picture.
    let mut pictures_shown: Vec<String> = Vec::new();
    while let Some(lt) = rest.find('<') {
        out.push_str(&rest[..lt]);
        let Some(gt) = rest[lt..].find('>') else {
            rest = &rest[lt..];
            break;
        };
        let mut tag = rest[lt..lt + gt + 1].to_string();
        rest = &rest[lt + gt + 1..];
        if tag.starts_with("<hr class=\"page-break\"") {
            continue;
        }
        if tag.starts_with("<p class=\"missing\"") {
            rest = rest.find("</p>").map(|e| &rest[e + 4..]).unwrap_or("");
            continue;
        }
        for name in ["data-src", "data-cue", "data-missing"] {
            if let Some((_, at)) = attr(&tag, name) {
                tag.replace_range(at, "");
            }
        }
        // Plain blocks: a site's theme styles <header>, <footer>, <section>…
        for name in ["article", "header", "footer", "section"] {
            if tag.starts_with(&format!("<{name} ")) || tag == format!("<{name}>") {
                tag.replace_range(1..1 + name.len(), "div");
            } else if tag == format!("</{name}>") {
                tag = "</div>".into();
            }
        }
        if tag.starts_with("<img") {
            let logo = tag.starts_with("<img class=\"logo\"");
            let cover = logo || tag.starts_with("<img class=\"cover-art\"");
            let Some((path, at)) = attr(&tag, "data-path") else { continue };
            let path = unescape(&path);
            if cover && pictures_shown.contains(&path) {
                continue;
            }
            let src = image(Path::new(&path), logo);
            if cover && src.is_some() {
                pictures_shown.push(path);
            }
            match src {
                Some(src) => tag.replace_range(at, &format!(" src=\"{}\"", escape(&src))),
                None => continue,
            }
        }
        out.push_str(&tag);
    }
    out.push_str(rest);
    out.push_str("</div>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::CueOverrides;
    use crate::LiturgyDocument;

    fn cue(src: &str) -> Cue {
        let doc: LiturgyDocument = src.parse().unwrap();
        Cue::liturgy("", doc, None, CueOverrides::default())
    }

    #[test]
    fn times_read_like_the_parish_bulletins() {
        assert_eq!(time_phrase("08:00").as_deref(), Some("8 o\u{2019}clock in the morning"));
        assert_eq!(time_phrase("10:30").as_deref(), Some("10:30 am"));
        assert_eq!(time_phrase("17:00").as_deref(), Some("5 o\u{2019}clock in the evening"));
        assert_eq!(time_phrase("12:00").as_deref(), Some("noon"));
        assert_eq!(time_phrase("nonsense"), None);
    }

    #[test]
    fn styles_and_lines() {
        let purity = cue("---\ntitle: Collect for Purity\ntype: collect\ncitation: BCP 323\n---\n[Celebrant] Almighty God, unto whom all hearts are open, all desires known.\n[People] **Amen.**\n");
        assert_eq!(default_style(&purity), BulletinStyle::Reference);
        assert_eq!(incipit(&purity).as_deref(), Some("Almighty God, unto whom all hearts are open\u{2026}"));
        let acclamation = cue("---\ntitle: Opening Acclamation\ncitation: BCP 323\n---\n[Celebrant] Blessed be God: Father, Son, and Holy Spirit.\n");
        assert_eq!(incipit(&acclamation).as_deref(), Some("Blessed be God\u{2026}"));
        let line = title_line(&purity, BulletinStyle::Reference);
        assert_eq!(
            line,
            Piece::Line {
                title: "Collect for Purity".into(),
                detail: None,
                incipit: Some("Almighty God, unto whom all hearts are open\u{2026}".into()),
                reference: Some("BCP 323".into()),
                position: None,
            }
        );

        // Only the people's parts are bold: the priest's never, even when
        // the text was given bold (a People line made the Priest's).
        let said = cue("---\ntitle: Blessing\ntype: prayer\n---\n[Priest] **The Lord be with you.**\n[People] And also with you.\n");
        let e = entry(&said, BulletinStyle::Full, false, None);
        let speech = |label: &str| {
            e.pieces.iter().find_map(|p| match p {
                Piece::Speech { label: Some(l), lines, .. } if l == label => Some(lines.clone()),
                _ => None,
            })
        };
        assert!(speech("Priest").unwrap().iter().flatten().all(|r| !r.bold));
        assert!(speech("People").unwrap().iter().flatten().all(|r| r.bold));

        let reading = cue("---\ntitle: First Reading\ntype: reading\ncitation: Job 19:23-27a\n---\n# The First Reading\n\n---\n\nO that my words were written down!\n\n---\n\n[Reader] The Word of the Lord.\n[People] **Thanks be to God.**\n");
        assert_eq!(default_style(&reading), BulletinStyle::Full);
        let e = entry(&reading, BulletinStyle::Full, false, None);
        assert!(matches!(&e.pieces[0], Piece::Line { detail: Some(d), .. } if d == "Job 19:23-27a"));
        assert!(matches!(&e.pieces[1], Piece::Prose { .. }));
        assert!(
            matches!(&e.pieces[3], Piece::Speech { label: Some(l), lines, .. } if l == "People" && lines[0][0].bold)
        );

        let hymn = cue("---\ntitle: God, My King, Thy Might Confessing\ntype: hymn\nhymn_number: \"414\"\n---\n[1] (words from the parish's licensed source)\n");
        let mut hymn = hymn;
        hymn.overrides.title = Some("Opening Hymn".into());
        hymn.rebuild(&Default::default());
        assert_eq!(default_style(&hymn), BulletinStyle::Reference);
        assert_eq!(
            title_line(&hymn, BulletinStyle::Reference),
            Piece::Line {
                title: "Opening Hymn".into(),
                detail: None,
                incipit: Some("God, My King, Thy Might Confessing".into()),
                reference: Some("Hymn 414".into()),
                position: None,
            }
        );
    }

    #[test]
    fn responses_only_gives_a_long_lead_in_its_end() {
        let text =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../library/eucharistic-prayer-a.ewm"))
                .unwrap();
        let r = entry(&cue(&text), BulletinStyle::Responses, false, None);
        let said: Vec<String> = r.pieces[1..]
            .iter()
            .map(|p| match p {
                Piece::Speech { label, lines, .. } => {
                    format!(
                        "{}: {}",
                        label.as_deref().unwrap_or("-"),
                        lines[0].iter().map(|x| x.text.as_str()).collect::<String>()
                    )
                }
                other => format!("{other:?}"),
            })
            .collect();
        let at =
            |start: &str| said.iter().position(|s| s.contains(start)).unwrap_or_else(|| panic!("{start}: {said:#?}"));
        // Each response comes after the end of the Celebrant's line before it.
        assert_eq!(
            said[at("Holy, Holy, Holy") - 1],
            "Celebrant: .\u{a0}.\u{a0}.\u{a0}who for ever sing this hymn to proclaim the glory of your Name:"
        );
        assert_eq!(
            said[at("Christ has died") - 1],
            "Celebrant: .\u{a0}.\u{a0}.\u{a0}Therefore we proclaim the mystery of faith:"
        );
        assert!(
            said[at("AMEN") - 1].starts_with("Celebrant: .\u{a0}.\u{a0}.\u{a0}")
                && said[at("AMEN") - 1].ends_with("now and for ever.")
        );
    }

    #[test]
    fn the_gospel_acclamation_before_the_gospel() {
        let gospel = |music: &str| {
            let text = format!("---\ntitle: The Holy Gospel\ntype: gospel\ncitation: Matthew 25:31-46\n---\n# Gospel Acclamation\n![Acclamation]({music})\n\n---\n\n[Deacon] The Holy Gospel of our Lord Jesus Christ according to Matthew.\n[People] **Glory to you, Lord Christ.**\n\n---\n\n# The Holy Gospel\n");
            cue(&text)
        };
        let kinds = |pieces: &[Piece]| -> Vec<String> {
            pieces
                .iter()
                .map(|p| match p {
                    Piece::Line { title, .. } => format!("line:{title}"),
                    Piece::Rubric { text, .. } => format!("rubric:{text}"),
                    Piece::Speech { label, .. } => format!("speech:{}", label.as_deref().unwrap_or("")),
                    Piece::Image { .. } => "image".into(),
                    other => format!("{other:?}").chars().take(20).collect(),
                })
                .collect()
        };
        let full = entry(&gospel("music/Gospel Acclamation/alleluia.png"), BulletinStyle::Full, false, None);
        let k = kinds(&full.pieces);
        assert_eq!(k[0], "line:Gospel Acclamation");
        assert!(k[1].starts_with("rubric:All stand, as you are able. The Responsorial Alleluia"), "{k:?}");
        let title = k.iter().position(|x| x == "line:The Holy Gospel").expect("the Gospel's title");
        assert!(title > 1 && k[title + 1] == "speech:Deacon", "{k:?}");
        // In Lent, no Alleluia.
        let lent = entry(&gospel("music/Gospel Acclamation/lent-tone.png"), BulletinStyle::Responses, false, None);
        let k = kinds(&lent.pieces);
        assert!(k[1].contains("The Gospel Acclamation is introduced"), "{k:?}");
        assert!(k.contains(&"line:The Holy Gospel".to_string()) && k.contains(&"speech:People".to_string()), "{k:?}");
    }

    #[test]
    fn a_hymns_verses_step_in_by_turns_and_do_not_hang() {
        let verses = |text: &str| -> Vec<(Vec<usize>, bool)> {
            body(&cue(text), false, None)
                .into_iter()
                .filter_map(|p| match p {
                    Piece::Verse { indents, hang, .. } => Some((indents, hang)),
                    _ => None,
                })
                .collect()
        };
        let hymn = verses("---\ntitle: O come, O come, Emmanuel\ntype: hymn\n---\n[1] O come, O come, Emmanuel,\nand ransom captive Israel,\n\n[2] O come, thou Wisdom from on high,\nwho orderest all things mightily;\n");
        assert_eq!(hymn.len(), 2);
        // Each verse's lines start level; the second verse a step in.
        assert_eq!(hymn[0].0, vec![0, 0]);
        assert_eq!(hymn[1].0, vec![1, 1]);
        // A line too long for the column carries on level, not hanging.
        assert!(hymn.iter().all(|(_, hang)| !hang));
        let html = to_html(&Doc {
            kind: DocKind::Bulletin,
            cover: Cover::plain(""),
            entries: vec![entry(
                &cue("---\ntitle: Hymn\ntype: hymn\n---\n[1] One\n"),
                BulletinStyle::Full,
                false,
                None,
            )],
            back: None,
            fonts: Fonts::default(),
        });
        assert!(html.contains("class=\"verse level\""), "{html}");
    }

    #[test]
    fn responses_only_prints_a_litany_response_once() {
        let pop = cue("---\ntitle: The Prayers of the People\ntype: prayer\n---\n[Deacon] Let us pray for the Church and for the world.\n[Deacon] Grant that all who confess your Name may be united in your truth, live together in your love, and reveal your glory in the world.\n[Rubric] *Silence*\n[Deacon] Lord, in your mercy\n[People] **Hear our prayer.**\n[Deacon] Guide the people of this land in the ways of justice and peace; that we may honor one another and serve the common good.\n[Rubric] *Silence*\n[Deacon] Lord, in your mercy\n[People] **Hear our prayer.**\n");
        let r = entry(&pop, BulletinStyle::Responses, false, None);
        let said: Vec<String> = r.pieces[1..]
            .iter()
            .map(|p| match p {
                Piece::Speech { lines, .. } => lines[0].iter().map(|x| x.text.as_str()).collect(),
                Piece::Rubric { text, .. } => text.clone(),
                other => format!("{other:?}"),
            })
            .collect();
        assert_eq!(said, ["At the end of each petition.", "Lord, in your mercy", "Hear our prayer."]);
    }

    #[test]
    fn responses_only_of_the_prayers_of_the_people() {
        let said = |file: &str| -> Vec<String> {
            let path = format!("{}/../../library/{file}.ewm", env!("CARGO_MANIFEST_DIR"));
            let r = entry(&cue(&std::fs::read_to_string(path).unwrap()), BulletinStyle::Responses, false, None);
            r.pieces[1..]
                .iter()
                .map(|p| match p {
                    Piece::Speech { label, .. } => {
                        format!("{}: {}", label.as_deref().unwrap_or("-"), said_words(p).replace('\u{a0}', " "))
                    }
                    Piece::Rubric { text, .. } => text.clone(),
                    other => format!("{other:?}"),
                })
                .collect()
        };
        assert_eq!(
            said("prayers-of-the-people-1"),
            [
                "At the end of each petition.",
                "Deacon: . . . let us pray to the Lord.",
                "People: Lord, have mercy.",
                "Deacon: . . . let us commend ourselves, and one another, and all our life, to Christ our God.",
                "People: To thee, O Lord our God.",
            ]
        );
        // The people have no words of their own in Form II: what they do.
        assert_eq!(
            said("prayers-of-the-people-2"),
            [
                "In the course of the silence after each bidding, the People offer their own prayers, either silently or aloud.",
                "Members of the congregation may ask the prayers or the thanksgivings of those present",
            ]
        );
        assert_eq!(
            said("prayers-of-the-people-4"),
            ["At the end of each petition.", "Deacon: Lord, in your mercy", "People: Hear our prayer."]
        );
        assert!(said("occasions/passion-announcement").is_empty());
        // Each response its own: nothing is collapsed.
        assert!(!said("prayers-of-the-people-3").contains(&EACH_PETITION_RUBRIC.to_string()));
    }

    #[test]
    fn responses_only_keeps_each_collects_amen() {
        let collects = cue("---\ntitle: Collects\ntype: prayer\n---\n[Priest] Grant us peace; through Jesus Christ our Lord.\n[People] **Amen.**\n[Priest] Grant us hope; through Jesus Christ our Lord.\n[People] **Amen.**\n");
        let r = entry(&collects, BulletinStyle::Responses, false, None);
        assert_eq!(r.pieces.iter().filter(|p| is_people(p)).count(), 2, "{:?}", r.pieces);
    }

    #[test]
    fn responses_only_and_missing_reading_text() {
        let gospel = cue("---\ntitle: The Holy Gospel\ntype: gospel\ncitation: Matthew 25:1-13\n---\n# The Holy Gospel\n\n---\n\n[Deacon] The Holy Gospel of our Lord Jesus Christ according to Matthew.\n[People] **Glory to you, Lord Christ.**\n\n---\n\n[Deacon] The Gospel of the Lord.\n[People] **Praise to you, Lord Christ.**\n");
        assert!(needs_text(&gospel));
        let full = entry(&gospel, BulletinStyle::Full, false, None);
        // The placeholder sits where the text goes: before the closing response.
        assert!(
            matches!(&full.pieces[3], Piece::MissingText { citation } if citation == "Matthew 25:1-13"),
            "{:?}",
            full.pieces
        );
        assert!(matches!(&full.pieces[4], Piece::Speech { label: Some(l), .. } if l == "Deacon"));
        assert!(to_html(&Doc {
            kind: DocKind::Bulletin,
            cover: Cover::plain(""),
            entries: vec![full],
            back: None,
            fonts: Fonts::default()
        })
        .contains("The text of Matthew 25:1-13 goes here"));

        let r = entry(&gospel, BulletinStyle::Responses, false, None);
        let said: Vec<String> = r.pieces[1..]
            .iter()
            .map(|p| match p {
                Piece::Speech { lines, .. } => lines[0].iter().map(|x| x.text.as_str()).collect(),
                other => format!("{other:?}"),
            })
            .collect();
        assert_eq!(
            said,
            [
                "The Holy Gospel of our Lord Jesus Christ according to Matthew.",
                "Glory to you, Lord Christ.",
                "The Gospel of the Lord.",
                "Praise to you, Lord Christ."
            ]
        );

        // A long prayer is left out but for its end, so the people know when
        // to say Amen.
        let collect = cue("---\ntitle: Collect of the Day\ntype: collect\n---\n[Priest] Almighty God, you have knit together your elect in one communion and fellowship in the mystical body of your Son Christ our Lord: Give us grace so to follow your blessed saints.\n[People] **Amen.**\n");
        let r = entry(&collect, BulletinStyle::Responses, false, None);
        assert_eq!(r.pieces.len(), 3);
        assert!(
            matches!(&r.pieces[1], Piece::Speech { lines, .. } if lines[0][0].text == ".\u{a0}.\u{a0}.\u{a0}Give us grace so to follow your blessed saints."),
            "{:?}",
            r.pieces[1]
        );
        assert!(is_people(&r.pieces[2]));
        assert!(!needs_text(&collect));
    }

    #[test]
    fn edits_from_the_preview() {
        let doc: LiturgyDocument =
            "---\ntitle: Salutation\n---\n[Rubric] *The people respond.*\n[Celebrant] The Lord be with you.\nLet us pray.\n[People] **And also with you.**\n"
                .parse()
                .unwrap();
        let c = Cue::liturgy("", doc.clone(), None, CueOverrides::default());
        // Every printed line knows where it came from.
        let html = to_html(&Doc {
            kind: DocKind::Script,
            cover: cover(&Service::default(), &ParishInfo::default()),
            entries: vec![entry(&c, BulletinStyle::Full, true, None)],
            back: None,
            fonts: Fonts::default(),
        });
        assert!(html.contains("data-src=\"0\">The people respond."), "{html}");
        assert!(
            html.contains(
                "data-src=\"1:0\">The Lord be with you.</span><br><span class=\"ed\" data-src=\"1:1\">Let us pray."
            ),
            "{html}"
        );
        assert!(html.contains("data-src=\"2:0\"><b>And also with you.</b>"), "{html}");

        let text = |d: &LiturgyDocument, b: usize| d.blocks[b].plain_text();
        let set = edit_line(
            &doc,
            1,
            Some(0),
            LineEdit::Set { spans: vec![Span::plain("The Lord\u{a0}be "), Span::plain("with you all.")] },
        )
        .unwrap();
        assert_eq!(text(&set, 1), "The Lord be with you all.\nLet us pray.");
        assert_eq!(set.blocks[1], Block::speech(Role::Celebrant, ["The Lord be with you all.", "Let us pray."]));
        let split = edit_line(
            &doc,
            1,
            Some(1),
            LineEdit::Split { spans: vec![Span::plain("Let us")], rest: vec![Span::bold("pray.")] },
        )
        .unwrap();
        assert_eq!(text(&split, 1), "The Lord be with you.\nLet us\npray.");
        let joined = edit_line(&split, 1, Some(2), LineEdit::JoinPrevious).unwrap();
        assert_eq!(text(&joined, 1), "The Lord be with you.\nLet uspray.");
        let rubric = edit_line(&doc, 0, None, LineEdit::Set { spans: vec![Span::italic("All stand.")] }).unwrap();
        assert_eq!(text(&rubric, 0), "All stand.");
        let gone = edit_line(&doc, 2, Some(0), LineEdit::Remove).unwrap();
        assert_eq!(gone.blocks.len(), 2);
        assert!(edit_line(&doc, 9, Some(0), LineEdit::Remove).is_err());
        assert!(edit_line(&doc, 1, Some(5), LineEdit::Remove).is_err());
    }

    #[test]
    fn paragraphs_made_in_the_preview_are_there_when_reopened() {
        let doc: LiturgyDocument =
            "---\ntitle: The Bidding Prayer\n---\n[Celebrant] Dear People of God.\n\n---\n\n[Celebrant] Let us hear. But first, let us pray.\n\n---\n\n[Celebrant] Finally, let us remember.\n"
                .parse()
                .unwrap();
        let html = |d: &LiturgyDocument| {
            let c = Cue::liturgy("", d.clone(), None, CueOverrides::default());
            item_html(&c, DocKind::Script, None, Fonts::default())
        };
        let span = |s: &str| vec![Span::plain(s)];
        let split = |d: &LiturgyDocument, b, l, a: Vec<Span>, z: &str| {
            edit_line(d, b, Some(l), LineEdit::Split { spans: a, rest: span(z) }).unwrap()
        };
        // Enter before the second slide's words; twice in the middle of them.
        let made = split(&doc, 2, 0, vec![], "Let us hear. But first, let us pray.");
        let made = split(&made, 2, 1, span("Let us hear."), "But first, let us pray.");
        let made = split(&made, 2, 2, vec![], "But first, let us pray.");
        assert!(
            html(&made).contains("People of God.</span><br><span class=\"ed\" data-src=\"2:0\"></span><br><span"),
            "{}",
            html(&made)
        );
        let reopened: LiturgyDocument = crate::ewm::to_string(&made).parse().unwrap();
        assert_eq!(reopened, made);
        assert_eq!(html(&reopened), html(&made));
        // The space is for the page: the slides have only the words.
        let mut s = Service::default();
        s.insert_cue(0, Cue::liturgy("", reopened, None, CueOverrides::default()));
        let CueContent::Liturgy { slides, .. } = &s.cues[0].content else { panic!() };
        let texts: Vec<String> = slides.iter().map(|x| x.blocks[0].plain_text()).collect();
        assert_eq!(
            texts,
            ["Dear People of God.", "Let us hear.\nBut first, let us pray.", "Finally, let us remember."]
        );

        // Enter at the end of a slide's words, and Backspace to take it back.
        let after = edit_line(&doc, 0, Some(0), LineEdit::Split { spans: span("Dear People of God."), rest: vec![] });
        let back = edit_line(&after.unwrap(), 2, Some(0), LineEdit::JoinPrevious).unwrap();
        assert_eq!(back, doc);
        assert_eq!(edit_line(&doc, 2, Some(0), LineEdit::JoinPrevious).unwrap(), doc);
    }

    #[test]
    fn a_prayer_split_across_slides_reads_as_one() {
        let confession = cue("---\ntitle: Confession of Sin\ncitation: BCP 360\nbulletin: full\n---\n[Deacon] Let us confess our sins.\n[All] **Most merciful God, we confess that we have sinned against you.**\n\n---\n\n[All] **We are truly sorry and we humbly repent.**\n\n---\n\n[Priest] Almighty God have mercy on you.\n[People] **Amen.**\n");
        let mut s = Service::default();
        s.insert_cue(0, confession);
        for doc in [bulletin(&s, &ParishInfo::default()), script(&s, &ParishInfo::default())] {
            let speeches: Vec<(Option<String>, usize, Vec<usize>)> = doc.entries[0]
                .pieces
                .iter()
                .filter_map(|p| match p {
                    Piece::Speech { label, lines, joins, .. } => Some((label.clone(), lines.len(), joins.clone())),
                    _ => None,
                })
                .collect();
            // Deacon, All (both slides, run on), Priest, People.
            assert_eq!(speeches.len(), 4, "{speeches:?}");
            assert_eq!(speeches[1], (Some("All".into()), 2, vec![1]));
            // Each line still knows where it came from, for editing in place.
            let Piece::Speech { lines, .. } =
                &doc.entries[0].pieces.iter().filter(|p| matches!(p, Piece::Speech { .. })).nth(1).unwrap()
            else {
                unreachable!()
            };
            assert_ne!(lines[0][0].src.unwrap().block, lines[1][0].src.unwrap().block);
            let html = to_html(&doc);
            assert!(html.contains("against you.</b></span> <span"), "run on with a space: {html}");
            let docx = crate::docx::to_docx(&doc, &|_| None).unwrap();
            assert!(docx.len() > 1000);
        }
        // On the slides the two parts stay on their own slides.
        assert_eq!(s.cues[0].slide_count(), 3);
    }

    #[test]
    fn the_sermon_line_names_the_preacher() {
        let sermon = cue("---\ntitle: The Sermon\ntype: homily\nsermon_title: The Kingdom Is Near\npreacher_honorific: The Very Rev.\npreacher: Jane Doe\npreacher_title: Rector\n---\n# The Sermon\n");
        assert_eq!(default_style(&sermon), BulletinStyle::Title);
        assert_eq!(
            title_line(&sermon, BulletinStyle::Title),
            Piece::Line {
                title: "The Sermon".into(),
                detail: None,
                incipit: Some("The Kingdom Is Near".into()),
                reference: Some("The Very Rev. Jane Doe".into()),
                position: Some("Rector".into()),
            }
        );
        // An older file's fixed places become the staff list.
        let p: ParishInfo = serde_json::from_str::<ParishInfo>(
            r#"{"name": "St. X", "rector": {"name": "Jane Doe", "honorific": "The Rev."}, "assistant": {"name": ""}}"#,
        )
        .unwrap()
        .normalized();
        assert_eq!(p.staff.len(), 1);
        assert_eq!((p.staff[0].title.as_str(), p.staff[0].preaches), ("Rector", true));
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("\"staff\"") && !json.contains("\"rector\""), "{json}");
        let mut p = p;
        p.staff.push(StaffMember { name: "Pat Organist".into(), preaches: false, ..Default::default() });
        assert_eq!(p.preachers().count(), 1);
        assert_eq!(
            preacher_line(Some("The Rt. Rev."), "John Smith", Some("Bishop of the Diocese")),
            "The Rt. Rev. John Smith, Bishop of the Diocese"
        );
        assert_eq!(p.bishop, Clergy::default());
    }

    #[test]
    fn a_bishop_presiding_relabels_the_celebrant() {
        let mut s = Service::default();
        s.insert_cue(0, cue("---\ntitle: Salutation\n---\n[Celebrant] The Lord be with you.\n[People] **And also with you.**\n[Priest] Let us pray.\n[Deacon] Let us confess our sins.\n"));
        s.bishop = true;
        s.rebuild_all();
        let labels = |d: &Doc| {
            d.entries[0]
                .pieces
                .iter()
                .filter_map(|p| match p {
                    Piece::Speech { label, .. } => Some(label.clone().unwrap_or_default()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(labels(&bulletin(&s, &ParishInfo::default())), ["Bishop", "People", "Bishop", "Deacon"]);
        assert_eq!(labels(&script(&s, &ParishInfo::default())), ["Bishop", "People", "Bishop", "Deacon"]);
        // The slides too.
        let roles: Vec<String> =
            s.cues[0].slide(0).unwrap().blocks.iter().filter_map(|b| b.role().map(|r| r.label().to_string())).collect();
        assert_eq!(roles, ["Bishop", "People", "Bishop", "Deacon"]);
        // No deacon: a priest says the Deacon's parts, even with a bishop.
        s.no_deacon = true;
        s.rebuild_all();
        assert_eq!(labels(&bulletin(&s, &ParishInfo::default())), ["Bishop", "People", "Bishop", "Priest"]);
        assert_eq!(labels(&script(&s, &ParishInfo::default())), ["Bishop", "People", "Bishop", "Priest"]);
        let roles: Vec<String> =
            s.cues[0].slide(0).unwrap().blocks.iter().filter_map(|b| b.role().map(|r| r.label().to_string())).collect();
        assert_eq!(roles, ["Bishop", "People", "Bishop", "Priest"]);
        s.bishop = false;
        s.rebuild_all();
        assert_eq!(labels(&script(&s, &ParishInfo::default())), ["Celebrant", "People", "Priest", ""]);
        // the same speaker carries on
    }

    #[test]
    fn a_psalm_said_side_to_side_prints_each_sides_verses_in_its_colour() {
        let mut s = Service::default();
        s.insert_cue(0, cue("---\ntitle: Psalm 113\ntype: psalm\nbulletin: full\nsides: right\nleft_color: blue\n---\n[1] Hallelujah! Give praise, you servants of the Lord; *\npraise the Name of the Lord.\n\n[2] **Let the Name of the Lord be blessed, ***\n**from this time forth for evermore.**\n"));
        s.rebuild_all();
        let doc = bulletin(&s, &ParishInfo::default());
        let pieces = &doc.entries[0].pieces;
        let first_verse = pieces.iter().position(|p| matches!(p, Piece::Verse { .. })).unwrap();
        assert!(matches!(&pieces[first_verse - 1], Piece::Rubric { text, .. }
            if text == "We will pray the Psalm antiphonally, with the right side (facing the front) praying the red verses, and the left side praying the blue verses."));
        let colours: Vec<(Option<&str>, bool)> = pieces
            .iter()
            .filter_map(|p| match p {
                Piece::Verse { lines, .. } => Some((lines[0][0].color, lines.iter().flatten().any(|r| r.bold))),
                _ => None,
            })
            .collect();
        assert_eq!(colours, [(Some("#c00000"), false), (Some("#1f5fbf"), false)]);
        let html = to_html(&doc);
        assert!(html.contains("<span style=\"color:#1f5fbf\">Let the Name"), "{html}");
    }

    #[test]
    fn psalms_and_sense_lines_are_indented() {
        let mut s = Service::default();
        s.insert_cue(0, cue("---\ntitle: Psalm 123\ntype: psalm\nbulletin: full\n---\n[1] To you I lift up my eyes, *\nto you enthroned in the heavens.\n\n[2] As the eyes of servants *\nlook to the hand of their masters,\n"));
        s.insert_cue(1, cue("---\ntitle: Creed\nbulletin: full\n---\n[All] **We believe in one God,**\n\t**the Father, the Almighty,**\n\n---\n\n[All]\n\t**Through him all things were made.**\n\t\t**he came down from heaven:**\n"));
        s.rebuild_all();
        for doc in [bulletin(&s, &ParishInfo::default()), script(&s, &ParishInfo::default())] {
            let verses: Vec<Vec<usize>> = doc.entries[0]
                .pieces
                .iter()
                .filter_map(|p| match p {
                    Piece::Verse { indents, .. } => Some(indents.clone()),
                    _ => None,
                })
                .collect();
            // Both halves level; every other verse a step in.
            assert_eq!(verses, [vec![0, 0], vec![1, 1]]);
            let Some(Piece::Speech { lines, joins, indents, .. }) =
                doc.entries[1].pieces.iter().find(|p| matches!(p, Piece::Speech { .. }))
            else {
                panic!()
            };
            // One speech (one label), the lines as written, the tabs gone.
            assert_eq!(lines.len(), 4);
            assert_eq!(indents, &[0, 1, 1, 2]);
            assert!(joins.is_empty(), "lines carry on on new lines");
            assert_eq!(lines[1][0].text, "the Father, the Almighty,");
            let html = to_html(&doc);
            assert!(html.contains("<span class=\"ln\" style=\"--in:2\">"), "{html}");
            let docx = crate::docx::to_docx(&doc, &|_| None).unwrap();
            assert!(!docx.is_empty());
            if let Ok(p) = std::env::var("DOCX_OUT") {
                std::fs::write(p, &docx).unwrap();
            }
        }
        // An edit in the preview keeps the line's indent.
        let d = s.cues[1].document().unwrap();
        let edited =
            edit_line(d, 0, Some(1), LineEdit::Set { spans: vec![Span::bold("the Father Almighty,")] }).unwrap();
        let Block::Paragraph { lines, .. } = &edited.blocks[0] else { panic!() };
        assert_eq!(split_indent(&lines[1]).0, 1);
    }

    #[test]
    fn a_speakers_label_prints_once_per_block() {
        let mut s = Service::default();
        s.insert_cue(0, cue("---\ntitle: Salutation\n---\n[Celebrant] The Lord be with you.\n[People] **And also with you.**\n[Celebrant] Let us pray.\n[People] **Amen.**\n"));
        s.insert_cue(1, cue("---\ntitle: The Nicene Creed\n---\n[Rubric] *All say together*\n[All] **We believe in one God,**\n[All] **We believe in one Lord, Jesus Christ,**\n[Rubric] *All may bow.*\n[All] **We believe in the Holy Spirit,**\n"));
        s.insert_cue(2, cue("---\ntitle: Confession\n---\n[Deacon] Let us confess our sins.\n[People] **Most merciful God,**\n[People] **we confess that we have sinned.**\n[Priest] Almighty God have mercy on you.\n[People] **Amen.**\n"));
        let labels = |doc: &Doc, i: usize| {
            doc.entries[i]
                .pieces
                .iter()
                .filter_map(|p| match p {
                    Piece::Speech { label, .. } => Some(label.clone().unwrap_or_default()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        for doc in [bulletin(&s, &ParishInfo::default()), script(&s, &ParishInfo::default())] {
            // Alternating speakers keep every label.
            assert_eq!(labels(&doc, 0), ["Celebrant", "People", "Celebrant", "People"]);
            // The Creed: one "All" for the whole block, rubrics between and all.
            assert_eq!(labels(&doc, 1), ["All", "", ""]);
            assert_eq!(labels(&doc, 2), ["Deacon", "People", "", "Priest", "People"]);
        }
        // "On every paragraph" keeps them all.
        let every = bulletin(&s, &ParishInfo { speaker_labels: SpeakerLabels::Every, ..Default::default() });
        assert_eq!(labels(&every, 1), ["All", "All", "All"]);
        // All is bold like the people's parts, and counts as a response.
        assert!(matches!(&every.entries[1].pieces[2], Piece::Speech { lines, .. } if lines[0][0].bold));
        let r = entry(&s.cues[1], BulletinStyle::Responses, false, None);
        assert_eq!(r.pieces.len(), 4, "{:?}", r.pieces);
    }

    #[test]
    fn bulletin_and_script_from_a_service() {
        let mut s = Service { date: Some("2025-11-09".into()), time: Some("08:00".into()), ..Default::default() };
        s.insert_cue(0, cue("---\ntitle: Collect for Purity\ncitation: BCP 323\n---\n[Celebrant] Almighty God, unto whom all hearts are open.\n[Rubric] *Then the Gloria.*\n"));
        s.insert_cue(1, cue("---\ntitle: Collect of the Day\ntype: collect\n---\n[Priest] O God, whose blessed Son came into the world.\n[People] **Amen.**\n"));
        s.insert_cue(2, cue("---\ntitle: The Great Thanksgiving\ntype: eucharistic_prayer\ncitation: BCP 333\n---\n[Celebrant] The Lord be with you.\n"));
        s.insert_cue(3, cue("---\ntitle: Clip\nmedia: /x.png\n---\n"));
        let parish = ParishInfo { name: "St. Example".into(), ..Default::default() };
        // A special service names itself on the cover.
        let mut friday =
            Service { date: Some("2027-03-26".into()), liturgy: Some("Good Friday".into()), ..Default::default() };
        assert_eq!(cover(&friday, &parish).title, "Good Friday");
        assert_eq!(cover(&friday, &parish).day, None, "not \"on Good Friday\" again");
        friday.liturgy = Some("The Ordination of a Priest".into());
        friday.date = Some("2027-06-12".into());
        assert!(cover(&friday, &parish).day.is_some_and(|d| d.starts_with("on ") && !d.starts_with("on the the")));

        let b = bulletin(&s, &parish);
        assert_eq!(b.cover.day.as_deref(), Some("on the Twenty-Second Sunday after Pentecost"));
        assert_eq!(b.cover.when.as_deref(), Some("November 9, 2025 at 8 o\u{2019}clock in the morning"));
        assert_eq!(b.entries.len(), 3, "the media item is left out");
        assert_eq!(b.entries[0].style, BulletinStyle::Reference);
        assert_eq!(b.entries[1].style, BulletinStyle::Full);

        // An override from the plan wins.
        s.cues[0].overrides.bulletin = Some(BulletinStyle::Hidden);
        assert_eq!(bulletin(&s, &parish).entries.len(), 2);

        let sc = script(&s, &parish);
        assert!(sc.entries[0].pieces.iter().any(|p| matches!(p, Piece::Rubric { .. })), "the script keeps rubrics");
        assert!(sc.entries[2].pieces[0] == Piece::PageBreak, "the Great Thanksgiving starts a page");
        assert!(sc.back.is_none());

        // A service's own paper (from its regular service) wins over the parish's.
        assert_eq!(b.back.as_ref().unwrap().paper, BulletinPaper::Tabloid);
        let mut legal = s.clone();
        legal.paper = Some(BulletinPaper::Legal);
        assert_eq!(bulletin(&legal, &parish).back.unwrap().paper, BulletinPaper::Legal);

        let html = to_html(&b);
        assert!(html.contains("<span class=\"ref\">BCP 323</span>") || html.contains("Collect of the Day"));
        assert!(html.contains("data-cue=\"collect-of-the-day\""));
        assert!(html.contains("St. Example"));
    }

    #[test]
    fn music_with_its_words_is_printed_without_the_words_again() {
        let dir = std::env::temp_dir().join(format!("episco-sung-print-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("acclamation.png");
        std::fs::write(&png, b"png").unwrap();
        let text = format!(
            "---\ntitle: Opening Acclamation\ntype: acclamation\n---\n![]({}){{words}}\n\n[Celebrant] Blessed be God.\n[People] **And blessed be his kingdom.**\n\n---\n\n[Rubric] *The Celebrant then says*\n",
            png.display()
        );
        let mut s = Service::default();
        s.insert_cue(0, cue(&text));
        s.cues[0].overrides.bulletin = Some(BulletinStyle::Full);
        let kinds = |d: &Doc| -> Vec<&'static str> {
            d.entries[0]
                .pieces
                .iter()
                .map(|p| match p {
                    Piece::Image { .. } => "music",
                    Piece::Speech { .. } => "words",
                    Piece::Rubric { .. } => "rubric",
                    _ => "line",
                })
                .collect()
        };
        assert_eq!(kinds(&bulletin(&s, &ParishInfo::default())), ["line", "music", "rubric"]);
        assert_eq!(kinds(&script(&s, &ParishInfo::default())), ["line", "music", "rubric"]);
        // The item can ask for the words in the script too.
        if let CueContent::Liturgy { document, .. } = &mut s.cues[0].content {
            document.meta.extra.push(("words_on".into(), "script, sanctuary, stream".into()));
        }
        assert_eq!(kinds(&script(&s, &ParishInfo::default())), ["line", "music", "words", "words", "rubric"]);
    }

    #[test]
    fn one_item_printed_alone() {
        let c = cue("---\ntitle: Collect for Purity\ncitation: BCP 323\n---\n[Celebrant] Almighty God.\n[Rubric] *Then the Gloria.*\n");
        let b = item_html(&c, DocKind::Bulletin, None, Fonts::default());
        assert!(!b.contains("cover") && b.contains("Almighty God.") && b.contains("data-src=\"0:0\""), "{b}");
        let s = item_html(&c, DocKind::Script, None, Fonts::default());
        assert!(s.contains("class=\"doc script\"") && s.contains("Then the Gloria"), "{s}");
    }

    #[test]
    fn a_hymn_with_some_verses_sung() {
        let mut s = Service::default();
        s.insert_cue(0, cue("---\ntitle: Lift Up Your Heads\ntype: hymn\nhymn_number: 436\n---\n[1] One\n\n---\n\n[2] Two\n\n---\n\n[3] Three\n\n---\n\n[4] Four\n\n---\n\n[5] Five\n"));
        s.cues[0].overrides.title = Some("Entrance Hymn".into());
        s.cues[0].overrides.verses = Some(vec![1, 2, 3, 5]);
        s.cues[0].overrides.bulletin = Some(BulletinStyle::Full);
        s.rebuild_all();
        let b = bulletin(&s, &ParishInfo::default());
        let Piece::Line { reference, .. } = &b.entries[0].pieces[0] else { panic!() };
        assert_eq!(reference.as_deref(), Some("Hymn 436, vs. 1\u{2013}3 & 5"));
        let verses: Vec<&str> = b.entries[0]
            .pieces
            .iter()
            .filter_map(|p| if let Piece::Verse { number, .. } = p { Some(number.as_str()) } else { None })
            .collect();
        assert!(!verses.contains(&"4") && verses.contains(&"5"), "{verses:?}");
        let CueContent::Liturgy { slides, .. } = &s.cues[0].content else { panic!() };
        assert_eq!(slides.len(), 4, "four slides");
    }

    #[test]
    fn a_hymn_verse_written_in_two_is_printed_as_one() {
        for between in ["\n", "\n---\n\n", "\n--- sanctuary\n\n"] {
            let mut s = Service::default();
            s.insert_cue(0, cue(&format!("---\ntitle: H\ntype: hymn\nhymn_number: 1\n---\n[1] One\nTwo\n{between}[1] Three\n\n---\n\n[2] Four\n")));
            s.cues[0].overrides.bulletin = Some(BulletinStyle::Full);
            s.rebuild_all();
            let b = bulletin(&s, &ParishInfo::default());
            let verses: Vec<(&str, usize)> = b.entries[0]
                .pieces
                .iter()
                .filter_map(|p| {
                    if let Piece::Verse { number, lines, .. } = p {
                        Some((number.as_str(), lines.len()))
                    } else {
                        None
                    }
                })
                .collect();
            assert_eq!(verses, [("1", 3), ("2", 1)], "{between:?}");
            // So does the script.
            let sc = script(&s, &ParishInfo::default());
            let n = sc.entries[0]
                .pieces
                .iter()
                .filter(|p| matches!(p, Piece::Verse { number, .. } if number == "1"))
                .count();
            assert_eq!(n, 1, "{between:?}");
            // Each line still edits its own block.
            let html = item_html(&s.cues[0], DocKind::Bulletin, None, Fonts::default());
            assert!(html.contains("data-src=\"0:1\"") && html.matches("class=\"num\">1<").count() == 1, "{html}");
        }
    }

    #[test]
    fn a_hymn_in_the_script_is_printed_as_chosen() {
        let dir = std::env::temp_dir().join(format!("episco-hymn-script-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("hymn.png");
        std::fs::write(&png, b"png").unwrap();
        let mut s = Service::default();
        // A hymn that is only its picture: printed in the script.
        s.insert_cue(
            0,
            cue(&format!("---\ntitle: Entrance Hymn\ntype: hymn\nhymn_number: 436\n---\n![]({})\n", png.display())),
        );
        assert_eq!(script_default(&s.cues[0]), BulletinStyle::Full);
        let sc = script(&s, &ParishInfo::default());
        assert!(sc.entries[0].pieces.iter().any(|p| matches!(p, Piece::Image { .. })));
        // A picture of the hymn in place of its words.
        let pic = format!(
            "---\ntitle: Entrance Hymn\ntype: hymn\nhymn_image: {}\n---\n[1] Lift up your heads\n",
            png.display()
        );
        let mut u = Service::default();
        u.insert_cue(0, cue(&pic));
        let kinds: Vec<_> = script(&u, &ParishInfo::default()).entries[0]
            .pieces
            .iter()
            .map(|p| matches!(p, Piece::Image { .. }))
            .collect();
        assert_eq!(kinds, [false, true], "its line, then the picture (not the words)");
        // Chosen: its line only, or left out.
        s.cues[0].overrides.script = Some(BulletinStyle::Reference);
        assert_eq!(script(&s, &ParishInfo::default()).entries[0].pieces.len(), 1);
        s.cues[0].overrides.script = Some(BulletinStyle::Hidden);
        assert!(script(&s, &ParishInfo::default()).entries.is_empty());
        // Not chosen yet: its line.
        let mut t = Service::default();
        t.insert_cue(0, cue("---\ntitle: Entrance Hymn\ntype: hymn\n---\n"));
        assert_eq!(script_default(&t.cues[0]), BulletinStyle::Title);
    }

    #[test]
    fn the_header_can_be_typed_into() {
        let parish = ParishInfo { liturgy_title: "Holy Eucharist".into(), ..Default::default() };
        let mut s = Service { date: Some("2027-01-03".into()), time: Some("10:30".into()), ..Default::default() };
        let usual = cover(&s, &parish);
        let lines = |s: &Service| {
            let c = cover(s, &parish);
            (c.title, c.day.unwrap(), c.when.unwrap())
        };
        set_cover_line(&mut s, &parish, CoverLine::Title, " Lessons  and Carols ");
        set_cover_line(&mut s, &parish, CoverLine::Day, "for Christmastide");
        set_cover_line(&mut s, &parish, CoverLine::When, "Sunday, January 3, at 10:30");
        let typed = ("Lessons and Carols".into(), "for Christmastide".into(), "Sunday, January 3, at 10:30".into());
        assert_eq!(lines(&s), typed);
        assert_eq!(script(&s, &parish).cover.day.as_deref(), Some("for Christmastide"), "the script's too");
        // Saved with the service.
        let dir = std::env::temp_dir().join(format!("episco-header-{}", std::process::id()));
        s.save_to(&dir.join("service.toml")).unwrap();
        let back = Service::load_plan(dir.join("service.toml")).unwrap().service;
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(lines(&back), typed);
        // Cleared, or as it would be anyway: the usual lines, not kept.
        set_cover_line(&mut s, &parish, CoverLine::Title, "Holy Eucharist");
        set_cover_line(&mut s, &parish, CoverLine::Day, " ");
        set_cover_line(&mut s, &parish, CoverLine::When, usual.when.as_deref().unwrap());
        assert_eq!(cover(&s, &parish), usual);
        assert_eq!((&s.liturgy, &s.cover_day, &s.cover_when), (&None, &None, &None));
        // A caption keeps its lines.
        set_cover_line(&mut s, &parish, CoverLine::Caption, "May angels \n\n lead you ");
        assert_eq!(s.cover_caption.as_deref(), Some("May angels\nlead you"));
        set_cover_line(&mut s, &parish, CoverLine::Caption, "");
        assert_eq!(s.cover_caption, None);
    }

    #[test]
    fn words_go_above_and_under_the_headers_picture() {
        let dir = std::env::temp_dir().join(format!("episco-words-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend([0, 0, 0, 2, 0, 0, 0, 3]);
        let logo = dir.join("logo.png");
        std::fs::write(&logo, &png).unwrap();
        let mut parish = ParishInfo { logo: Some(logo), ..Default::default() };
        let mut s = Service { date: Some("2027-01-03".into()), ..Default::default() };
        set_cover_line(&mut s, &parish, CoverLine::Above, "St. James\nSouth Bend");
        set_cover_line(&mut s, &parish, CoverLine::Caption, "The shell of St. James");
        let (above, caption) = (
            "<p class=\"cover-above\">St. James<br>South Bend</p>",
            "<p class=\"cover-caption\">The shell of St. James</p>",
        );
        use CoverLayout as L;
        for layout in [L::Above, L::Beside, L::TitlePage, L::TitlePageTop] {
            s.cover_layout = Some(layout);
            let b = bulletin(&s, &parish);
            let html = to_html(&b);
            let at = |t: &str| html.find(t).unwrap_or_else(|| panic!("no {t} in {html}"));
            assert!(at(above) < at("<img") && at("<img") < at(caption) && at(caption) < at("<h1>"), "{layout:?}");
            let word = crate::docx::to_docx(&b, &|_| None).unwrap();
            assert!(!word.is_empty());
            // Neither is in the script.
            let script = to_html(&script(&s, &parish));
            assert!(!script.contains("cover-above") && !script.contains("cover-caption"));
        }
        // No picture: no caption under it.
        parish.logo = None;
        let html = to_html(&bulletin(&s, &parish));
        assert!(html.contains(above) && !html.contains("cover-caption"));
        // Saved with the service.
        s.save_to(&dir.join("service.toml")).unwrap();
        let back = Service::load_plan(dir.join("service.toml")).unwrap().service;
        assert_eq!((back.cover_above, back.cover_caption), (s.cover_above.clone(), s.cover_caption.clone()));
        std::fs::remove_dir_all(&dir).unwrap();
        set_cover_line(&mut s, &parish, CoverLine::Above, " ");
        assert_eq!(s.cover_above, None);
    }

    #[test]
    fn the_cover_picture_goes_where_chosen() {
        let dir = std::env::temp_dir().join(format!("episco-cover-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("media")).unwrap();
        // A 2 × 3 PNG header is enough to be measured.
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend([0, 0, 0, 2, 0, 0, 0, 3]);
        let logo = dir.join("parish-logo.png");
        std::fs::write(&logo, &png).unwrap();
        std::fs::write(dir.join("media/advent.png"), &png).unwrap();
        let mut s = Service { date: Some("2026-12-13".into()), library_root: Some(dir.clone()), ..Default::default() };
        let mut parish = ParishInfo { logo: Some(logo.clone()), ..Default::default() };

        // Above the title, as always.
        let b = bulletin(&s, &parish);
        assert_eq!((b.cover.layout, b.cover.logo.as_deref()), (CoverLayout::Above, Some(logo.as_path())));
        assert!(to_html(&b).contains("<header class=\"cover\"><img class=\"logo\""));

        // Beside the title, for the parish: a box as tall as the titles.
        parish.cover_layout = CoverLayout::Beside;
        let b = bulletin(&s, &parish);
        let html = to_html(&b);
        assert!(
            html.contains(
                "<header class=\"cover beside\"><div class=\"cover-side\"><div class=\"cover-pic\" style=\"height:6.5em\"><img class=\"logo\""
            ),
            "{html}"
        );
        assert!(crate::docx::to_docx(&b, &|_| None).is_ok());

        // A service's own picture on its own title page; the service starts
        // on the next page, and the back page keeps the parish logo.
        s.cover_layout = Some(CoverLayout::TitlePage);
        s.cover_image = Some("library:media/advent.png".into());
        let b = bulletin(&s, &parish);
        assert_eq!(b.cover.logo, Some(dir.join("media/advent.png")));
        let html = to_html(&b);
        assert!(
            html.contains(
                "<header class=\"cover title-page left\"><div class=\"cover-side\"><div class=\"cover-pic\"><img class=\"cover-art\""
            ),
            "{html}"
        );
        assert!(html.contains("</header><hr class=\"page-break\">"), "{html}");
        assert!(!html.contains("cover-caption"));
        assert!(crate::docx::to_docx(&b, &|_| None).is_ok());
        // With a caption under the picture (its lines kept).
        s.cover_caption = Some("  May angels lead you\ninto paradise. ".into());
        let b = bulletin(&s, &parish);
        let html = to_html(&b);
        assert!(
            html.contains("</div><p class=\"cover-caption\">May angels lead you<br>into paradise.</p></div><div class=\"titles\">"),
            "{html}"
        );
        assert!(crate::docx::to_docx(&b, &|_| None).is_ok());
        // Or above the titles: medium unless chosen.
        s.cover_layout = Some(CoverLayout::TitlePageTop);
        assert!(to_html(&bulletin(&s, &parish)).contains("<header class=\"cover title-page top size-medium\">"));
        s.cover_size = Some(CoverSize::Large);
        let b = bulletin(&s, &parish);
        assert!(to_html(&b).contains("<header class=\"cover title-page top size-large\">"));
        assert!(crate::docx::to_docx(&b, &|_| None).is_ok());
        assert_eq!(script(&s, &parish).cover.layout, CoverLayout::Above);
        s.cover_layout = Some(CoverLayout::TitlePage);
        let mut asked = Vec::new();
        let web_html = to_web_html(&web(&s, &parish), |p, logo| {
            asked.push((p.to_path_buf(), logo));
            Some("data:,".into())
        });
        assert_eq!(asked, [(dir.join("media/advent.png"), false), (logo.clone(), true)]);
        assert_eq!(web_html.matches("<img").count(), 2);
        // The script's cover has no page to itself.
        assert_eq!(script(&s, &parish).cover.layout, CoverLayout::Above);

        // A picture that is not there: the parish logo.
        s.cover_image = Some("library:media/gone.png".into());
        s.bulletin_fit = Some(BulletinFit {
            pages: Some(8),
            without: vec!["text".into()],
            art: vec!["library:media/star.png".into()],
        });
        assert_eq!(bulletin(&s, &parish).cover.logo.as_deref(), Some(logo.as_path()));
        // No picture at all: plain titles, whatever the layout.
        let html = to_html(&bulletin(&s, &ParishInfo::default()));
        assert!(html.contains("<header class=\"cover\"><h1>") && !html.contains("page-break"), "{html}");

        // Kept in the plan.
        let plan = dir.join("plan.toml");
        let text = s.to_plan_toml(&plan).unwrap();
        assert!(
            text.contains("cover_layout = \"title_page\"") && text.contains("cover_image = \"library:media/gone.png\""),
            "{text}"
        );
        let back = Service::from_plan_str(&text, &dir).unwrap().service;
        assert_eq!(
            (back.cover_layout, back.cover_size, back.cover_image),
            (s.cover_layout, s.cover_size, s.cover_image.clone())
        );
        assert_eq!(back.cover_caption, s.cover_caption);
        assert_eq!(back.bulletin_fit, s.bulletin_fit);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_website_bulletin_has_its_own_choices_and_stands_alone() {
        let dir = std::env::temp_dir().join(format!("episco-web-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("logo & seal.png");
        std::fs::write(&png, b"png").unwrap();
        let mut s = Service { date: Some("2026-11-29".into()), ..Default::default() };
        s.insert_cue(
            0,
            cue("---\ntitle: Salutation\n---\n[Celebrant] The Lord be with you.\n[People] **And also with you.**\n"),
        );
        s.insert_cue(1, cue("---\ntitle: The First Reading\ntype: reading\ncitation: Isaiah 64:1-9\n---\n"));
        let parish = ParishInfo { name: "St. James".into(), logo: Some(png.clone()), ..Default::default() };

        // In full, whatever the printed bulletin does, until chosen for the
        // website.
        s.cues[0].overrides.bulletin = Some(BulletinStyle::Title);
        assert_eq!(web_style_of(&s.cues[0]), BulletinStyle::Full);
        let creed = cue("---\ntitle: The Nicene Creed\ncitation: BCP 358\n---\n[All] **We believe in one God,**\n");
        assert_eq!(style_of(&creed), BulletinStyle::Reference);
        assert_eq!(web_style_of(&creed), BulletinStyle::Full);
        s.cues[0].overrides.web = Some(BulletinStyle::Full);
        assert_eq!(web_style_of(&s.cues[0]), BulletinStyle::Full);
        assert_eq!(style_of(&s.cues[0]), BulletinStyle::Title, "the printed bulletin keeps its own");
        s.cues[1].overrides.web = Some(BulletinStyle::Hidden);
        let doc = web(&s, &parish);
        assert_eq!(doc.kind, DocKind::Web);
        assert_eq!(doc.entries.len(), 1, "left out of the website only");
        assert_eq!(bulletin(&s, &parish).entries.len(), 2);

        // One piece of HTML: its styles, the pictures in it, nothing of the preview.
        let mut asked = Vec::new();
        let html = to_web_html(&doc, |p, logo| {
            asked.push(logo);
            (p == png).then(|| "data:image/png;base64,cG5n".to_string())
        });
        assert_eq!(asked, [true], "the logo once (on the cover), not again at the end");
        assert_eq!(html.matches("<img").count(), 1, "{html}");
        assert!(html.starts_with("<div class=\"episco-bulletin\"><style>") && html.ends_with("</div></div>"), "{html}");
        for tag in ["<article", "<header", "<footer", "<section", "</section>"] {
            assert!(!html.contains(tag), "{tag}: {html}");
        }
        assert!(html.contains("<b>And also with you.</b>"), "{html}");
        assert!(html.contains("src=\"data:image/png;base64,cG5n\""), "{html}");
        for gone in ["data-src", "data-cue", "data-path", "contenteditable"] {
            assert!(!html.contains(gone), "{gone}: {html}");
        }
        // A reading still without its text: nothing on the website.
        s.cues[1].overrides.web = None;
        let html = to_web_html(&web(&s, &parish), |_, _| None);
        assert!(!html.contains("goes here") && !html.contains("<img"), "{html}");
        assert!(html.contains("The First Reading"), "{html}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_welcome_slide_names_the_service_parish_and_time() {
        let mut s = Service { date: Some("2026-11-08".into()), time: Some("10:30".into()), ..Default::default() };
        s.title = crate::calendar::liturgical_day("2026-11-08".parse().unwrap()).name;
        let parish = ParishInfo { name: "The Cathedral of St. James".into(), ..Default::default() };
        let w = welcome(&s, &parish);
        assert_eq!(
            w.line,
            "The Holy Eucharist on the Twenty-Fourth Sunday after Pentecost, November 8, 2026, 10:30 a.m."
        );
        assert_eq!(w.greeting, "Welcome to the Cathedral of St. James");
        assert_eq!(welcome(&s, &ParishInfo::default()).greeting, "Welcome");
        s.title = "Parish Dinner".into();
        s.time = Some("18:00".into());
        assert_eq!(welcome(&s, &parish).line, "Parish Dinner, November 8, 2026, 6:00 p.m.");
    }

    #[test]
    fn the_prelude_heads_the_bulletin() {
        let s = Service {
            prelude: Some(crate::music::Music::new("Adagio", "Johann Sebastian Bach, arr. by Homer Whitfield")),
            ..Default::default()
        };
        let b = bulletin(&s, &ParishInfo::default());
        assert_eq!(
            b.entries[0].pieces[0],
            Piece::Line {
                title: "Prelude".into(),
                detail: None,
                incipit: Some("Adagio".into()),
                reference: Some("Johann Sebastian Bach, arr. by Homer Whitfield".into()),
                position: None,
            }
        );
        assert!(matches!(script(&s, &ParishInfo::default()).entries[0].pieces[0], Piece::Line { .. }));
    }

    #[test]
    fn the_prelude_and_postlude_can_be_shortened_or_left_out() {
        use crate::music::Music;
        let titles = |s: &Service, script_too: bool| -> Vec<String> {
            let d = if script_too { script(s, &ParishInfo::default()) } else { bulletin(s, &ParishInfo::default()) };
            d.entries
                .iter()
                .filter(|e| e.cue.is_none())
                .map(|e| match &e.pieces[0] {
                    Piece::Line { title, incipit, .. } => {
                        format!("{title}{}", incipit.as_deref().map(|i| format!(": {i}")).unwrap_or_default())
                    }
                    _ => String::new(),
                })
                .collect()
        };
        let mut s = Service {
            prelude: Some(Music::new("Adagio", "J. S. Bach")),
            postlude: Some(Music::new("Toccata", "Charles-Marie Widor")),
            ..Default::default()
        };
        assert_eq!(titles(&s, false), ["Prelude: Adagio", "Postlude: Toccata"]);
        s.prelude = s.prelude.map(|m| m.with_bulletin(BulletinStyle::Title));
        s.postlude = s.postlude.map(|m| m.with_bulletin(BulletinStyle::Hidden));
        assert_eq!(titles(&s, false), ["Prelude"]);
        // The script names both whatever the bulletin shows.
        assert_eq!(titles(&s, true), ["Prelude: Adagio", "Postlude: Toccata"]);
        // "Prelude" alone needs no piece named yet; left out, nothing is kept but that.
        s.prelude = Some(Music::default().with_bulletin(BulletinStyle::Title));
        s.postlude = Some(Music::default().with_bulletin(BulletinStyle::Hidden));
        assert_eq!(titles(&s, false), ["Prelude"]);
        assert!(!s.postlude.as_ref().unwrap().is_unset());
    }

    #[test]
    fn a_half_verse_mark_stays_with_its_word() {
        let run = |t: &str, bold: bool| Run { text: t.into(), bold, italic: false, color: None, src: None };
        let lines = keep_asterisks(vec![
            vec![run("Hear my teaching, O my people; *", false)],
            vec![run("I will open my mouth in a parable; ", true), run("*", false)],
            vec![run("incline your ears", false)],
        ]);
        assert_eq!(lines[0][0].text, "Hear my teaching, O my people;\u{a0}*");
        assert_eq!(
            (lines[1][0].text.as_str(), lines[1][1].text.as_str()),
            ("I will open my mouth in a parable;\u{a0}", "*")
        );
        assert_eq!(lines[2][0].text, "incline your ears");
    }

    #[test]
    fn a_psalm_with_an_antiphon_prints_its_music_and_marks_the_antiphons() {
        use crate::propers::{parse_psalm_text, psalm_document, PsalmOptions};
        let dir = std::env::temp_dir().join(format!("episco-psalm-print-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, st) = (dir.join("antiphon.png"), dir.join("setting.png"));
        std::fs::write(&a, b"png").unwrap();
        std::fs::write(&st, b"png").unwrap();
        let verses = parse_psalm_text("1 Hear my teaching, O my people; *\n incline your ears.\n2 I will open my mouth in a parable; *\n I will declare the mysteries.\n3 That which we have heard and known, *\n we will not hide.\n4 We will recount to generations to come, *\n and the wonderful works he has done.");
        let opts = PsalmOptions {
            antiphon: Some("We will recount".into()),
            antiphon_every: 2,
            placed: false,
            verses_per_slide: 2,
        };
        let img = vec![Block::Image {
            src: a.to_string_lossy().into_owned(),
            alt: "Antiphon".into(),
            fit: None,
            words: false,
        }];
        let mut doc = psalm_document("Psalm 78:1-7", Some("Psalm 78:1-7"), &verses, &opts, &img);
        doc.meta.extra.push(("setting_image".into(), st.to_string_lossy().into_owned()));
        let mut s = Service::default();
        s.insert_cue(0, Cue::liturgy("p", doc, None, Default::default()));
        s.rebuild_all();
        for d in [bulletin(&s, &ParishInfo::default()), script(&s, &ParishInfo::default())] {
            let p = &d.entries[0].pieces;
            let kinds: Vec<String> = p
                .iter()
                .map(|x| match x {
                    Piece::Line { .. } => "title".into(),
                    Piece::Rubric { text, .. } => format!("rubric:{}", &text[..10]),
                    Piece::Image { path, .. } => format!("image:{}", path.file_name().unwrap().to_string_lossy()),
                    Piece::Verse { number, tail, .. } => {
                        format!("{number}{}", tail.as_deref().map(|t| format!(" {t}")).unwrap_or_default())
                    }
                    other => format!("{other:?}"),
                })
                .collect();
            assert_eq!(
                kinds,
                [
                    "title",
                    "rubric:The Cantor",
                    "image:antiphon.png",
                    "image:setting.png",
                    "rubric:The People",
                    "1",
                    "2 Antiphon",
                    "3",
                    "4 Antiphon"
                ],
                "{:?}",
                d.kind
            );
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_back_page_is_the_parishs_the_services_own_or_none() {
        let dir = std::env::temp_dir().join(format!("episco-backchoice-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("media")).unwrap();
        let (usual, own) = (dir.join("parish-back-page.docx"), dir.join("media/advent.docx"));
        std::fs::write(&usual, b"x").unwrap();
        std::fs::write(&own, b"x").unwrap();
        let parish = ParishInfo { back_page: Some(usual.clone()), ..Default::default() };
        let mut s = Service { library_root: Some(dir.clone()), ..Default::default() };
        let page = |s: &Service| bulletin(s, &parish).back.unwrap().back_page;
        // The parish's by default.
        assert_eq!(page(&s), Some(usual.clone()));
        // The service's own, if it has one.
        s.back_page = Some("library:media/advent.docx".into());
        assert_eq!(page(&s), Some(own));
        // A file not there: the parish's.
        s.back_page = Some("library:media/gone.docx".into());
        assert_eq!(page(&s), Some(usual));
        // None from Word: made from the parish details.
        s.no_back_page = true;
        assert_eq!(page(&s), None);
        // Kept in the plan, with its own file.
        s.back_page = Some("library:media/advent.docx".into());
        let text = s.to_plan_toml(&dir.join("plan.toml")).unwrap();
        assert!(
            text.contains("no_back_page = true") && text.contains("back_page = \"library:media/advent.docx\""),
            "{text}"
        );
        let back = Service::from_plan_str(&text, &dir).unwrap().service;
        assert!(back.no_back_page && back.back_page == s.back_page);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_readings_verse_numbers_are_not_printed_and_survive_an_edit() {
        let doc: LiturgyDocument =
            "---\ntitle: First Reading\ntype: reading\nslide_verse_numbers: true\n---\n# The First Reading\n---\n¹When God began to create, ²the earth was chaos.\n---\n[Reader] The word of the Lord.\n"
                .parse()
                .unwrap();
        let cue = Cue::liturgy("r", doc.clone(), None, Default::default());
        let printed = body(&cue, false, None);
        assert!(
            printed.iter().any(|p| matches!(p, Piece::Prose { runs }
                if runs[0].text == "When God began to create, the earth was chaos." && runs[0].src.is_some())),
            "{printed:?}"
        );
        assert!(incipit(&cue).unwrap().starts_with("When God"));
        let block = doc.blocks.iter().position(|b| matches!(b, Block::Paragraph { role: None, .. })).unwrap();
        let edit = LineEdit::Set { spans: vec![Span::plain("When God began to create, the earth was a chaos.")] };
        let new = edit_line(&doc, block, Some(0), edit).unwrap();
        assert_eq!(new.blocks[block].plain_text(), "¹When God began to create, ²the earth was a chaos.");
        let split = LineEdit::Split {
            spans: vec![Span::plain("When God began to create,")],
            rest: vec![Span::plain("the earth was chaos.")],
        };
        let new = edit_line(&doc, block, Some(0), split).unwrap();
        assert_eq!(new.blocks[block].plain_text(), "¹When God began to create,\n²the earth was chaos.");
    }
}
