//! A service: the ordered list of cues the operator steps through.
//!
//! On disk a service is a small TOML *plan* that references `.ewm` files:
//!
//! ```toml
//! title = "Holy Eucharist, Rite II"
//! date = "2026-11-15"
//! season = "Pentecost"
//! announcements_deck = "https://docs.google.com/presentation/d/.../pub"
//!
//! [[cue]]
//! file = "liturgies/opening-acclamation.ewm"
//!
//! [[cue]]
//! title = "Announcements"
//! announcements = "single_pass"
//! ```
//!
//! [`Service::load_plan`] resolves every file into a self-contained [`Service`]
//! which is what the operator UI renders and what the master node sends to
//! other nodes. [`Service::to_plan_toml`] writes it back.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::category::ElementCategory;
use crate::document::{Block, LiturgyDocument, Slide};
use crate::ewm;
use crate::look::{default_look, reading_text_look, CueLooks, Look, Output, Paper, ResolvedLook, DEFAULT_KEY_COLOR};
use crate::season::{LiturgicalColor, Season};
use crate::state::CuePosition;

/// Conventional file extension for service plans.
pub const PLAN_EXTENSION: &str = "toml";

/// Front-matter key: show a reading's scripture text on the slides too
/// (`slide_text: true`); by default only its title and responses.
pub const SLIDE_TEXT: &str = "slide_text";
/// Front-matter key: the paper that text is shown on (`slide_paper: heavy`);
/// by default the old paper.
pub const SLIDE_PAPER: &str = "slide_paper";
/// Front-matter key: show the verse numbers in that text
/// (`slide_verse_numbers: true`); by default they are left out.
pub const SLIDE_VERSE_NUMBERS: &str = "slide_verse_numbers";

/// A fully resolved service, ready to present.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Service {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// A bishop presides (a visitation, an ordination): the Celebrant's and
    /// Priest's parts are labelled Bishop on the slides, bulletin and script.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bishop: bool,
    /// No deacon is serving: the Deacon's parts are labelled Priest.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_deacon: bool,
    /// The liturgy's own name for the bulletin cover ("Good Friday", "The
    /// Ordination of a Priest"); `None` for the Holy Eucharist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub liturgy: Option<String>,
    /// Start time, `"08:00"` (24-hour), for the bulletin cover.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season: Option<Season>,
    /// Service-level colour (explicit, else the season's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<LiturgicalColor>,
    /// Published Google Slides URL used for announcement loops.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub announcements_deck: Option<String>,
    /// Number of slides in the announcements deck (lets a single pass be
    /// stepped through slide by slide).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck_slides: Option<u32>,
    /// Colour the stream's lower thirds are keyed on (default blue).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_key: Option<String>,
    /// The parish's background set this service uses (its folder name in
    /// `backgrounds/sets/`); `None` chooses by the colour and season.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_set: Option<String>,
    /// Rite I (traditional) or Rite II (contemporary); `None` is Rite II.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rite: Option<crate::bcp::Rite>,
    /// Season after Pentecost: lectionary Track 1 or 2; `None` is Track 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track: Option<u8>,
    /// Translation for reading texts; `None` is the NRSVue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bible: Option<crate::bible::BibleVersion>,
    /// Default looks per item type (`[looks.<type>]` in the plan).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub looks: BTreeMap<ElementCategory, CueLooks>,
    /// The operator's slide layouts (app-wide; filled in by the app when a
    /// service is loaded, never written to the plan).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub templates: crate::template::Templates,
    /// The Proper Preface in Eucharistic Prayers A, B, I and II: a preface's
    /// name ("Easter"), `"none"`, or (unset) the one appointed for the date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preface: Option<String>,
    /// The preface in use (runtime only, for the windows).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preface_used: Option<String>,
    /// The bulletin's paper, when not the parish's (from its regular
    /// service, or chosen in the Bulletin tab).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper: Option<crate::bulletin::BulletinPaper>,
    /// The font of the bulletin and script, and of their headers, when not
    /// the parish's ([`crate::fonts`]: a font's key, or `USUAL` / `SAME`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_font: Option<String>,
    /// Where the bulletin's cover picture goes, when not as the parish has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_layout: Option<crate::bulletin::CoverLayout>,
    /// The picture's size above the title on a title page (`None`: medium).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_size: Option<crate::bulletin::CoverSize>,
    /// A caption under the cover's picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_caption: Option<String>,
    /// Words above the cover's picture, across the top of the header.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_above: Option<String>,
    /// The cover's day and date lines as typed into the bulletin's header,
    /// in place of those made from the date and time (its title, as typed,
    /// is `liturgy`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_day: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_when: Option<String>,
    /// The bulletin's cover picture in place of the parish logo
    /// (`library:…` inside the parish library folder).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_image: Option<String>,
    /// A Word file laid out as the bulletin's back page, in place of the
    /// parish's (`library:…` inside the parish library folder).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_page: Option<String>,
    /// No back page from Word for this service, even the parish's: the
    /// back page is made from the parish details.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_back_page: bool,
    /// How the bulletin's pages are made to fit whole sheets ("Print pages").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bulletin_fit: Option<crate::bulletin::BulletinFit>,
    /// The names read in its Prayers of the People (see [`crate::names`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prayer_names: Option<crate::names::ServiceNames>,
    /// The prelude: on the stream's welcome slide and the bulletin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prelude: Option<crate::music::Music>,
    /// The postlude: the bulletin's last line (not on the stream).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub postlude: Option<crate::music::Music>,
    /// The stream's welcome slide, from the service and the parish details
    /// (runtime only, not saved in the plan).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub welcome: Option<crate::bulletin::Welcome>,
    /// The plan file this service was loaded from / last saved to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_path: Option<PathBuf>,
    /// The parish library folder on this computer, for `library:…` paths
    /// (runtime only, not saved in the plan).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library_root: Option<PathBuf>,
    /// Cue order or service details changed since the plan was loaded / saved.
    #[serde(default)]
    pub modified: bool,
    pub cues: Vec<Cue>,
    /// Settings in the plan this version doesn't know (a newer version's):
    /// kept as they are, and written back when the plan is saved.
    #[serde(skip)]
    pub unknown: UnknownSettings,
}

/// The newest form of service plan this version reads.
///
/// A plan's `format` says which form it needs; a plan without one is form 1,
/// and form 1 is written without it (versions up to 0.3.2-beta.4 refuse a
/// plan with any setting they don't know, `format` among them).
///
/// * **A new optional setting** needs no new form: a version that doesn't
///   know it opens the plan without it and keeps it when saving.
/// * **A change an older version would get wrong** (a setting that means
///   something else, a new value for an old one, a new item type) needs one:
///   raise this, and have [`Service::to_plan_toml`] write `format` for the
///   plans that use it, only those. Older versions then say to update.
pub const PLAN_FORMAT: u32 = 1;

/// Settings by name, as they are in the plan.
pub type UnknownSettings = BTreeMap<String, toml::Value>;

/// The form a plan needs, when it is newer than this version reads.
pub fn newer_format(toml_src: &str) -> Option<u32> {
    #[derive(Deserialize)]
    struct Head {
        format: Option<u32>,
    }
    toml::from_str::<Head>(toml_src).ok()?.format.filter(|f| *f > PLAN_FORMAT)
}

/// One entry in the service timeline.
///
/// Everything except `id`, `overrides`, `modified` and `content` is derived
/// by [`Cue::rebuild`]; edit the document or overrides, then rebuild.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cue {
    /// Stable identifier, unique within the service. Survives reordering.
    pub id: String,
    /// Timeline label: the plan's `title` override, else the document title.
    pub title: String,
    pub category: ElementCategory,
    /// Effective colour (document, else service, else none). Built-in
    /// backgrounds are drawn in this colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<LiturgicalColor>,
    /// Lower-third badge text, e.g. `Hymn 436: Lift Up Your Heads`.
    pub caption: String,
    /// Effective look on the sanctuary screen.
    pub sanctuary: ResolvedLook,
    /// Effective look on the live stream.
    pub stream: ResolvedLook,
    /// Values set on the cue in the plan, which win over the document.
    #[serde(default)]
    pub overrides: CueOverrides,
    /// The document changed since it was loaded / saved.
    #[serde(default)]
    pub modified: bool,
    pub content: CueContent,
    /// The item's settings in the plan this version doesn't know (see
    /// [`Service::unknown`]).
    #[serde(skip)]
    pub unknown: UnknownSettings,
}

/// Text that begins "Holy, holy, holy" (any case or punctuation).
fn begins_holy(text: &str) -> bool {
    let t: String = text.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    t.split_whitespace().take(3).eq(["holy", "holy", "holy"])
}

fn is_rubric_block(b: &Block) -> bool {
    matches!(b, Block::Paragraph { role: Some(r), .. } if r.is_rubric())
}

/// The Sanctus in a Eucharistic Prayer: a block that begins "Holy, holy,
/// holy …", whoever it is marked for (People, All, "Presider and People" …).
fn is_sanctus(b: &Block) -> bool {
    matches!(b, Block::Paragraph { .. }) && !is_rubric_block(b) && begins_holy(&b.plain_text())
}

/// Where a prayer's Sanctus begins: its block and line (it may begin partway
/// through a block, as a prayer pasted under one speaker has it).
pub fn sanctus_at(doc: &LiturgyDocument) -> Option<(usize, usize)> {
    doc.blocks.iter().enumerate().find_map(|(i, b)| match b {
        Block::Paragraph { lines, .. } if !is_rubric_block(b) => {
            lines.iter().position(|l| begins_holy(&crate::document::line_plain_text(l))).map(|j| (i, j))
        }
        _ => None,
    })
}

/// A Eucharistic Prayer whose Sanctus is sung: the Sanctus on a slide of its
/// own on both screens (the stream does not run it together with the text
/// around it), without a speaker (it is sung, as a hymn). `None` if the
/// prayer has no Sanctus.
fn sanctus_sung(doc: &LiturgyDocument) -> Option<LiturgyDocument> {
    let (mut at, line) = sanctus_at(doc)?;
    // Text before it on its slide ("…who for ever sing this hymn:"): the
    // stream breaks there. Begun on a slide of its own (after a break or a
    // heading, with perhaps its music), no break: one there would start
    // the stream's Sanctus a step after the sanctuary's, each screen
    // holding in turn.
    let text_before = line > 0
        || doc.blocks[..at]
            .iter()
            .rev()
            .take_while(|b| !matches!(b, Block::Heading { .. } | Block::SlideBreak))
            .any(|b| matches!(b, Block::Paragraph { .. }) && !is_rubric_block(b));
    let mut out = doc.clone();
    // Begun partway through a block: the Sanctus becomes a block of its own.
    if line > 0 {
        if let Block::Paragraph { on: _, role, lines } = &mut out.blocks[at] {
            let rest = lines.split_off(line);
            let role = role.clone();
            out.blocks.insert(at + 1, Block::Paragraph { on: None, role, lines: rest });
            at += 1;
        }
    }
    if let Block::Paragraph { on: _, role, lines } = &mut out.blocks[at] {
        *role = None;
        // Sung lines stand level (no indents), as a hymn's.
        for line in lines.iter_mut() {
            *line = crate::document::split_indent(line).1;
        }
    }
    let apart = || Block::OutputBreak { output: Output::Stream };
    out.blocks.insert(at + 1, apart());
    if text_before {
        out.blocks.insert(at, apart());
    }
    Some(out)
}

/// How much of a reading's last verse the operator's step shows.
const READING_END_CHARS: usize = 160;

/// A reading's ending (the text of its first line after the scripture,
/// "The Word of the Lord.") and the end of its last verse, as much as fits
/// ("…and they shall be my people."). `None` without the reading's text or
/// an ending after it.
fn reading_end(doc: &LiturgyDocument) -> Option<(String, String)> {
    let last = doc.blocks.iter().rposition(|b| matches!(b, Block::Paragraph { role: None, .. }))?;
    let ending = doc.blocks[last + 1..]
        .iter()
        .find(|b| matches!(b, Block::Paragraph { role: Some(r), .. } if !r.is_rubric()))?
        .plain_text();
    let text = crate::bible::without_verse_numbers(&doc.blocks[last].plain_text());
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return None;
    }
    let words = if text.chars().count() <= READING_END_CHARS {
        text
    } else {
        let cut: String = text.chars().rev().take(READING_END_CHARS).collect::<Vec<_>>().into_iter().rev().collect();
        // From a whole word.
        let from = cut.find(' ').map(|i| i + 1).unwrap_or(0);
        format!("…{}", &cut[from..])
    };
    Some((ending, words))
}

/// A Eucharistic Prayer with the Proper Preface in its place, in the
/// prayer's rite (`rite: I` in its front matter, else Rite II). `None`: no
/// preface, or a prayer without its place for one (C, D).
pub fn preface_in(doc: &LiturgyDocument, preface: Option<&crate::bcp::PrefaceEntry>) -> Option<LiturgyDocument> {
    let rite = if doc.meta.extra("rite") == Some("I") { crate::bcp::Rite::One } else { crate::bcp::Rite::Two };
    crate::bcp::with_preface(doc, preface?.text(rite)?)
}

/// Plan-level settings for one cue (`title`, `type`, `[cue.sanctuary]`,
/// `[cue.stream]` in TOML).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CueOverrides {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<ElementCategory>,
    #[serde(default, skip_serializing_if = "CueLooks::is_empty")]
    pub looks: CueLooks,
    /// How the item appears in the bulletin; `None` for its default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bulletin: Option<crate::bulletin::BulletinStyle>,
    /// How a hymn appears in the script; `None` for its default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<crate::bulletin::BulletinStyle>,
    /// How the item appears in the website bulletin; `None`: as in the
    /// printed bulletin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web: Option<crate::bulletin::BulletinStyle>,
    /// A Eucharistic Prayer whose Sanctus is sung: its slide is shown as a
    /// hymn (and kept a slide of its own).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sanctus_sung: bool,
    /// A hymn's verses sung (by number); `None`: all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verses: Option<Vec<u32>>,
}

/// What a cue needs from its service to resolve its derived fields.
#[derive(Debug, Clone, Copy, Default)]
pub struct BuildContext<'a> {
    pub color: Option<LiturgicalColor>,
    pub looks: Option<&'a BTreeMap<ElementCategory, CueLooks>>,
    /// Slides in the announcements deck, if the operator gave the count.
    pub deck_slides: Option<u32>,
    /// A bishop presides: Celebrant and Priest parts are shown as Bishop.
    pub bishop: bool,
    /// No deacon: Deacon parts are shown as Priest.
    pub no_deacon: bool,
    /// The slide layouts (how much text each slide type holds).
    pub templates: Option<&'a crate::template::Templates>,
    /// The Proper Preface for the Eucharistic Prayers that have one.
    pub preface: Option<&'static crate::bcp::PrefaceEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CueContent {
    /// Text / music slides from an `.ewm` file.
    Liturgy {
        /// Absolute path of the `.ewm` file; `None` for an unsaved item.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<PathBuf>,
        document: Box<LiturgyDocument>,
        /// The steps through the item, each with the sanctuary's slide.
        slides: Vec<Slide>,
        /// The live stream's slides, when they differ (see [`crate::fit`]).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        stream_slides: Vec<Slide>,
        /// The stream's slide at each step.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        stream_at: Vec<usize>,
    },
    /// The Google Slides announcements deck.
    Announcements {
        mode: AnnouncementMode,
        /// Positions to step through: the deck's slide count for a single
        /// pass when the service knows it, else 1 (derived).
        #[serde(default = "one")]
        slides: usize,
    },
}

fn one() -> usize {
    1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnnouncementMode {
    /// 9-second auto-advance loop until the operator moves on.
    Loop,
    /// One pass, advanced manually, with a quick exit to the next cue.
    SinglePass,
}

impl Cue {
    /// A cue showing an `.ewm` document.
    ///
    /// Derived fields are computed without service context; inserting the
    /// cue into a [`Service`] recomputes them with the service's colour and
    /// default looks.
    pub fn liturgy(
        id: impl Into<String>,
        document: LiturgyDocument,
        source: Option<PathBuf>,
        overrides: CueOverrides,
    ) -> Cue {
        Cue::assemble(
            id.into(),
            overrides,
            CueContent::Liturgy {
                source,
                document: Box::new(document),
                slides: Vec::new(),
                stream_slides: Vec::new(),
                stream_at: Vec::new(),
            },
        )
    }

    /// A cue that runs the announcements deck.
    pub fn announcements(id: impl Into<String>, mode: AnnouncementMode, overrides: CueOverrides) -> Cue {
        Cue::assemble(id.into(), overrides, CueContent::Announcements { mode, slides: 1 })
    }

    fn assemble(id: String, overrides: CueOverrides, content: CueContent) -> Cue {
        let placeholder = ResolvedLook::complete(&Look::default());
        let mut cue = Cue {
            id,
            title: String::new(),
            category: ElementCategory::Other,
            color: None,
            caption: String::new(),
            sanctuary: placeholder.clone(),
            stream: placeholder,
            overrides,
            modified: false,
            content,
            unknown: UnknownSettings::new(),
        };
        cue.rebuild(&BuildContext::default());
        cue
    }

    /// Recomputes every derived field from the content, the overrides and
    /// the service context.
    pub fn rebuild(&mut self, ctx: &BuildContext) {
        let o = &self.overrides;
        let mut file_background = None;
        match &mut self.content {
            CueContent::Liturgy { document, .. } => {
                let meta = &document.meta;
                self.category = o.category.unwrap_or_else(|| meta.effective_category());
                self.color = meta.effective_color().or(ctx.color);
                self.title = o.title.clone().filter(|t| !t.is_empty()).unwrap_or_else(|| meta.service_title());
                file_background = meta.default_background.clone();
                // The caption names the item itself (the hymn's real title),
                // not the timeline label ("Processional Hymn").
                let mut caption_meta = meta.clone();
                caption_meta.title = meta.service_title();
                if caption_meta.title.is_empty() {
                    caption_meta.title = self.title.clone();
                }
                caption_meta.category = Some(self.category);
                self.caption = caption_meta.lower_third_caption();
            }
            CueContent::Announcements { mode, slides } => {
                // A single pass steps through the deck when its length is known.
                *slides = match (mode, ctx.deck_slides) {
                    (AnnouncementMode::SinglePass, Some(n)) if n > 0 => n as usize,
                    _ => 1,
                };
                self.category = o.category.unwrap_or(ElementCategory::Announcements);
                self.color = ctx.color;
                self.title = o.title.clone().filter(|t| !t.is_empty()).unwrap_or_else(|| "Announcements".into());
                self.caption = self.title.clone();
            }
        }
        if self.title.is_empty() {
            self.title = "Untitled".into();
        }

        // Looks: built-in default < service default < file < cue override.
        let service_default = ctx.looks.and_then(|m| m.get(&self.category));
        let reading_text = self.shows_reading_text();
        for output in Output::ALL {
            let mut look = default_look(self.category, output);
            // A reading's text on the stream: the paper bar, not the lower
            // third (too small for scripture).
            if reading_text && output == Output::Stream {
                look = reading_text_look(output, self.reading_paper());
            }
            if let Some(d) = service_default {
                look = look.layered(d.get(output));
            }
            if output == Output::Sanctuary {
                if let Some(bg) = &file_background {
                    look = look.layered(&Look { background: Some(bg.clone()), ..Default::default() });
                }
            }
            look = look.layered(self.overrides.looks.get(output));
            let resolved = ResolvedLook::complete(&look);
            match output {
                Output::Sanctuary => self.sanctuary = resolved,
                Output::Stream => self.stream = resolved,
            }
        }
        self.fit_slides(ctx);
    }

    /// A reading whose scripture is shown on the slides (`slide_text: true`).
    fn shows_reading_text(&self) -> bool {
        self.category == ElementCategory::Reading
            && matches!(&self.content, CueContent::Liturgy { document, .. } if document.meta.extra(SLIDE_TEXT) == Some("true"))
    }

    /// The paper a reading's or the Gospel's text is shown on (`slide_paper`).
    fn reading_paper(&self) -> Paper {
        match &self.content {
            CueContent::Liturgy { document, .. } if document.meta.extra(SLIDE_PAPER) == Some("heavy") => Paper::Heavy,
            _ => Paper::Old,
        }
    }

    /// The slides of both screens, fitted to their slide types.
    fn fit_slides(&mut self, ctx: &BuildContext) {
        let category = self.category;
        let reading_paper = self.reading_paper();
        let sanctus_is_sung = self.overrides.sanctus_sung;
        let verses = self.overrides.verses.clone();
        let sanctuary_key = crate::fit::slide_type(Output::Sanctuary, self.sanctuary.layout, category);
        let stream_key = crate::fit::slide_type(Output::Stream, self.stream.layout, category);
        let CueContent::Liturgy { document, slides, stream_slides, stream_at, .. } = &mut self.content else {
            return;
        };
        // A hymn's words said instead of sung (the Sanctus, said): said by
        // all, so the people's (bold), on a prayer's layout.
        let said = document.meta.effective_category() == ElementCategory::Hymn && category != ElementCategory::Hymn;
        // A reading's slides show its title and responses; the scripture
        // itself only when the item asks (`slide_text: true`). The bulletin
        // and script print it in full either way.
        let reading = matches!(category, ElementCategory::Reading | ElementCategory::Gospel)
            && document.meta.extra(SLIDE_TEXT) != Some("true");
        let keep = |b: &Block| !(reading && matches!(b, Block::Paragraph { role: None, .. }));
        let text_shown = matches!(category, ElementCategory::Reading | ElementCategory::Gospel) && !reading;
        let paper = text_shown && self.sanctuary == ResolvedLook::complete(&default_look(category, Output::Sanctuary));
        // The Gospel keeps its glass bar on the stream for the music and the
        // announcement; its scripture goes on the paper bar (same text area).
        let paper_stream = text_shown
            && category == ElementCategory::Gospel
            && self.stream == ResolvedLook::complete(&default_look(category, Output::Stream));
        // A reading's text on the stream is on the paper bar, but its first
        // slide (the title) stays the usual lower third; unless the reading
        // (or the service, for readings) has a stream look of its own.
        let lower_third_title = text_shown
            && category == ElementCategory::Reading
            && self.stream == ResolvedLook::complete(&reading_text_look(Output::Stream, reading_paper));
        let none = crate::template::Templates::new();
        let templates = ctx.templates.unwrap_or(&none);
        // Made slides (and imported pages) stay as made on both screens.
        let made = document.meta.is_made_slides();
        let fitted_for =
            |key| if made { crate::fit::Capacity::AS_WRITTEN } else { crate::fit::capacity(key, templates) };
        let sanctuary = fitted_for(sanctuary_key);
        let stream = fitted_for(stream_key);
        // The Proper Preface goes into the prayer where the rubric says.
        let with_preface =
            (category == ElementCategory::EucharisticPrayer).then(|| preface_in(document, ctx.preface)).flatten();
        let document: &LiturgyDocument = with_preface.as_ref().unwrap_or(document);
        // The Sanctus sung: a slide of its own, shown as a hymn.
        let sung = (category == ElementCategory::EucharisticPrayer && sanctus_is_sung)
            .then(|| sanctus_sung(document))
            .flatten();
        let document: &LiturgyDocument = sung.as_ref().unwrap_or(document);
        // A hymn's verses not sung are left out.
        let only = (category == ElementCategory::Hymn)
            .then(|| verses.as_deref().map(|v| crate::hymn::sung_verses(document, v)))
            .flatten();
        let document: &LiturgyDocument = only.as_ref().unwrap_or(document);
        // A reading's verse numbers, only if it asks for them.
        let numberless = (matches!(category, ElementCategory::Reading | ElementCategory::Gospel)
            && document.meta.extra(SLIDE_VERSE_NUMBERS) != Some("true"))
        .then(|| crate::bible::hide_verse_numbers(document));
        let document: &LiturgyDocument = numberless.as_ref().unwrap_or(document);
        // The space between paragraphs is for the page only.
        let close = crate::document::without_blank_lines(document);
        let document: &LiturgyDocument = close.as_ref().unwrap_or(document);
        let fitted = crate::fit::fit(document, sanctuary, stream, &keep);
        *slides = fitted.steps;
        *stream_slides = fitted.stream;
        *stream_at = fitted.stream_at;
        // A reading's or the Gospel's text on the sanctuary: its scripture
        // slides on paper, its title and responses still title cards;
        // unless the item (or the service, for its type) has a look of its own.
        let scripture = |s: &Slide| s.blocks.iter().any(|b| matches!(b, Block::Paragraph { role: None, .. }));
        if paper {
            let look = ResolvedLook::complete(&reading_text_look(Output::Sanctuary, reading_paper));
            for slide in slides.iter_mut().filter(|s| scripture(s)) {
                slide.sanctuary = Some(look.clone());
            }
        }
        if paper_stream {
            let look = ResolvedLook::complete(&reading_text_look(Output::Stream, reading_paper));
            let list = if stream_slides.is_empty() { &mut *slides } else { &mut *stream_slides };
            for slide in list.iter_mut().filter(|s| scripture(s)) {
                slide.stream = Some(look.clone());
            }
        }
        if lower_third_title {
            let list = if stream_slides.is_empty() { &mut *slides } else { &mut *stream_slides };
            if let Some(first) = list.first_mut().filter(|s| !scripture(s)) {
                first.stream = Some(ResolvedLook::complete(&default_look(category, Output::Stream)));
            }
        }
        // A reading shown by its title: a step for the operator between the
        // title and the ending, with the end of the last verse.
        if reading {
            if let Some((ending, words)) = reading_end(document) {
                let n = slides.len();
                let at = slides
                    .iter()
                    .position(|s| s.blocks.iter().any(|b| b.plain_text() == ending))
                    .unwrap_or(n.saturating_sub(1));
                if at >= 1 && at < n {
                    let mut hold = slides[at - 1].clone();
                    hold.operator = Some(words);
                    slides.insert(at, hold);
                    if !stream_at.is_empty() {
                        let before = stream_at[at - 1];
                        stream_at.insert(at, before);
                    }
                }
            }
        }
        if sung.is_some() {
            // The hymn's look (with the service's own for hymns, if it has one).
            let hymn = |output: Output| {
                let mut look = default_look(ElementCategory::Hymn, output);
                if let Some(d) = ctx.looks.and_then(|m| m.get(&ElementCategory::Hymn)) {
                    look = look.layered(d.get(output));
                }
                ResolvedLook::complete(&look)
            };
            for slide in slides.iter_mut().chain(stream_slides.iter_mut()) {
                if slide.blocks.iter().any(is_sanctus) {
                    slide.sanctuary = Some(hymn(Output::Sanctuary));
                    slide.stream = Some(hymn(Output::Stream));
                }
            }
        }
        if said {
            for slide in slides.iter_mut().chain(stream_slides.iter_mut()) {
                for block in &mut slide.blocks {
                    if let Block::Paragraph { role: role @ None, .. } = block {
                        *role = Some(crate::role::Role::People);
                    }
                }
            }
        }
        if ctx.bishop || ctx.no_deacon {
            for slide in slides.iter_mut().chain(stream_slides.iter_mut()) {
                for block in &mut slide.blocks {
                    if let Block::Paragraph { role: Some(r), .. } = block {
                        *r = r.at_service(ctx.bishop, ctx.no_deacon);
                    }
                }
            }
        }
    }

    /// Number of navigable positions in this cue. Always at least 1 so that an
    /// empty or non-slide cue (announcements) can still be selected.
    pub fn slide_count(&self) -> usize {
        match &self.content {
            CueContent::Liturgy { slides, .. } => slides.len().max(1),
            CueContent::Announcements { slides, .. } => (*slides).max(1),
        }
    }

    pub fn slide(&self, index: usize) -> Option<&Slide> {
        match &self.content {
            CueContent::Liturgy { slides, .. } => slides.get(index),
            CueContent::Announcements { .. } => None,
        }
    }

    pub fn document(&self) -> Option<&LiturgyDocument> {
        match &self.content {
            CueContent::Liturgy { document, .. } => Some(document),
            CueContent::Announcements { .. } => None,
        }
    }

    pub fn source(&self) -> Option<&Path> {
        match &self.content {
            CueContent::Liturgy { source, .. } => source.as_deref(),
            CueContent::Announcements { .. } => None,
        }
    }
}

impl Service {
    /// Slide counts per cue — the shape the navigation state machine needs.
    pub fn outline(&self) -> Vec<usize> {
        self.cues.iter().map(Cue::slide_count).collect()
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.cues.iter().position(|c| c.id == id)
    }

    pub fn cue(&self, id: &str) -> Option<&Cue> {
        self.cues.iter().find(|c| c.id == id)
    }

    /// The context cues are resolved in.
    pub fn context(&self) -> BuildContext<'_> {
        BuildContext {
            color: self.color,
            looks: Some(&self.looks),
            deck_slides: self.deck_slides,
            bishop: self.bishop,
            no_deacon: self.no_deacon,
            preface: self.preface_entry(),
            templates: Some(&self.templates),
        }
    }

    /// Recomputes every cue's derived fields (after service-wide changes).
    /// The Proper Preface in use: the one chosen, else the date's.
    pub fn preface_entry(&self) -> Option<&'static crate::bcp::PrefaceEntry> {
        match self.preface.as_deref() {
            Some("none") => None,
            Some(name) => crate::bcp::preface(name),
            None => {
                let date = self.date.as_deref()?.parse().ok()?;
                crate::bcp::preface(&crate::lectionary::preface_for(date, None)?)
            }
        }
    }

    pub fn rebuild_all(&mut self) {
        self.preface_used = self.preface_entry().map(|p| p.name.clone());
        let ctx = BuildContext {
            color: self.color,
            looks: Some(&self.looks),
            deck_slides: self.deck_slides,
            bishop: self.bishop,
            no_deacon: self.no_deacon,
            preface: self.preface_entry(),
            templates: Some(&self.templates),
        };
        for cue in &mut self.cues {
            cue.rebuild(&ctx);
        }
    }

    /// The colour lower thirds are keyed on.
    pub fn key_color(&self) -> &str {
        self.stream_key.as_deref().unwrap_or(DEFAULT_KEY_COLOR)
    }

    /// Sets (or with an empty look, clears) the service default look for
    /// every item of `category` on `output`.
    pub fn set_default_look(&mut self, category: ElementCategory, output: Output, look: Look) {
        let entry = self.looks.entry(category).or_default();
        *entry.get_mut(output) = look;
        if entry.is_empty() {
            self.looks.remove(&category);
        }
        self.modified = true;
        self.rebuild_all();
    }

    /// True if anything needs saving.
    pub fn has_unsaved_changes(&self) -> bool {
        self.modified || self.cues.iter().any(|c| c.modified)
    }

    /// An id derived from `stem` that no cue uses yet.
    pub fn unique_id(&self, stem: &str) -> String {
        let base = match slug(stem) {
            s if s.is_empty() => "item".to_string(),
            s => s,
        };
        if self.index_of(&base).is_none() {
            return base;
        }
        (2..).map(|n| format!("{base}-{n}")).find(|id| self.index_of(id).is_none()).expect("unbounded")
    }

    /// Wraps a single document as a one-cue service (quick preview / editing).
    pub fn from_document(document: LiturgyDocument, source: Option<PathBuf>) -> Service {
        let mut service = Service {
            title: document.meta.title.clone(),
            season: document.meta.season,
            color: document.meta.effective_color(),
            ..Default::default()
        };
        let id = service.unique_id(&document.meta.title);
        service.cues.push(Cue::liturgy(id, document, source, CueOverrides::default()));
        service.rebuild_all();
        service
    }

    // ---- editing ---------------------------------------------------------

    /// Replaces a liturgy cue's document and marks the cue modified.
    pub fn set_document(&mut self, id: &str, document: LiturgyDocument) -> Result<(), ServiceError> {
        self.put_document(id, document, true)
    }

    /// [`Service::set_document`] for a Prayers of the People with the
    /// service's names read into its places (see [`crate::names::weave`]):
    /// the one change the Prayer Book's text takes in a service.
    pub fn set_woven_document(&mut self, id: &str, document: LiturgyDocument) -> Result<(), ServiceError> {
        self.put_document(id, document, false)
    }

    fn put_document(&mut self, id: &str, document: LiturgyDocument, guard: bool) -> Result<(), ServiceError> {
        let i = self.position(id)?;
        let ctx = BuildContext {
            color: self.color,
            looks: None,
            deck_slides: self.deck_slides,
            bishop: self.bishop,
            no_deacon: self.no_deacon,
            preface: self.preface_entry(),
            templates: None,
        };
        let Service { cues, looks, templates, .. } = self;
        let cue = &mut cues[i];
        match &mut cue.content {
            // The Prayer Book's text stays as it is: a change becomes a
            // parish version (which carries `created`).
            CueContent::Liturgy { document: d, .. }
                if guard
                    && d.meta.is_prayer_book_text()
                    && document.meta.extra("created").is_none()
                    && **d != document =>
            {
                return Err(ServiceError::Edit(format!(
                    "“{}” is the Prayer Book's text and cannot be changed. Make a parish version to edit it.",
                    cue.title
                )));
            }
            CueContent::Liturgy { document: d, .. } => {
                // A hymn slot keeps its place ("Entrance Hymn") when the
                // hymn itself is named.
                if cue.category == ElementCategory::Hymn
                    && cue.overrides.title.is_none()
                    && crate::hymn::is_slot_title(&cue.title)
                    && document.meta.title != cue.title
                {
                    cue.overrides.title = Some(cue.title.clone());
                }
                **d = document
            }
            CueContent::Announcements { .. } => {
                return Err(ServiceError::Edit(format!("`{}` is an announcements cue and has no text", cue.title)))
            }
        }
        cue.modified = true;
        cue.rebuild(&BuildContext { looks: Some(looks), templates: Some(templates), ..ctx });
        Ok(())
    }

    /// Sets a cue's plan-level overrides.
    pub fn set_overrides(&mut self, id: &str, overrides: CueOverrides) -> Result<(), ServiceError> {
        let i = self.position(id)?;
        let ctx = BuildContext {
            color: self.color,
            looks: None,
            deck_slides: self.deck_slides,
            bishop: self.bishop,
            no_deacon: self.no_deacon,
            preface: self.preface_entry(),
            templates: None,
        };
        let Service { cues, looks, templates, .. } = self;
        cues[i].overrides = overrides;
        cues[i].rebuild(&BuildContext { looks: Some(looks), templates: Some(templates), ..ctx });
        self.modified = true;
        Ok(())
    }

    /// Records that a liturgy cue's document is now stored at `path`.
    pub fn mark_cue_saved(&mut self, id: &str, path: PathBuf) -> Result<(), ServiceError> {
        let cue = self.cue_mut(id)?;
        if let CueContent::Liturgy { source, .. } = &mut cue.content {
            if source.as_deref() != Some(path.as_path()) {
                *source = Some(path);
                self.modified = true;
            }
        }
        // Re-borrow: `self.modified` above ended the first borrow.
        self.cue_mut(id)?.modified = false;
        Ok(())
    }

    /// Inserts `cue` at `index` (clamped), giving it a unique id. Returns the id.
    pub fn insert_cue(&mut self, index: usize, mut cue: Cue) -> String {
        if cue.id.is_empty() {
            cue.id = self.unique_id(&cue.title);
        } else if self.index_of(&cue.id).is_some() {
            cue.id = self.unique_id(&cue.id);
        }
        cue.rebuild(&self.context());
        let id = cue.id.clone();
        self.cues.insert(index.min(self.cues.len()), cue);
        self.modified = true;
        id
    }

    pub fn remove_cue(&mut self, id: &str) -> Result<Cue, ServiceError> {
        let i = self.index_of(id).ok_or_else(|| ServiceError::Edit(format!("no cue `{id}`")))?;
        self.modified = true;
        Ok(self.cues.remove(i))
    }

    /// Moves a cue so that it ends up at index `to` (clamped).
    pub fn move_cue(&mut self, id: &str, to: usize) -> Result<(), ServiceError> {
        let from = self.index_of(id).ok_or_else(|| ServiceError::Edit(format!("no cue `{id}`")))?;
        let to = to.min(self.cues.len() - 1);
        if from != to {
            let cue = self.cues.remove(from);
            self.cues.insert(to, cue);
            self.modified = true;
        }
        Ok(())
    }

    /// Where the slide at `pos` in `self` ended up in `after`, following the
    /// cue by id. The slide index is clamped if the cue lost slides.
    pub fn remap_position(&self, pos: CuePosition, after: &Service) -> Option<CuePosition> {
        let id = &self.cues.get(pos.cue)?.id;
        let cue = after.index_of(id)?;
        let slide = pos.slide.min(after.cues[cue].slide_count() - 1);
        Some(CuePosition { cue, slide })
    }

    fn position(&self, id: &str) -> Result<usize, ServiceError> {
        self.index_of(id).ok_or_else(|| ServiceError::Edit(format!("no cue `{id}`")))
    }

    fn cue_mut(&mut self, id: &str) -> Result<&mut Cue, ServiceError> {
        self.cues.iter_mut().find(|c| c.id == id).ok_or_else(|| ServiceError::Edit(format!("no cue `{id}`")))
    }

    // ---- plan files ------------------------------------------------------

    /// Reads a TOML plan and every `.ewm` file it references (paths are
    /// relative to the plan's directory).
    pub fn load_plan(path: impl AsRef<Path>) -> Result<Loaded, ServiceError> {
        let path = path.as_ref();
        let src = std::fs::read_to_string(path)
            .map_err(|e| ServiceError::Io { path: path.display().to_string(), message: e.to_string() })?;
        let base = path.parent().unwrap_or_else(|| Path::new("."));
        let mut loaded = Self::from_plan_str(&src, base)?;
        loaded.service.plan_path = Some(path.to_path_buf());
        Ok(loaded)
    }

    /// Like [`Service::load_plan`] but from TOML text with an explicit base directory.
    pub fn from_plan_str(toml_src: &str, base_dir: &Path) -> Result<Loaded, ServiceError> {
        Self::from_plan_with(toml_src, |file| {
            let full = base_dir.join(file);
            let src = std::fs::read_to_string(&full).map_err(|e| format!("could not read {}: {e}", full.display()))?;
            Ok((src, Some(full)))
        })
    }

    /// Builds a service from TOML text, fetching each cue's `.ewm` source
    /// through `read(file) -> (text, resolved path)`. Lets callers load plans
    /// from somewhere other than the file system (e.g. embedded examples).
    pub fn from_plan_with(
        toml_src: &str,
        mut read: impl FnMut(&Path) -> Result<(String, Option<PathBuf>), String>,
    ) -> Result<Loaded, ServiceError> {
        if let Some(format) = newer_format(toml_src) {
            return Err(ServiceError::Newer { format });
        }
        let plan: ServicePlan = toml::from_str(toml_src).map_err(|e| ServiceError::Plan(e.message().to_string()))?;
        let mut warnings = Vec::new();
        let unknown: BTreeSet<&str> =
            plan.unknown.keys().chain(plan.cues.iter().flat_map(|c| c.unknown.keys())).map(String::as_str).collect();
        if !unknown.is_empty() {
            warnings.push(format!(
                "This service has settings this version doesn't know ({}). They are kept, but not used here.",
                unknown.into_iter().collect::<Vec<_>>().join(", ")
            ));
        }

        let season = plan.season.as_deref().map(str::parse::<Season>).transpose().map_err(ServiceError::Plan)?;
        let color = plan
            .color
            .as_deref()
            .map(str::parse::<LiturgicalColor>)
            .transpose()
            .map_err(ServiceError::Plan)?
            .or_else(|| season.map(Season::default_color));

        let mut service = Service {
            title: plan.title,
            date: plan.date,
            time: plan.time,
            bishop: plan.bishop,
            no_deacon: plan.no_deacon,
            liturgy: plan.liturgy,
            season,
            color,
            announcements_deck: plan.announcements_deck,
            stream_key: plan.stream_key,
            background_set: plan.background_set.filter(|s| !s.is_empty()),
            deck_slides: plan.deck_slides.filter(|n| *n > 0),
            looks: plan.looks,
            rite: plan.rite.as_deref().and_then(crate::bcp::Rite::parse),
            track: plan.track.filter(|t| matches!(t, 1 | 2)),
            bible: plan.bible.as_deref().and_then(crate::bible::BibleVersion::parse),
            prelude: plan.prelude.filter(|m| !m.is_unset()),
            postlude: plan.postlude.filter(|m| !m.is_unset()),
            prayer_names: plan.prayer_names,
            preface: plan.preface.filter(|p| !p.trim().is_empty()),
            paper: plan.paper,
            font: plan.font.filter(|f| !f.trim().is_empty()),
            header_font: plan.header_font.filter(|f| !f.trim().is_empty()),
            cover_layout: plan.cover_layout,
            cover_size: plan.cover_size,
            cover_caption: plan.cover_caption.filter(|c| !c.trim().is_empty()),
            cover_above: plan.cover_above.filter(|c| !c.trim().is_empty()),
            cover_day: plan.cover_day.filter(|c| !c.trim().is_empty()),
            cover_when: plan.cover_when.filter(|c| !c.trim().is_empty()),
            cover_image: plan.cover_image.filter(|p| !p.trim().is_empty()),
            bulletin_fit: plan.bulletin_fit,
            back_page: plan.back_page.filter(|p| !p.trim().is_empty()),
            no_back_page: plan.no_back_page,
            unknown: plan.unknown,
            ..Default::default()
        };

        for (i, pc) in plan.cues.into_iter().enumerate() {
            let n = i + 1;
            let cue_err = |message: String| ServiceError::Cue { cue: n, message };
            let mut looks = CueLooks { sanctuary: pc.sanctuary, stream: pc.stream };
            // `background = "…"` (older plans) is the sanctuary background.
            if looks.sanctuary.background.is_none() {
                looks.sanctuary.background = pc.background;
            }
            let overrides = CueOverrides {
                title: pc.title,
                category: pc.category.as_deref().map(str::parse::<ElementCategory>).transpose().map_err(cue_err)?,
                looks,
                bulletin: pc.bulletin.as_deref().and_then(crate::bulletin::BulletinStyle::parse),
                script: pc.script.as_deref().and_then(crate::bulletin::BulletinStyle::parse),
                web: pc.web.as_deref().and_then(crate::bulletin::BulletinStyle::parse),
                sanctus_sung: pc.sanctus_sung,
                verses: pc.verses,
            };
            let mut cue = match (&pc.file, pc.announcements) {
                (Some(_), Some(_)) => return Err(cue_err("a cue may have `file` or `announcements`, not both".into())),
                (None, None) => return Err(cue_err("a cue needs `file` or `announcements`".into())),
                (None, Some(mode)) => Cue::announcements(service.unique_id("announcements"), mode, overrides),
                (Some(file), None) => {
                    // Plans saved on Windows by older versions wrote `liturgies\x.ewm`;
                    // read either separator on every computer.
                    let file = &plan_file_path(file);
                    let (src, resolved) = read(file).map_err(cue_err)?;
                    let parsed = ewm::parse(&src).map_err(|e| cue_err(format!("{}: {e}", file.display())))?;
                    warnings.extend(
                        parsed.warnings.iter().map(|w| format!("{}:{}: {}", file.display(), w.line, w.message)),
                    );
                    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("item");
                    let mut document = parsed.document;
                    // The translation's initials no longer end a reading.
                    let category = document.meta.effective_category();
                    let mut tidied = matches!(category, ElementCategory::Reading | ElementCategory::Gospel)
                        && crate::bible::strip_version_note(&mut document);
                    // A Gospel made before its slides were in the order they
                    // are used (music, announcement, title, response).
                    let announced =
                        document.blocks.iter().any(|b| b.plain_text().starts_with("The Holy Gospel of our Lord"));
                    if category == ElementCategory::Gospel && announced {
                        let ordered = crate::propers::arrange_gospel(&document, None);
                        if ordered != document {
                            document = ordered;
                            tidied = true;
                        }
                    }
                    let mut cue = Cue::liturgy(service.unique_id(stem), document, resolved, overrides);
                    cue.modified = tidied;
                    cue
                }
            };
            cue.unknown = pc.unknown;
            service.cues.push(cue);
        }
        service.rebuild_all();
        Ok(Loaded { service, warnings })
    }

    /// Saves the service to `plan_path`: items that have never been saved get
    /// a file in `liturgies/` beside the plan, every modified item is written,
    /// then the plan itself. Afterwards nothing is marked modified.
    pub fn save_to(&mut self, plan_path: &Path) -> Result<(), ServiceError> {
        // Paths inside the parish library folder are saved relative to it.
        if let Some(root) = self.library_root.clone() {
            self.make_portable(&root);
        }
        let io = |path: &Path, e: std::io::Error| ServiceError::Io {
            path: path.display().to_string(),
            message: e.to_string(),
        };
        let dir = plan_path.parent().unwrap_or_else(|| Path::new(".")).join("liturgies");

        let mut taken: Vec<PathBuf> = self.cues.iter().filter_map(|c| c.source().map(Path::to_path_buf)).collect();
        for cue in &mut self.cues {
            let title = cue.title.clone();
            if let CueContent::Liturgy { source: source @ None, .. } = &mut cue.content {
                std::fs::create_dir_all(&dir).map_err(|e| io(&dir, e))?;
                let stem = match slug(&title) {
                    s if s.is_empty() => "item".to_string(),
                    s => s,
                };
                let mut file = dir.join(format!("{stem}.{}", ewm::EXTENSION));
                let mut n = 2;
                while file.exists() || taken.contains(&file) {
                    file = dir.join(format!("{stem}-{n}.{}", ewm::EXTENSION));
                    n += 1;
                }
                taken.push(file.clone());
                *source = Some(file);
                cue.modified = true;
            }
        }

        let plan = self.to_plan_toml(plan_path)?;
        for cue in self.cues.iter().filter(|c| c.modified) {
            if let (Some(src), Some(doc)) = (cue.source(), cue.document()) {
                std::fs::write(src, ewm::to_string(doc)).map_err(|e| io(src, e))?;
            }
        }
        if let Some(parent) = plan_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| io(parent, e))?;
        }
        std::fs::write(plan_path, plan).map_err(|e| io(plan_path, e))?;

        self.plan_path = Some(plan_path.to_path_buf());
        self.modified = false;
        for cue in &mut self.cues {
            cue.modified = false;
        }
        Ok(())
    }

    /// Serialises the service as a TOML plan to be stored at `plan_path`.
    /// Cue files are written relative to the plan's directory where possible.
    ///
    /// Fails if a liturgy cue has never been saved to an `.ewm` file.
    pub fn to_plan_toml(&self, plan_path: &Path) -> Result<String, ServiceError> {
        let base = plan_path.parent().unwrap_or_else(|| Path::new(""));
        let cues = self
            .cues
            .iter()
            .map(|cue| {
                let (file, announcements) = match &cue.content {
                    CueContent::Liturgy { source: Some(src), .. } => match src.strip_prefix(base) {
                        // Relative paths are written with `/` so the plan opens on any computer.
                        Ok(rel) => {
                            let parts: Vec<_> = rel.components().map(|c| c.as_os_str().to_string_lossy()).collect();
                            (Some(PathBuf::from(parts.join("/"))), None)
                        }
                        Err(_) => (Some(src.clone()), None),
                    },
                    CueContent::Liturgy { source: None, .. } => {
                        return Err(ServiceError::Edit(format!(
                            "save “{}” to an .ewm file before saving the service",
                            cue.title
                        )))
                    }
                    CueContent::Announcements { mode, .. } => (None, Some(*mode)),
                };
                Ok(PlanCue {
                    file,
                    title: cue.overrides.title.clone(),
                    category: cue.overrides.category.map(|c| c.key().to_string()),
                    background: None,
                    announcements,
                    bulletin: cue.overrides.bulletin.map(|b| b.key().to_string()),
                    script: cue.overrides.script.map(|b| b.key().to_string()),
                    web: cue.overrides.web.map(|b| b.key().to_string()),
                    sanctus_sung: cue.overrides.sanctus_sung,
                    verses: cue.overrides.verses.clone(),
                    sanctuary: cue.overrides.looks.sanctuary.clone(),
                    stream: cue.overrides.looks.stream.clone(),
                    unknown: cue.unknown.clone(),
                })
            })
            .collect::<Result<Vec<_>, _>>()?;

        let plan = ServicePlan {
            format: None,
            title: self.title.clone(),
            date: self.date.clone(),
            time: self.time.clone(),
            bishop: self.bishop,
            no_deacon: self.no_deacon,
            liturgy: self.liturgy.clone(),
            season: self.season.map(|s| s.label().to_string()),
            // Only write a colour that differs from the season default.
            color: self.color.filter(|c| Some(*c) != self.season.map(Season::default_color)).map(|c| c.label().into()),
            announcements_deck: self.announcements_deck.clone(),
            stream_key: self.stream_key.clone(),
            background_set: self.background_set.clone(),
            deck_slides: self.deck_slides,
            rite: self.rite.filter(|r| *r == crate::bcp::Rite::One).map(|_| "I".into()),
            track: self.track.filter(|t| *t == 2),
            bible: self.bible.map(|b| b.initials().into()),
            prelude: self.prelude.clone().filter(|m| !m.is_unset()),
            postlude: self.postlude.clone().filter(|m| !m.is_unset()),
            prayer_names: self.prayer_names.clone(),
            preface: self.preface.clone(),
            paper: self.paper,
            font: self.font.clone(),
            header_font: self.header_font.clone(),
            cover_layout: self.cover_layout,
            cover_size: self.cover_size,
            cover_caption: self.cover_caption.clone(),
            cover_above: self.cover_above.clone(),
            cover_day: self.cover_day.clone(),
            cover_when: self.cover_when.clone(),
            cover_image: self.cover_image.clone(),
            bulletin_fit: self.bulletin_fit.clone(),
            back_page: self.back_page.clone(),
            no_back_page: self.no_back_page,
            looks: self.looks.clone(),
            cues,
            unknown: self.unknown.clone(),
        };
        toml::to_string(&plan).map_err(|e| ServiceError::Plan(e.to_string()))
    }
}

/// Result of loading a plan: the service plus non-fatal file warnings.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Loaded {
    pub service: Service,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ServiceError {
    #[error("could not read {path}: {message}")]
    Io { path: String, message: String },
    #[error("invalid service plan: {0}")]
    Plan(String),
    #[error(
        "this service was saved by a newer version of the apps (form {format}; this version reads up to {PLAN_FORMAT}). \
         Update this computer: ⚙ Settings → Updates…"
    )]
    Newer { format: u32 },
    #[error("cue {cue}: {message}")]
    Cue { cue: usize, message: String },
    #[error("{0}")]
    Edit(String),
}

/// On-disk TOML plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ServicePlan {
    /// See [`PLAN_FORMAT`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    format: Option<u32>,
    #[serde(default)]
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    time: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    bishop: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    no_deacon: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    liturgy: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    season: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    announcements_deck: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    background_set: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    deck_slides: Option<u32>,
    /// `"I"` or `"II"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rite: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    track: Option<u8>,
    /// `"NRSV"` or `"NRSVue"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bible: Option<String>,
    /// The Proper Preface's name, or "none" (unset: the date's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    preface: Option<String>,
    /// The bulletin's paper, when not the parish's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    paper: Option<crate::bulletin::BulletinPaper>,
    /// The bulletin's and script's fonts, when not the parish's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    font: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    header_font: Option<String>,
    /// Where the bulletin's cover picture goes, when not the parish's way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cover_layout: Option<crate::bulletin::CoverLayout>,
    /// The picture's size above the title on a title page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cover_size: Option<crate::bulletin::CoverSize>,
    /// A caption under the cover's picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cover_caption: Option<String>,
    /// Words above the cover's picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cover_above: Option<String>,
    /// The cover's day and date lines, when typed in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cover_day: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cover_when: Option<String>,
    /// The bulletin's cover picture, when not the parish logo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cover_image: Option<String>,
    /// The bulletin's back page from a Word file, when not the parish's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    back_page: Option<String>,
    /// No back page from Word for this service.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    no_back_page: bool,
    // Tables must follow plain values in TOML.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bulletin_fit: Option<crate::bulletin::BulletinFit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    prelude: Option<crate::music::Music>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    postlude: Option<crate::music::Music>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    prayer_names: Option<crate::names::ServiceNames>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    looks: BTreeMap<ElementCategory, CueLooks>,
    #[serde(default, rename = "cue")]
    cues: Vec<PlanCue>,
    #[serde(flatten)]
    unknown: UnknownSettings,
}

/// A cue's `file` from a plan, with `\` read as a folder separator: plans
/// saved on Windows by older versions wrote `liturgies\x.ewm`, which no
/// other computer could open. (`\` cannot be part of a file name on Windows.)
fn plan_file_path(file: &Path) -> PathBuf {
    match file.to_str() {
        Some(s) if s.contains('\\') => s.split(['\\', '/']).filter(|p| !p.is_empty()).collect(),
        _ => file.to_path_buf(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PlanCue {
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    background: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    announcements: Option<AnnouncementMode>,
    /// `reference`, `full`, `title` or `hidden`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bulletin: Option<String>,
    /// A hymn in the script, as `bulletin`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    script: Option<String>,
    /// The item in the website bulletin, as `bulletin` (none: as printed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    web: Option<String>,
    /// The Sanctus within a Eucharistic Prayer is sung.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    sanctus_sung: bool,
    /// A hymn's verses sung (unset: all).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    verses: Option<Vec<u32>>,
    #[serde(default, skip_serializing_if = "Look::is_empty")]
    sanctuary: Look,
    #[serde(default, skip_serializing_if = "Look::is_empty")]
    stream: Look,
    #[serde(flatten)]
    unknown: UnknownSettings,
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prayer_books_text_cannot_be_changed() {
        let mut s = Service::default();
        let bcp: LiturgyDocument =
            "---\ntitle: Collect for Purity\nbased_on: collect-for-purity\n---\n[Celebrant] Almighty God\n"
                .parse()
                .unwrap();
        let id = s.insert_cue(0, Cue::liturgy("c", bcp.clone(), None, CueOverrides::default()));
        let mut changed = bcp.clone();
        changed.meta.title = "Collect".into();
        assert!(s.set_document(&id, changed.clone()).is_err(), "no change to the BCP text");
        assert!(s.set_document(&id, bcp.clone()).is_ok(), "the same text is fine");
        // As a dated parish version it can change, and then change again.
        changed.meta.extra.push(("created".into(), "2026-11-14".into()));
        assert!(s.set_document(&id, changed.clone()).is_ok());
        changed.meta.title = "Collect (parish)".into();
        assert!(s.set_document(&id, changed).is_ok());
        assert_eq!(s.cues[0].document().unwrap().meta.title, "Collect (parish)");
    }

    #[test]
    fn the_proper_preface_is_said_where_the_prayer_says() {
        let a: LiturgyDocument = include_str!("../../../library/eucharistic-prayer-a.ewm").parse().unwrap();
        let one: LiturgyDocument = include_str!("../../../library/rite1/eucharistic-prayer-1.ewm").parse().unwrap();
        let c: LiturgyDocument = include_str!("../../../library/eucharistic-prayer-c.ewm").parse().unwrap();
        let mut s = Service { date: Some("2027-03-28".into()), ..Default::default() };
        for (id, doc) in [("a", a), ("one", one), ("c", c.clone())] {
            let at = s.cues.len();
            s.insert_cue(at, Cue::liturgy(id, doc, None, CueOverrides::default()));
        }
        s.rebuild_all();
        let text = |s: &Service, id: &str| {
            let cue = s.cue(id).unwrap();
            (0..cue.slide_count())
                .filter_map(|i| cue.slide(i))
                .flat_map(|sl| sl.blocks.iter().map(Block::plain_text))
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(s.preface_used.as_deref(), Some("Easter"));
        assert!(text(&s, "a").contains("But chiefly are we bound to praise you for the glorious resurrection"));
        assert!(text(&s, "one").contains("But chiefly are we bound to praise thee for the glorious resurrection"));
        let c_text = text(&s, "c");
        assert!(!c_text.contains("But chiefly"), "Prayer C has no Proper Preface");
        // In the bulletin and script too.
        let script = crate::bulletin::to_html(&crate::bulletin::script(&s, &Default::default()));
        assert!(script.contains("But chiefly are we bound to praise you"));
        // The parish may choose another, or none.
        s.preface = Some("The Lord's Day: Of God the Son".into());
        s.rebuild_all();
        assert!(text(&s, "a").contains("who on the first day of the week overcame death"));
        s.preface = Some("none".into());
        s.rebuild_all();
        assert!(!text(&s, "a").contains("But chiefly") && !text(&s, "a").contains("first day of the week"));
        assert_eq!(s.cue("c").unwrap().document(), Some(&c), "the prayer's own text is unchanged");
    }

    #[test]
    fn a_parish_prayers_sanctus_is_found_however_it_is_marked() {
        let doc = |text: &str| -> LiturgyDocument {
            format!("---\ntitle: EP\ntype: eucharistic_prayer\n---\n{text}").parse().unwrap()
        };
        // Marked for "Presider and People", without commas.
        let a = doc("[Presider] We praise you, saying:\n\n[Presider and People] **Holy holy holy Lord, God of power and might.**\n\n[Presider] Glory to you.\n");
        assert_eq!(sanctus_at(&a), Some((1, 0)));
        let sung = sanctus_sung(&a).unwrap();
        assert!(sung
            .blocks
            .iter()
            .any(|b| matches!(b, Block::Paragraph { role: None, .. }) && begins_holy(&b.plain_text())));
        // Partway through a block: split off as its own.
        let b = doc("[People] And so we join the saints and say:\nHoly, Holy, Holy Lord,\nheaven and earth are full of your glory.\n");
        assert_eq!(sanctus_at(&b), Some((0, 1)));
        let sung = sanctus_sung(&b).unwrap();
        let texts: Vec<String> = sung.blocks.iter().map(|x| x.plain_text()).filter(|t| !t.is_empty()).collect();
        assert_eq!(texts[0], "And so we join the saints and say:");
        assert!(texts[1].starts_with("Holy, Holy, Holy Lord,"));
        // A rubric that mentions it is not the Sanctus.
        let c = doc("[Rubric] *Holy, holy, holy is sung or said here.*\n");
        assert_eq!(sanctus_at(&c), None);
    }

    #[test]
    fn the_sanctus_sung_within_a_eucharistic_prayer() {
        // Rite I's is the people's too ("All").
        let one: LiturgyDocument = include_str!("../../../library/rite1/eucharistic-prayer-1.ewm").parse().unwrap();
        assert!(sanctus_sung(&one).is_some(), "Rite I: Holy, holy, holy, Lord God of Hosts");
        let a: LiturgyDocument = include_str!("../../../library/eucharistic-prayer-a.ewm").parse().unwrap();
        let sung = CueOverrides { sanctus_sung: true, ..Default::default() };
        let mut s = Service::default();
        s.insert_cue(0, Cue::liturgy("said", a.clone(), None, CueOverrides::default()));
        s.insert_cue(1, Cue::liturgy("sung", a, None, sung));
        let holy = |b: &Block| b.plain_text().starts_with("Holy, Holy, Holy");
        let sanctus_slides = |id: &str| -> Vec<Slide> {
            let CueContent::Liturgy { slides, stream_slides, .. } = &s.cue(id).unwrap().content else { panic!() };
            slides.iter().chain(stream_slides.iter()).filter(|sl| sl.blocks.iter().any(holy)).cloned().collect()
        };
        for sl in sanctus_slides("sung") {
            assert!(
                sl.blocks.iter().all(holy),
                "a slide of its own: {:?}",
                sl.blocks.iter().map(Block::plain_text).collect::<Vec<_>>()
            );
            assert_eq!(sl.sanctuary.as_ref().unwrap().layout, crate::look::Layout::Lyrics);
            assert_eq!(sl.stream.as_ref().unwrap().layout, crate::look::Layout::LeftPanelWide);
            assert!(matches!(&sl.blocks[0], Block::Paragraph { role: None, .. }), "sung: no speaker");
            if let Block::Paragraph { lines, .. } = &sl.blocks[0] {
                assert!(lines.iter().all(|l| crate::document::split_indent(l).0 == 0), "sung lines stand level");
            }
        }
        for sl in sanctus_slides("said") {
            assert!(sl.sanctuary.is_none() && sl.stream.is_none(), "said: the prayer's own look");
        }
        // The rest of the prayer keeps its look; the prayer's text is unchanged.
        let cue = s.cue("sung").unwrap();
        assert_eq!(cue.stream.layout, crate::look::Layout::BottomBar);
        assert!(cue.document().unwrap().blocks.iter().all(|b| !matches!(b, Block::OutputBreak { .. })));
    }

    #[test]
    fn a_sung_sanctus_under_its_own_heading_moves_both_screens_together() {
        let doc: LiturgyDocument = "---\ntitle: The Great Thanksgiving\ntype: eucharistic_prayer\nmusic_on: bulletin, script\n---\n# Sursum Corda\n\n[Priest] Therefore we praise you, who for ever sing this hymn to proclaim the glory of your Name:\n\n---\n\n# Sanctus\n\n![Sanctus](a.png){words}\n\n[All] **Holy, holy, holy Lord, God of power and might,**\n**heaven and earth are full of your glory.**\n\n---\n\n[Priest] We give thanks to you, O God.\n"
            .parse()
            .unwrap();
        let sung = CueOverrides { sanctus_sung: true, ..Default::default() };
        let mut s = Service::default();
        s.insert_cue(0, Cue::liturgy("sung", doc, None, sung));
        let CueContent::Liturgy { slides, stream_at, .. } = &s.cue("sung").unwrap().content else { panic!() };
        assert_eq!(slides.len(), 3, "one step each: the preface's end, the Sanctus, the prayer");
        assert!(
            stream_at.is_empty() || stream_at.windows(2).all(|w| w[0] < w[1]),
            "the stream never holds: {stream_at:?}"
        );
    }

    #[test]
    fn music_with_its_words_and_no_heading_is_one_step_a_slide() {
        let steps = |kind: &str, body: &str| {
            let doc: LiturgyDocument = format!("---\ntitle: T\ntype: {kind}\n---\n{body}").parse().unwrap();
            let mut s = Service::default();
            s.insert_cue(0, Cue::liturgy("music", doc, None, CueOverrides::default()));
            let CueContent::Liturgy { slides, stream_at, .. } = &s.cue("music").unwrap().content else { panic!() };
            (slides.len(), stream_at.clone())
        };
        let one = "![A](media/a.png){words}\n\n[Priest] Blessed be God.\n[People] **And blessed be his kingdom.**\n";
        assert_eq!(steps("acclamation", one), (1, vec![0]));
        let verse = |n: u32| format!("![{n}](media/{n}.png){{words}}\n\n[{n}] Verse {n}\n");
        let hymn = (1..=3).map(verse).collect::<Vec<_>>().join("\n---\n\n");
        assert_eq!(steps("hymn", &hymn), (3, vec![0, 1, 2]));
    }

    #[test]
    fn the_sanctus_said_or_sung() {
        let doc: LiturgyDocument = include_str!("../../../library/sanctus.ewm").parse().unwrap();
        let said = CueOverrides { category: Some(ElementCategory::Acclamation), ..Default::default() };
        let mut s = Service::default();
        s.insert_cue(0, Cue::liturgy("said", doc.clone(), None, said));
        s.insert_cue(1, Cue::liturgy("sung", doc, None, CueOverrides::default()));
        let roles = |id: &str| -> Vec<Option<crate::role::Role>> {
            s.cue(id)
                .unwrap()
                .slide(0)
                .unwrap()
                .blocks
                .iter()
                .filter_map(|b| match b {
                    Block::Paragraph { role, .. } => Some(role.clone()),
                    _ => None,
                })
                .collect()
        };
        assert!(roles("said").iter().all(|r| *r == Some(crate::role::Role::People)), "said by all");
        assert!(roles("sung").iter().all(Option::is_none), "sung: as a hymn");
        assert_eq!(s.cue("said").unwrap().sanctuary.layout, crate::look::Layout::Centered);
        assert_eq!(s.cue("sung").unwrap().sanctuary.layout, crate::look::Layout::Lyrics);
    }

    #[test]
    fn the_prayer_names_are_saved_with_the_service() {
        let dir = fixture("prayernames");
        let mut s = Service::load_plan(dir.join("service.toml")).unwrap().service;
        let mut names = crate::names::ServiceNames { checked: true, checked_by: "Rector".into(), ..Default::default() };
        names.names.insert("sick".into(), vec!["Mary".into(), "the Williams family".into()]);
        s.prayer_names = Some(names);
        let plan = dir.join("copy").join("service.toml");
        s.save_to(&plan).unwrap();
        assert!(std::fs::read_to_string(&plan).unwrap().contains("[prayer_names.names]"));
        assert_eq!(Service::load_plan(&plan).unwrap().service.prayer_names, s.prayer_names);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_prelude_is_saved_with_the_service() {
        let mut s = Service { title: "T".into(), ..Default::default() };
        s.prelude = Some(crate::music::Music::new("Adagio", "Johann Sebastian Bach, arr. by Homer Whitfield"));
        s.postlude = Some(crate::music::Music::default().with_bulletin(crate::bulletin::BulletinStyle::Hidden));
        s.insert_cue(
            0,
            Cue::liturgy("c", "---\ntitle: C\n---\nWords\n".parse().unwrap(), None, CueOverrides::default()),
        );
        let dir = std::env::temp_dir().join(format!("episco-prelude-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let plan = dir.join("service.toml");
        s.save_to(&plan).unwrap();
        assert!(std::fs::read_to_string(&plan).unwrap().contains("[prelude]"));
        let back = Service::load_plan(&plan).map(|l| l.service).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(back.prelude, s.prelude);
        assert_eq!(back.postlude, s.postlude, "a postlude left out of the bulletin is remembered");
    }

    #[test]
    fn a_hymn_slot_keeps_its_place_when_the_hymn_is_named() {
        let mut s = Service::default();
        let slot: LiturgyDocument = "---\ntitle: Entrance Hymn\ntype: hymn\n---\n_Choose this hymn_\n".parse().unwrap();
        let id = s.insert_cue(0, Cue::liturgy("h", slot.clone(), None, CueOverrides::default()));
        let mut hymn = slot.clone();
        hymn.meta.title = "Lift Up Your Heads".into();
        hymn.meta.hymn_number = Some("436".into());
        s.set_document(&id, hymn).unwrap();
        assert_eq!(s.cues[0].title, "Entrance Hymn");
        assert_eq!(s.cues[0].document().unwrap().meta.title, "Lift Up Your Heads");
    }

    #[test]
    fn a_reading_has_a_step_for_the_operator_at_its_end() {
        let src = "---\ntitle: The First Reading\ntype: reading\ncitation: Ezekiel 34:11-16\n---\n# The First Reading\n---\n[Reader] A Reading from Ezekiel.\n\nThus says the Lord God: I myself will search for my sheep.\n\nI will feed them with justice, and they shall lie down in good grazing land, and I will bind up the injured, and I will strengthen the weak, but the fat and the strong I will destroy.\n\n---\n\n[Reader] The Word of the Lord.\n[People] **Thanks be to God.**\n";
        let mut s = Service::default();
        let id = s.insert_cue(0, Cue::liturgy("r", src.parse().unwrap(), None, CueOverrides::default()));
        let cue = s.cue(&id).unwrap();
        let steps: Vec<&crate::document::Slide> = (0..cue.slide_count()).map(|i| cue.slide(i).unwrap()).collect();
        let at = steps.iter().position(|x| x.operator.is_some()).expect("an operator's step");
        let words = steps[at].operator.as_deref().unwrap();
        assert!(words.starts_with('…') && words.ends_with("the fat and the strong I will destroy."), "{words}");
        // Both screens keep the slide before; the ending follows.
        assert_eq!(steps[at].blocks, steps[at - 1].blocks);
        assert!(steps[at + 1].blocks.iter().any(|b| b.plain_text() == "The Word of the Lord."));
        // Without the reading's text, no such step.
        let bare = "---\ntitle: The Second Reading\ntype: reading\n---\n# The Second Reading\n---\n[Reader] A Reading from Romans.\n\n---\n\n[Reader] The Word of the Lord.\n[People] **Thanks be to God.**\n";
        let id = s.insert_cue(1, Cue::liturgy("b", bare.parse().unwrap(), None, CueOverrides::default()));
        let cue = s.cue(&id).unwrap();
        assert!((0..cue.slide_count()).all(|i| cue.slide(i).unwrap().operator.is_none()));
    }

    #[test]
    fn older_gospels_open_in_the_order_they_are_used() {
        let dir = std::env::temp_dir().join(format!("episco-gospel-order-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let old = "---\ntitle: The Holy Gospel\ntype: gospel\ncitation: Matthew 25:14-30\n---\n# The Holy Gospel\n---\n[Deacon] The Holy Gospel of our Lord Jesus Christ according to Matthew.\n[People] **Glory to you, Lord Christ.**\n\n---\n\n[Deacon] The Gospel of the Lord.\n[People] **Praise to you, Lord Christ.**\n";
        std::fs::write(dir.join("gospel.ewm"), old).unwrap();
        std::fs::write(dir.join("service.toml"), "title = \"T\"\n[[cue]]\nfile = \"gospel.ewm\"\n").unwrap();
        let s = Service::load_plan(dir.join("service.toml")).unwrap().service;
        let firsts: Vec<String> = (0..s.cues[0].slide_count())
            .map(|i| {
                s.cues[0].slide(i).unwrap().blocks.first().map(Block::plain_text).unwrap_or_else(|| "[title]".into())
            })
            .collect();
        assert_eq!(
            firsts,
            ["The Holy Gospel of our Lord Jesus Christ according to Matthew.", "[title]", "The Gospel of the Lord."]
        );
        assert!(s.cues[0].modified);
        // In order already: left alone.
        std::fs::write(dir.join("gospel.ewm"), crate::ewm::to_string(s.cues[0].document().unwrap())).unwrap();
        let again = Service::load_plan(dir.join("service.toml")).unwrap().service;
        assert!(!again.cues[0].modified);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn older_readings_lose_the_version_at_their_end() {
        let dir = std::env::temp_dir().join(format!("episco-version-note-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("reading.ewm"),
            "---\ntitle: First Reading\ntype: reading\nbible: NRSVue\n---\n# The First Reading\n---\nFor I know that my Redeemer lives. (NRSVue)\n\n---\n\n[Reader] The word of the Lord.\n",
        )
        .unwrap();
        std::fs::write(dir.join("service.toml"), "title = \"T\"\n[[cue]]\nfile = \"reading.ewm\"\n").unwrap();
        let s = Service::load_plan(dir.join("service.toml")).unwrap().service;
        let text = s.cues[0].document().unwrap().blocks.iter().map(Block::plain_text).collect::<Vec<_>>().join("|");
        assert!(text.contains("Redeemer lives.|") && !text.contains("(NRSVue)"), "{text}");
        assert!(s.cues[0].modified, "saved without it next time");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn readings_show_their_responses_unless_the_text_is_asked_for() {
        let src = "---\ntitle: First Reading\ntype: reading\ncitation: Job 19:23-27a\n---\n# The First Reading\n\n---\n\nO that my words were written down!\n\n---\n\nFor I know that my Redeemer lives. (NRSVue)\n\n---\n\n[Reader] The word of the Lord.\n[People] **Thanks be to God.**\n";
        let doc: LiturgyDocument = src.parse().unwrap();
        let cue = Cue::liturgy("r", doc.clone(), None, CueOverrides::default());
        assert_eq!(cue.slide_count(), 3, "title, the operator's step and responses only");
        assert!(cue.slide(0).unwrap().blocks.is_empty(), "the title slide stays");
        assert!(cue.slide(1).unwrap().operator.is_some() && cue.slide(1).unwrap().blocks.is_empty());
        assert!(cue.slide(2).unwrap().blocks.iter().all(|b| b.role().is_some()));
        // Asked for: the text is on the slides too.
        let mut with = doc;
        with.meta.extra.push((SLIDE_TEXT.into(), "true".into()));
        let cue = Cue::liturgy("r", with.clone(), None, CueOverrides::default());
        assert_eq!(cue.slide_count(), 4);
        // …on old paper on the sanctuary, the title and responses still
        // title cards; on the stream, the paper bar across the lower third.
        let paper: Vec<bool> = (0..4).map(|i| cue.slide(i).unwrap().sanctuary.is_some()).collect();
        assert_eq!(paper, [false, true, true, false]);
        assert_eq!(cue.slide(1).unwrap().sanctuary.as_ref().unwrap().background, crate::look::PAPER);
        assert_eq!(cue.slide(1).unwrap().sanctuary.as_ref().unwrap().tone, TextTone::Dark);
        assert_eq!(cue.stream.background, crate::look::PAPER_BAR);
        assert_eq!(cue.stream.layout, Layout::BottomBar);
        // …but its first stream slide (the title) stays the lower third.
        let CueContent::Liturgy { slides, stream_slides, .. } = &cue.content else { panic!() };
        let stream = if stream_slides.is_empty() { slides } else { stream_slides };
        let first = stream[0].stream.clone().expect("the title's own stream look");
        assert_eq!((first.background.as_str(), first.layout), (crate::look::KEY_BACKGROUND, Layout::LowerThird));
        assert!(stream.len() > 1 && stream[1..].iter().all(|s| s.stream.is_none()), "the rest on the paper bar");
        // The Gospel: its text slides on paper on both screens, its
        // announcement and responses as before.
        let gospel: LiturgyDocument = "---\ntitle: The Holy Gospel\ntype: gospel\nslide_text: true\n---\n# The Holy Gospel\n---\n[Deacon] The Holy Gospel of our Lord Jesus Christ according to Luke.\n[People] **Glory to you, Lord Christ.**\n---\nIn those days a decree went out from Emperor Augustus.\n---\n[Deacon] The Gospel of the Lord.\n[People] **Praise to you, Lord Christ.**\n".parse().unwrap();
        let g = Cue::liturgy("g", gospel, None, CueOverrides::default());
        assert_eq!(g.stream.background, "builtin:bar-bottom");
        let on_paper = |s: &Slide| s.blocks.iter().any(|b| matches!(b, Block::Paragraph { role: None, .. }));
        let CueContent::Liturgy { slides, stream_slides, .. } = &g.content else { panic!() };
        let stream = if stream_slides.is_empty() { slides } else { stream_slides };
        for s in slides {
            assert_eq!(s.sanctuary.as_ref().map(|l| l.background.as_str()), on_paper(s).then_some(crate::look::PAPER));
        }
        for s in stream {
            assert_eq!(s.stream.as_ref().map(|l| l.background.as_str()), on_paper(s).then_some(crate::look::PAPER_BAR));
        }
        assert!(slides.iter().any(on_paper) && stream.iter().any(on_paper));
        // On heavy paper: the same slides on the other paper, on both screens,
        // the reading's title still in the lower third.
        let mut heavy = with.clone();
        heavy.meta.extra.push((SLIDE_PAPER.into(), "heavy".into()));
        let h = Cue::liturgy("r", heavy, None, CueOverrides::default());
        let papers: Vec<_> =
            (0..4).map(|i| h.slide(i).unwrap().sanctuary.as_ref().map(|l| l.background.as_str())).collect();
        assert_eq!(papers, [None, Some(crate::look::HEAVY_PAPER), Some(crate::look::HEAVY_PAPER), None]);
        assert_eq!((h.stream.background.as_str(), h.stream.layout), (crate::look::HEAVY_PAPER_BAR, Layout::BottomBar));
        let CueContent::Liturgy { slides, stream_slides, .. } = &h.content else { panic!() };
        let stream = if stream_slides.is_empty() { slides } else { stream_slides };
        assert_eq!(stream[0].stream.as_ref().unwrap().layout, Layout::LowerThird);
        let mut gospel = g.document().unwrap().clone();
        gospel.meta.extra.push((SLIDE_PAPER.into(), "heavy".into()));
        let g = Cue::liturgy("g", gospel, None, CueOverrides::default());
        let CueContent::Liturgy { slides, stream_slides, .. } = &g.content else { panic!() };
        let stream = if stream_slides.is_empty() { slides } else { stream_slides };
        assert!(slides
            .iter()
            .filter(|s| on_paper(s))
            .all(|s| s.sanctuary.as_ref().unwrap().background == crate::look::HEAVY_PAPER));
        assert!(stream
            .iter()
            .filter(|s| on_paper(s))
            .all(|s| s.stream.as_ref().unwrap().background == crate::look::HEAVY_PAPER_BAR));
        // The verse numbers in its text show only when asked for.
        let mut numbered = with.clone();
        for b in &mut numbered.blocks {
            if let Block::Paragraph { role: None, lines, .. } = b {
                lines[0][0].text.insert_str(0, "²³");
            }
        }
        let words = |doc: &LiturgyDocument| {
            Cue::liturgy("r", doc.clone(), None, CueOverrides::default()).slide(1).unwrap().blocks[0].plain_text()
        };
        assert_eq!(words(&numbered), "O that my words were written down!");
        numbered.meta.extra.push((SLIDE_VERSE_NUMBERS.into(), "true".into()));
        assert_eq!(words(&numbered), "²³O that my words were written down!");
        // A reading given its own sanctuary look keeps it on every slide.
        let mut own = CueOverrides::default();
        own.looks.sanctuary.background = Some("#000000".into());
        let cue = Cue::liturgy("r", with, None, own);
        assert!((0..4).all(|i| cue.slide(i).unwrap().sanctuary.is_none()));
        // Not a reading: untouched.
        let prayer: LiturgyDocument =
            "---\ntitle: P\ntype: prayer\n---\nSome words.\n\n---\n\nMore.\n".parse().unwrap();
        assert_eq!(Cue::liturgy("p", prayer, None, CueOverrides::default()).slide_count(), 2);
    }
    use crate::document::Block;
    use crate::look::{Layout, TextTone};
    use crate::role::Role;

    fn write(dir: &Path, name: &str, body: &str) {
        std::fs::write(dir.join(name), body).unwrap();
    }

    fn tempdir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("episco-core-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    const PLAN: &str = r#"
        title = "Eucharist"
        season = "Pentecost"
        [[cue]]
        file = "hymn.ewm"
        title = "Processional Hymn"
        [[cue]]
        file = "sursum.ewm"
        background = "custom.png"
        type = "psalm"
        [[cue]]
        announcements = "single_pass"
    "#;

    fn fixture(tag: &str) -> PathBuf {
        let dir = tempdir(tag);
        write(&dir, "sursum.ewm", "---\ntitle: Sursum Corda\ntype: eucharistic_prayer\n---\n[Priest] Lift up your hearts.\n---\n[People] **We lift them.**\n");
        write(
            &dir,
            "hymn.ewm",
            "---\ntitle: Lift Up Your Heads\ntype: hymn\nhymn_number: 436\ncolor: Red\n---\nVerse\n",
        );
        write(&dir, "service.toml", PLAN);
        dir
    }

    #[test]
    fn loads_plan_with_files_and_announcements() {
        let dir = fixture("plan");
        let loaded = Service::load_plan(dir.join("service.toml")).unwrap();
        assert!(loaded.warnings.is_empty());
        let s = loaded.service;
        assert_eq!(s.plan_path.as_deref(), Some(dir.join("service.toml").as_path()));
        assert!(!s.has_unsaved_changes());
        assert_eq!(s.color, Some(LiturgicalColor::Green));
        assert_eq!(s.outline(), vec![1, 2, 1]);
        assert_eq!(s.cues[0].id, "hymn");
        assert_eq!(s.cues[0].source(), Some(dir.join("hymn.ewm").as_path()));
        assert_eq!(s.cues[0].color, Some(LiturgicalColor::Red));
        assert_eq!(s.cues[0].sanctuary.layout, Layout::Lyrics);
        assert_eq!(s.cues[0].title, "Processional Hymn");
        assert_eq!(s.cues[0].caption, "Hymn 436: Lift Up Your Heads");
        assert_eq!(s.cues[0].stream.layout, Layout::LeftPanelWide);
        // Plan override wins over the file's `type:` and re-derives the zone.
        assert_eq!(s.cues[1].category, ElementCategory::Psalm);
        assert_eq!(s.cues[1].stream.layout, Layout::BottomBar);
        assert_eq!(s.cues[1].color, Some(LiturgicalColor::Green));
        // `background = …` in a cue is the sanctuary background.
        assert_eq!(s.cues[1].sanctuary.background, "custom.png");
        assert_eq!(s.cues[2].id, "announcements");
        assert!(matches!(s.cues[2].content, CueContent::Announcements { mode: AnnouncementMode::SinglePass, .. }));

        // The resolved service is what travels over the network.
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Service>(&json).unwrap(), s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn editing_keeps_overrides_and_tracks_changes() {
        let dir = fixture("edit");
        let mut s = Service::load_plan(dir.join("service.toml")).unwrap().service;

        let mut doc = s.cues[1].document().unwrap().clone();
        doc.meta.title = "Lift Up Your Hearts".into();
        doc.blocks.push(Block::SlideBreak);
        doc.blocks.push(Block::speech(Role::Priest, ["Let us give thanks."]));
        s.set_document("sursum", doc).unwrap();

        let cue = &s.cues[1];
        assert!(cue.modified && !s.modified);
        assert_eq!(cue.slide_count(), 3);
        assert_eq!(cue.title, "Lift Up Your Hearts");
        assert_eq!(cue.category, ElementCategory::Psalm, "override survives edits");
        assert_eq!(cue.sanctuary.background, "custom.png");
        assert!(s.set_document("announcements", LiturgyDocument::default()).is_err());

        s.mark_cue_saved("sursum", dir.join("sursum.ewm")).unwrap();
        assert!(!s.has_unsaved_changes());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn insert_move_remove_and_remap() {
        let dir = fixture("order");
        let before = Service::load_plan(dir.join("service.toml")).unwrap().service;
        let mut s = before.clone();

        let doc: LiturgyDocument = "---\ntitle: Lift Up Your Heads\n---\nx\n".parse().unwrap();
        let id = s.insert_cue(0, Cue::liturgy("hymn", doc, None, CueOverrides::default()));
        assert_eq!(id, "hymn-2", "ids stay unique");
        assert_eq!(s.cues[1].id, "hymn");
        s.move_cue("announcements", 0).unwrap();
        assert_eq!(
            s.cues.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["announcements", "hymn-2", "hymn", "sursum"]
        );
        assert!(s.modified);

        // The on-air slide follows its cue through the reorder.
        let pos = before.remap_position(CuePosition { cue: 1, slide: 1 }, &s);
        assert_eq!(pos, Some(CuePosition { cue: 3, slide: 1 }));
        s.remove_cue("sursum").unwrap();
        assert_eq!(before.remap_position(CuePosition { cue: 1, slide: 1 }, &s), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn plan_round_trips_through_toml() {
        let dir = fixture("save");
        let s = Service::load_plan(dir.join("service.toml")).unwrap().service;
        let toml = s.to_plan_toml(&dir.join("service.toml")).unwrap();
        assert!(toml.contains("file = \"hymn.ewm\""), "{toml}");
        assert!(!toml.contains("color"), "season default colour is implied: {toml}");
        let again = Service::from_plan_str(&toml, &dir).unwrap().service;
        assert_eq!(again.cues, s.cues);

        // An unsaved item blocks saving the plan, with a clear message.
        let mut s2 = s.clone();
        s2.insert_cue(0, Cue::liturgy("", LiturgyDocument::default(), None, CueOverrides::default()));
        let err = s2.to_plan_toml(&dir.join("service.toml")).unwrap_err();
        assert!(err.to_string().contains("Untitled"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn looks_layer_service_defaults_and_cue_overrides() {
        let dir = fixture("looks");
        let plan = r##"
            title = "Eucharist"
            season = "Pentecost"
            stream_key = "#00ff00"
            background_set = "patronal"
            [looks.psalm.sanctuary]
            background = "backgrounds/prayer.png"
            [looks.hymn.stream]
            background = "backgrounds/hymn-panel.png"
            [[cue]]
            file = "hymn.ewm"
            [[cue]]
            file = "sursum.ewm"
            background = "custom.png"
            type = "psalm"
            [cue.stream]
            tone = "dark"
        "##;
        std::fs::write(dir.join("service.toml"), plan).unwrap();
        let mut s = Service::load_plan(dir.join("service.toml")).unwrap().service;
        assert_eq!(s.key_color(), "#00ff00");

        // Service default for hymns on the stream, layout kept from the built-in.
        assert_eq!(s.cues[0].stream.background, "backgrounds/hymn-panel.png");
        assert_eq!(s.cues[0].stream.layout, Layout::LeftPanelWide);
        // Cue 2 is a psalm (plan override): the service psalm default is
        // overridden by the cue's own `background` on the sanctuary.
        assert_eq!(s.cues[1].sanctuary.background, "custom.png");
        assert_eq!(s.cues[1].stream.tone, TextTone::Dark);

        // Changing a service default re-resolves every cue of that type.
        s.set_default_look(
            ElementCategory::Psalm,
            Output::Stream,
            Look { layout: Some(Layout::LowerThird), ..Default::default() },
        );
        assert_eq!(s.cues[1].stream.layout, Layout::LowerThird);
        assert_eq!(s.cues[1].stream.background, "key");
        assert_eq!(s.cues[1].stream.tone, TextTone::Dark, "cue override still wins");

        // Everything survives a save / load round trip.
        let toml = s.to_plan_toml(&dir.join("service.toml")).unwrap();
        let again = Service::from_plan_str(&toml, &dir).unwrap().service;
        assert_eq!(again.looks, s.looks);
        assert_eq!(again.stream_key, s.stream_key);
        assert_eq!(s.background_set.as_deref(), Some("patronal"));
        assert_eq!(again.background_set, s.background_set, "the chosen background set is kept");
        assert_eq!(again.cues, s.cues);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_to_writes_new_items_beside_the_plan() {
        let dir = fixture("saveto");
        let mut s = Service::load_plan(dir.join("service.toml")).unwrap().service;
        let doc: LiturgyDocument =
            "---\ntitle: Collect of the Day\ntype: collect\n---\n[Celebrant] O God.\n".parse().unwrap();
        s.insert_cue(1, Cue::liturgy("", doc.clone(), None, CueOverrides::default()));
        s.insert_cue(2, Cue::liturgy("", doc, None, CueOverrides::default()));
        let mut hymn = s.cues[0].document().unwrap().clone();
        hymn.meta.tune = Some("Truro".into());
        s.set_document("hymn", hymn).unwrap();
        assert!(s.has_unsaved_changes());

        let target = dir.join("copy").join("service.toml");
        s.save_to(&target).unwrap();
        assert!(!s.has_unsaved_changes());
        assert_eq!(s.plan_path.as_deref(), Some(target.as_path()));
        let lit = dir.join("copy").join("liturgies");
        assert!(lit.join("collect-of-the-day.ewm").exists());
        assert!(lit.join("collect-of-the-day-2.ewm").exists(), "names stay unique");

        let back = Service::load_plan(&target).unwrap().service;
        assert_eq!(back.cues.len(), s.cues.len());
        assert_eq!(back.cues[1].title, "Collect of the Day");
        assert!(std::fs::read_to_string(dir.join("hymn.ewm")).unwrap().contains("tune: Truro"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn plan_errors_name_the_cue() {
        let dir = tempdir("err");
        let err = Service::from_plan_str("[[cue]]\nfile = \"missing.ewm\"\n", &dir).unwrap_err();
        assert!(matches!(err, ServiceError::Cue { cue: 1, .. }), "{err}");
        let err = Service::from_plan_str("[[cue]]\ntitle = \"x\"\n", &dir).unwrap_err();
        assert!(matches!(err, ServiceError::Cue { cue: 1, .. }));
        let err = Service::from_plan_str("title = 1\n", &dir).unwrap_err();
        assert!(matches!(err, ServiceError::Plan(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_newer_versions_settings_are_kept() {
        let dir = tempdir("unknown");
        std::fs::write(dir.join("a.ewm"), "---\ntitle: A\n---\nText\n").unwrap();
        let plan = dir.join("service.toml");
        std::fs::write(
            &plan,
            "title = \"T\"\nincense = true\n\n[thurible]\nswings = 3\n\n[[cue]]\nfile = \"a.ewm\"\nbells = \"three\"\n",
        )
        .unwrap();
        let mut loaded = Service::load_plan(&plan).unwrap();
        assert_eq!(loaded.warnings.len(), 1);
        assert!(loaded.warnings[0].contains("bells, incense, thurible"), "{:?}", loaded.warnings);
        loaded.service.title = "Changed here".into();
        loaded.service.save_to(&plan).unwrap();
        let v: toml::Value = toml::from_str(&std::fs::read_to_string(&plan).unwrap()).unwrap();
        assert_eq!(v["title"].as_str(), Some("Changed here"));
        assert_eq!(v["incense"].as_bool(), Some(true));
        assert_eq!(v["thurible"]["swings"].as_integer(), Some(3));
        assert_eq!(v["cue"][0]["bells"].as_str(), Some("three"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_newer_form_of_plan_says_to_update() {
        let dir = tempdir("format");
        let newer = format!("format = {}\ntitle = \"T\"\nrite = 7\n", PLAN_FORMAT + 1);
        assert_eq!(newer_format(&newer), Some(PLAN_FORMAT + 1));
        let err = Service::from_plan_str(&newer, &dir).unwrap_err();
        assert!(matches!(err, ServiceError::Newer { .. }));
        assert!(err.to_string().contains("Update this computer"), "{err}");
        assert!(Service::from_plan_str("format = 1\ntitle = \"T\"\n", &dir).unwrap().warnings.is_empty());
        // Form 1 is written without it: versions up to 0.3.2-beta.4 refuse
        // any setting they don't know.
        let toml = Service::default().to_plan_toml(&dir.join("service.toml")).unwrap();
        assert!(!toml.contains("format"), "{toml}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_website_choice_is_kept_in_the_plan() {
        let dir = tempdir("webchoice");
        std::fs::create_dir_all(dir.join("liturgies")).unwrap();
        std::fs::write(dir.join("liturgies/a.ewm"), "---\ntitle: A\n---\n\nHello.\n").unwrap();
        let plan = dir.join("service.toml");
        std::fs::write(&plan, "[[cue]]\nfile = \"liturgies/a.ewm\"\nweb = \"hidden\"\n").unwrap();
        let mut s = Service::load_plan(&plan).unwrap().service;
        assert_eq!(s.cues[0].overrides.web, Some(crate::bulletin::BulletinStyle::Hidden));
        s.modified = true;
        s.save_to(&plan).unwrap();
        assert!(std::fs::read_to_string(&plan).unwrap().contains("web = \"hidden\""));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn plans_saved_on_windows_open_everywhere_and_save_with_forward_slashes() {
        let dir = tempdir("winpaths");
        std::fs::create_dir_all(dir.join("liturgies")).unwrap();
        std::fs::write(dir.join("liturgies/new-item.ewm"), "---\ntitle: New Item\n---\n\nHello.\n").unwrap();
        let plan = dir.join("service.toml");
        std::fs::write(&plan, "[[cue]]\nfile = 'liturgies\\new-item.ewm'\n").unwrap();
        let mut s = Service::load_plan(&plan).unwrap().service;
        assert_eq!(s.cues.len(), 1);
        s.save_to(&plan).unwrap();
        let text = std::fs::read_to_string(&plan).unwrap();
        assert!(text.contains("liturgies/new-item.ewm") && !text.contains('\\'), "{text}");
        assert_eq!(plan_file_path(Path::new("liturgies\\a.ewm")), Path::new("liturgies").join("a.ewm"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("Great Thanksgiving (Rite II)"), "great-thanksgiving-rite-ii");
        assert_eq!(slug("  Psalm 78 "), "psalm-78");
    }

    #[test]
    fn a_single_pass_steps_through_the_deck_when_its_length_is_known() {
        let mut s = Service::default();
        s.insert_cue(0, Cue::announcements("pass", AnnouncementMode::SinglePass, CueOverrides::default()));
        s.insert_cue(1, Cue::announcements("loop", AnnouncementMode::Loop, CueOverrides::default()));
        assert_eq!(s.outline(), vec![1, 1], "unknown length: one position (the deck plays itself)");
        s.deck_slides = Some(8);
        s.rebuild_all();
        assert_eq!(s.outline(), vec![8, 1], "single pass: one position per slide; a loop stays one");
        // Kept in the plan.
        let toml = s.to_plan_toml(Path::new("/tmp/x/service.toml")).unwrap();
        assert!(toml.contains("deck_slides = 8"), "{toml}");
        let back = Service::from_plan_str(&toml, Path::new("/tmp/x")).unwrap().service;
        assert_eq!(back.outline(), vec![8, 1]);
    }

    #[test]
    fn blank_looks_layer_and_resolve() {
        let base = default_look(ElementCategory::Prayer, Output::Sanctuary);
        let blank = base.layered(&Look { blank: Some(true), ..Default::default() });
        let r = ResolvedLook::complete(&blank);
        assert!(r.blank);
        assert_eq!(r.layout, ResolvedLook::complete(&base).layout, "blank keeps the rest of the look");
        assert!(!ResolvedLook::complete(&base).blank);
    }
}
