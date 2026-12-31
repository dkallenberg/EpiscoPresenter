//! Word (`.docx`) files from a bulletin or script [`Doc`].
//!
//! Written directly as Office Open XML so there is nothing to install. The
//! bulletin is set up for **book fold** printing (Word: Layout → Margins →
//! Custom Margins → Multiple pages: Book fold): each sheet (11 × 17, letter
//! or legal), printed on both sides and folded, carries four pages, two side
//! by side, and Word puts the pages in booklet order when printing. For book
//! fold Word keeps the size of one *page* (half the sheet) with the sheet's
//! landscape orientation, as a book-fold file saved by Word has it. The script is plain letter
//! paper in large type with the rubrics in red.

use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use zip::write::SimpleFileOptions;

use crate::backpage::BackPage;
use crate::bulletin::{escape, BulletinPaper, Cover, CoverLayout, Doc, DocKind, MusicLines, ParishInfo, Piece, Run};
use crate::fonts::{Font, Fonts, STYLES};

/// A bulletin fitted to its pages in "Print pages" (ui/js/print), to be laid
/// out the same way by Word: where its pages start, and what was done to
/// condense it. Items and their pieces are numbered as in the [`Doc`].
#[derive(Debug, Clone, Deserialize)]
pub struct Fitted {
    /// The pieces (item, piece) that start a page. (A page that starts in
    /// the middle of a paragraph is not here: Word breaks that itself.)
    pub breaks: Vec<(usize, usize)>,
    /// The lines of music (item, piece, line) that start a page, but for a
    /// picture's first.
    #[serde(default)]
    pub music_breaks: Vec<(usize, usize, usize)>,
    /// Lines made one.
    #[serde(default)]
    pub joined: Vec<Joined>,
    /// The text's size in points, its line spacing (times the size), the
    /// space between things and the width of music (times the usual).
    pub text: f32,
    pub lead: f32,
    pub gap: f32,
    pub music: f32,
    /// Pictures on pages of their own, then blank pages, before the back page.
    #[serde(default)]
    pub art: Vec<PathBuf>,
    #[serde(default)]
    pub blank: usize,
}

/// A piece's lines made one: those in `lines` with the line after them, or
/// (`None`) all of them; `between`: what is put between.
#[derive(Debug, Clone, Deserialize)]
pub struct Joined {
    pub at: (usize, usize),
    pub lines: Option<Vec<usize>>,
    pub between: String,
}

impl Joined {
    fn apply(&self, piece: &mut Piece) {
        let (lines, joins, indents) = match piece {
            Piece::Speech { lines, joins, indents, .. } => (lines, std::mem::take(joins), indents),
            Piece::Verse { lines, indents, .. } => (lines, Vec::new(), indents),
            _ => return,
        };
        let plain = |t: &str| Run { text: t.into(), bold: false, italic: false, color: None, src: None };
        let mut made: Vec<Vec<Run>> = Vec::new();
        let mut kept = Vec::new();
        // The lines as printed: one that runs on is not a line of its own.
        let mut line = 0;
        for (k, l) in std::mem::take(lines).into_iter().enumerate() {
            let runs_on = k > 0 && joins.contains(&k);
            if k > 0 && !runs_on {
                line += 1;
            }
            let joined = line > 0 && self.lines.as_ref().is_none_or(|j| j.contains(&(line - 1)));
            match made.last_mut() {
                Some(last) if runs_on || joined => {
                    last.push(plain(if runs_on { " " } else { &self.between }));
                    last.extend(l);
                }
                _ => {
                    kept.push(indents.get(k).copied().unwrap_or(0));
                    made.push(l);
                }
            }
        }
        if self.lines.is_none() {
            kept.fill(0);
        }
        if !indents.is_empty() {
            *indents = kept;
        }
        *lines = made;
    }
}

/// Layout numbers for one kind of document (twentieths of a point).
struct Page {
    /// One page's size (for a bulletin, half the sheet).
    width: u32,
    height: u32,
    /// The sheet is landscape (for book fold, the folded pages stand upright).
    landscape: bool,
    margin: u32,
    /// Width of the text column.
    text: u32,
    /// Body size in half-points.
    size: u32,
    font: &'static str,
    /// The fonts chosen, if any.
    fonts: Fonts,
    /// The text's line spacing (times its size), as the previews draw it:
    /// set only for a font chosen, since fonts differ widely in their own.
    lead: f32,
    rubric_color: Option<&'static str>,
    /// Indent of the text after a speaker label.
    hang: u32,
}

impl Page {
    fn for_kind(kind: DocKind, paper: BulletinPaper) -> Page {
        // The website bulletin, if ever printed, is printed as the bulletin.
        let kind = if kind == DocKind::Web { DocKind::Bulletin } else { kind };
        match kind {
            // Book fold: 11 × 17 landscape, each half a page 8.5 × 11 in.
            DocKind::Bulletin if paper == BulletinPaper::Tabloid => Page {
                width: 12240,
                height: 15840,
                landscape: true,
                margin: 720,
                text: 12240 - 2 * 720,
                size: 24,
                font: "Garamond",
                fonts: Fonts::default(),
                lead: 1.25,
                rubric_color: None,
                hang: 1440,
            },
            // Book fold: 8.5 × 14 landscape, each half a page 7 × 8.5 in.
            DocKind::Bulletin if paper == BulletinPaper::Legal => Page {
                width: 10080,
                height: 12240,
                landscape: true,
                margin: 720,
                text: 10080 - 2 * 720,
                size: 24,
                font: "Garamond",
                fonts: Fonts::default(),
                lead: 1.25,
                rubric_color: None,
                hang: 1440,
            },
            // Book fold: letter landscape, each half a page 5.5 × 8.5 in.
            DocKind::Bulletin | DocKind::Web => Page {
                width: 7920,
                height: 12240,
                landscape: true,
                margin: 720,
                text: 7920 - 2 * 720,
                size: 24,
                font: "Garamond",
                fonts: Fonts::default(),
                lead: 1.25,
                rubric_color: None,
                hang: 1080,
            },
            DocKind::Script => Page {
                width: 12240,
                height: 15840,
                landscape: false,
                margin: 1080,
                text: 12240 - 2 * 1080,
                size: 30,
                font: "Garamond",
                fonts: Fonts::default(),
                lead: 1.3,
                rubric_color: Some("C00000"),
                hang: 1800,
            },
        }
    }
}

/// EMU (Word's unit for drawings) to the twip.
const EMU: u64 = 635;

/// A picture to embed.
struct Media {
    name: String,
    bytes: Vec<u8>,
}

struct Writer<'a> {
    page: &'a Page,
    /// The pages as fitted, if they were.
    fitted: Option<&'a Fitted>,
    /// The next paragraph starts a page (when fitted).
    start_page: bool,
    /// The lines of this piece's music that start a page (when fitted).
    music_breaks: Vec<usize>,
    /// An item's last piece, a title next (when fitted): the space between is
    /// the title's alone, however Word adds up two.
    last: bool,
    body: String,
    media: Vec<Media>,
}

/// Width and height in pixels of a PNG or JPEG.
pub fn image_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.len() >= 24 {
        let w = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
        let h = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
        return (w > 0 && h > 0).then_some((w, h));
    }
    if bytes.starts_with(&[0xFF, 0xD8]) {
        let mut i = 2;
        while i + 9 < bytes.len() {
            if bytes[i] != 0xFF {
                i += 1;
                continue;
            }
            let marker = bytes[i + 1];
            let len = usize::from(u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]));
            // Start-of-frame markers (not DHT, JPG or DAC).
            if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
                let h = u32::from(u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]));
                let w = u32::from(u16::from_be_bytes([bytes[i + 7], bytes[i + 8]]));
                return (w > 0 && h > 0).then_some((w, h));
            }
            i += 2 + len;
        }
    }
    None
}

fn run_xml(r: &Run, extra: &str) -> String {
    let mut props = String::from(extra);
    if r.bold {
        props.push_str("<w:b/>");
    }
    if r.italic {
        props.push_str("<w:i/>");
    }
    if let Some(c) = r.color {
        props.push_str(&format!("<w:color w:val=\"{}\"/>", c.trim_start_matches('#')));
    }
    let rpr = if props.is_empty() { String::new() } else { format!("<w:rPr>{props}</w:rPr>") };
    format!("<w:r>{rpr}<w:t xml:space=\"preserve\">{}</w:t></w:r>", escape(&r.text))
}

/// Words of the cover, in their lines as typed.
fn words_xml(text: &str, props: &str) -> String {
    text.lines().map(|l| text_run(l.trim(), props)).collect::<Vec<_>>().join("<w:r><w:br/></w:r>")
}

fn text_run(text: &str, props: &str) -> String {
    run_xml(&Run { text: text.to_string(), bold: false, italic: false, color: None, src: None }, props)
}

/// Lines joined with line breaks.
fn lines_xml(lines: &[Vec<Run>], extra: &str) -> String {
    lines_joined_xml(lines, &[], extra)
}

/// Lines with line breaks, except `joins` (lines that run on after a space).
fn lines_joined_xml(lines: &[Vec<Run>], joins: &[usize], extra: &str) -> String {
    let mut x = String::new();
    for (i, l) in lines.iter().enumerate() {
        if i > 0 && joins.contains(&i) {
            x.push_str("<w:r><w:t xml:space=\"preserve\"> </w:t></w:r>");
        } else if i > 0 {
            x.push_str("<w:r><w:br/></w:r>");
        }
        for r in l {
            x.push_str(&run_xml(r, extra));
        }
    }
    x
}

impl Writer<'_> {
    /// Lines each a paragraph, indented `indents` steps from the text column
    /// at `col`, too-long lines hanging under themselves; the first line
    /// starts with `lead` (the speaker or verse number) in the margin.
    #[allow(clippy::too_many_arguments)]
    fn indented_lines(
        &mut self,
        style: &str,
        lead: &str,
        lines: &[Vec<Run>],
        joins: &[usize],
        indents: &[usize],
        col: u32,
        hang: bool,
    ) {
        const STEP: u32 = 360;
        // A line too long for the column carries on this much further in.
        let turn: u32 = if hang { 360 } else { 0 };
        let mut k = 0;
        let n = lines.len();
        while k < n {
            // Lines that run on join this paragraph.
            let mut end = k + 1;
            while end < n && joins.contains(&end) {
                end += 1;
            }
            let at = col + STEP * indents.get(k).copied().unwrap_or(0) as u32;
            let mut x = String::new();
            if k == 0 {
                x.push_str(lead);
                x.push_str("<w:r><w:tab/></w:r>");
            }
            for (i, l) in lines[k..end].iter().enumerate() {
                if i > 0 {
                    x.push_str("<w:r><w:t xml:space=\"preserve\"> </w:t></w:r>");
                }
                for r in l {
                    x.push_str(&run_xml(r, ""));
                }
            }
            let hanging = if k == 0 { at + turn } else { turn };
            let before = if k == 0 { "" } else { " w:before=\"0\"" };
            let after = if end == n { "" } else { " w:after=\"0\"" };
            let ppr = format!(
                "<w:tabs><w:tab w:val=\"left\" w:pos=\"{at}\"/></w:tabs><w:spacing{before}{after}/><w:ind w:left=\"{}\" w:hanging=\"{hanging}\"/>",
                at + turn
            );
            self.para(style, &ppr, &x);
            k = end;
        }
    }

    /// Sets `text` in bold at the right margin at the end of the paragraph
    /// just written (a psalm verse before an antiphon: "Antiphon").
    fn tail_last(&mut self, text: &str) {
        let Some(at) = self.body.rfind("</w:p>") else { return };
        self.body.insert_str(at, &format!("<w:r><w:tab/></w:r>{}", text_run(text, "<w:b/>")));
        // A right tab at the margin, beside the paragraph's own tabs.
        let start = self.body[..at].rfind("<w:p>").unwrap_or(0);
        let tab = format!("<w:tab w:val=\"right\" w:pos=\"{}\"/>", self.page.text);
        let para = &self.body[start..at];
        let new = if let Some(t) = para.find("</w:tabs>") {
            format!("{}{tab}{}", &para[..t], &para[t..])
        } else if let Some(t) = para.find("</w:pPr>") {
            format!("{}<w:tabs>{tab}</w:tabs>{}", &para[..t], &para[t..])
        } else {
            para.to_string()
        };
        self.body.replace_range(start..at, &new);
    }

    fn para(&mut self, style: &str, ppr: &str, content: &str) {
        let last = if self.last && FITTED.contains(&style) { "Last" } else { "" };
        let mut start = "";
        let mut top = "";
        if std::mem::take(&mut self.start_page) {
            start = "<w:pageBreakBefore/>";
            // At the top of the page, without the space above.
            if matches!(style, "ItemLine" | "Section") {
                top = "<w:spacing w:before=\"0\"/>";
            }
        }
        self.body.push_str(&format!(
            "<w:p><w:pPr><w:pStyle w:val=\"{style}{last}\"/>{start}{ppr}{top}</w:pPr>{content}</w:p>"
        ));
    }

    fn page_break(&mut self) {
        // Fitted, no line is spent on the break itself.
        if self.fitted.is_some() {
            self.start_page = true;
            return;
        }
        self.body.push_str("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>");
    }

    /// An inline picture at most `max_w` twips wide (and the page tall).
    fn image(&mut self, path: &Path, max_w: u32, max_h: u32) -> Option<String> {
        self.picture(path, max_w, max_h, false).map(|(x, _, _)| x)
    }

    /// An inline picture fitted into `max_w` × `max_h` twips: at 96 dpi at
    /// most, or (`fill`) as large as the box allows. With its width and
    /// height.
    fn picture(&mut self, path: &Path, max_w: u32, max_h: u32, fill: bool) -> Option<(String, u32, u32)> {
        let bytes = std::fs::read(path).ok()?;
        let size = image_size(&bytes)?;
        if size.0 == 0 || size.1 == 0 {
            return None;
        }
        let ext = if bytes.starts_with(&[0xFF, 0xD8]) { "jpeg" } else { "png" };
        let n = self.media.len() + 1;
        let name = format!("image{n}.{ext}");
        // Full width for wide images (lines of music); otherwise 96 dpi.
        let natural_w = if fill { max_w } else { size.0 * 15 };
        let mut w = natural_w.min(max_w);
        let mut h = (u64::from(w) * u64::from(size.1) / u64::from(size.0)) as u32;
        if h > max_h {
            w = (u64::from(w) * u64::from(max_h) / u64::from(h)) as u32;
            h = max_h;
        }
        self.media.push(Media { name, bytes });
        Some((self.drawing(n, 0, w, u64::from(h) * EMU, ""), w, h))
    }

    /// A run showing the picture `media` (numbered from 1), `w` twips wide
    /// and `cy` EMU tall; `crop` the part of it shown (none: all).
    fn drawing(&self, media: usize, part: usize, w: u32, cy: u64, crop: &str) -> String {
        let cx = u64::from(w) * EMU;
        let name = &self.media[media - 1].name;
        let id = if part == 0 { media } else { media * 1000 + part };
        format!(
            "<w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\">\
<wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{id}\" name=\"Picture {id}\"/>\
<a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\">\
<a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
<pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
<pic:nvPicPr><pic:cNvPr id=\"{id}\" name=\"{name}\"/><pic:cNvPicPr/></pic:nvPicPr>\
<pic:blipFill><a:blip r:embed=\"rIdImg{media}\"/>{crop}<a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
<pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>\
<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic>\
</wp:inline></w:drawing></w:r>"
        )
    }

    /// A picture of music, each of its lines a paragraph, so that a page
    /// can end between any two: the same size as whole, and no space
    /// between. The picture is in the file once, each line a crop of it.
    fn music_lines(&mut self, path: &Path, max_w: u32, max_h: u32, lines: &MusicLines) {
        let Some((_, w, h)) = self.picture(path, max_w, max_h, false) else { return };
        let media = self.media.len();
        let tall = u64::from(lines.height);
        let at = |row: u32, whole: u64| u64::from(row) * whole / tall;
        let rows = lines.rows();
        for (i, &(from, to)) in rows.iter().enumerate() {
            if self.music_breaks.contains(&i) {
                self.start_page = true;
            }
            let crop = format!("<a:srcRect t=\"{}\" b=\"{}\"/>", at(from, 100_000), 100_000 - at(to, 100_000));
            let cy = u64::from(h) * EMU;
            let x = self.drawing(media, i + 1, w, at(to, cy) - at(from, cy), &crop);
            // The smallest type, or its depth below the line shows as a gap.
            let x = x.replacen("<w:r>", "<w:r><w:rPr><w:sz w:val=\"2\"/></w:rPr>", 1);
            let before = if i == 0 { "" } else { " w:before=\"0\"" };
            let after = if i + 1 == rows.len() { "" } else { " w:after=\"0\"" };
            let ppr = format!(
                "<w:spacing{before}{after} w:line=\"240\" w:lineRule=\"auto\"/><w:rPr><w:sz w:val=\"2\"/></w:rPr>"
            );
            self.para("Picture", &ppr, &x);
        }
    }

    fn rubric_props(&self) -> String {
        match self.page.rubric_color {
            Some(c) => format!("<w:color w:val=\"{c}\"/>"),
            None => String::new(),
        }
    }

    fn piece(&mut self, p: &Piece) {
        let page = self.page;
        match p {
            Piece::Section { text } => self.para("Section", "", &text_run(text, "")),
            Piece::Line { title, detail, incipit, reference, position } => {
                let mut x = text_run(title, "<w:b/>");
                if let Some(d) = detail {
                    x.push_str(&text_run(&format!("  {d}"), ""));
                }
                if let Some(i) = incipit {
                    x.push_str(&text_run(&format!("  {i}"), "<w:i/>"));
                }
                if let Some(r) = reference {
                    x.push_str("<w:r><w:tab/></w:r>");
                    x.push_str(&text_run(r, ""));
                }
                // A preacher's position on the next line, at the right.
                if let Some(pos) = position {
                    x.push_str("<w:r><w:br/><w:tab/></w:r>");
                    x.push_str(&text_run(pos, ""));
                }
                let tabs = format!("<w:tabs><w:tab w:val=\"right\" w:pos=\"{}\"/></w:tabs>", page.text);
                self.para("ItemLine", &tabs, &x);
            }
            Piece::Rubric { text, .. } => {
                let props = self.rubric_props();
                self.para("Rubric", "", &text_run(text, &props));
            }
            Piece::Speech { label, lines, joins, indents } if !indents.is_empty() => {
                let first =
                    label.as_deref().filter(|l| !l.is_empty()).map(|l| text_run(l, "<w:i/>")).unwrap_or_default();
                self.indented_lines("Speech", &first, lines, joins, indents, page.hang, true);
            }
            Piece::Verse { number, lines, indents, tail, hang } if !indents.is_empty() => {
                self.indented_lines("Verse", &text_run(number, ""), lines, &[], indents, page.hang / 2, *hang);
                if let Some(t) = tail {
                    self.tail_last(t);
                }
            }
            Piece::Speech { label, lines, joins, .. } => {
                let mut x = String::new();
                if let Some(l) = label.as_deref().filter(|l| !l.is_empty()) {
                    x.push_str(&text_run(l, "<w:i/>"));
                }
                x.push_str("<w:r><w:tab/></w:r>");
                x.push_str(&lines_joined_xml(lines, joins, ""));
                let ind = format!(
                    "<w:tabs><w:tab w:val=\"left\" w:pos=\"{h}\"/></w:tabs><w:ind w:left=\"{h}\" w:hanging=\"{h}\"/>",
                    h = page.hang
                );
                self.para("Speech", &ind, &x);
            }
            Piece::Verse { number, lines, tail, .. } => {
                let x = format!("{}<w:r><w:tab/></w:r>{}", text_run(number, ""), lines_xml(lines, ""));
                let h = page.hang / 2;
                let ind = format!(
                    "<w:tabs><w:tab w:val=\"left\" w:pos=\"{h}\"/></w:tabs><w:ind w:left=\"{h}\" w:hanging=\"{h}\"/>"
                );
                self.para("Verse", &ind, &x);
                if let Some(t) = tail {
                    self.tail_last(t);
                }
            }
            Piece::Prose { runs } => {
                let x: String = runs.iter().map(|r| run_xml(r, "")).collect();
                self.para("Prose", "", &x);
            }
            Piece::Image { path, lines, .. } => {
                let (width, height) = match self.fitted {
                    // As in print.css.
                    Some(f) => ((page.text as f32 * f.music.clamp(0.1, 1.0)) as u32, 10656),
                    None => (page.text, (page.height - 2 * page.margin) / 2),
                };
                if let Some(l) = lines {
                    self.music_lines(path, width, height, l);
                } else if let Some(x) = self.image(path, width, height) {
                    self.para("Picture", "", &x);
                }
            }
            Piece::MissingText { citation } => {
                let text = format!("[The text of {citation} goes here.]");
                self.para("Prose", "", &text_run(&text, "<w:i/><w:highlight w:val=\"yellow\"/>"));
            }
            Piece::PageBreak => self.page_break(),
        }
    }

    fn cover(&mut self, doc: &Doc) {
        let c = &doc.cover;
        match (c.layout, &c.logo) {
            (CoverLayout::Beside, Some(logo)) => return self.cover_beside(c, logo),
            (layout, Some(logo)) if layout.is_title_page() && doc.kind != DocKind::Script => {
                return self.title_page(c, logo)
            }
            _ => {}
        }
        self.above(c, 240);
        if let Some(logo) = &doc.cover.logo {
            if let Some(x) = self.image(logo, self.page.text / 2, 2880) {
                self.para("Cover", "", &x);
                if let Some(t) = &c.caption {
                    self.para("Cover", "", &words_xml(t, "<w:i/>"));
                }
            }
        }
        self.para("Title", "", &text_run(&doc.cover.title, ""));
        if let Some(d) = &doc.cover.day {
            self.para("Cover", "", &text_run(d, ""));
        }
        if let Some(w) = &doc.cover.when {
            self.para("Cover", "", &text_run(w, "<w:i/>"));
        }
        // The service starts on the first page, under the title (as the
        // parish's own bulletin has it).
    }

    /// The words above the picture, with `after` twips under them.
    fn above(&mut self, c: &Cover, after: u32) {
        if let Some(t) = &c.above {
            self.para("Cover", &format!("<w:spacing w:before=\"0\" w:after=\"{after}\"/>"), &words_xml(t, ""));
        }
    }

    /// The height of the words above the picture, across the page, with
    /// `after` twips under them (0 without any).
    fn above_height(&self, c: &Cover, after: u32) -> u32 {
        let size = self.page.size + 4;
        let wide = (45.0 * self.page.fonts.text.map_or(1.0, |f| f.width)) as u32;
        c.above.as_deref().map_or(0, |t| {
            // Garamond averages about 0.45 of its size a letter.
            let lines: u32 = t
                .lines()
                .map(|l| (l.chars().count() as u32 * size * wide / 10).div_ceil(self.page.text.max(1)).max(1))
                .sum();
            lines * size * 23 / 2 + after
        })
    }

    /// The title, day and date's paragraphs, centred (`beside`: the title
    /// without the space above it).
    fn titles(&mut self, c: &Cover, beside: bool) {
        let title_ppr = if beside { "<w:spacing w:before=\"0\" w:after=\"240\"/>" } else { "" };
        self.para("Title", title_ppr, &text_run(&c.title, ""));
        if let Some(d) = &c.day {
            self.para("Cover", "", &text_run(d, ""));
        }
        if let Some(w) = &c.when {
            self.para("Cover", "", &text_run(w, "<w:i/>"));
        }
    }

    /// The titles' height in twips, the title in `title_lines` lines
    /// (Word's single spacing is about 1.15 × the type size).
    fn titles_height(&self, c: &Cover, title_lines: u32) -> u32 {
        let s = self.page.size; // half-points: the title is s points
        let title = s * 23;
        let line = (s + 4) * 23 / 2;
        let n = u32::from(c.day.is_some()) + u32::from(c.when.is_some());
        title_lines * title + 240 + n * (line + 120) - if n > 0 { 120 } else { 0 }
    }

    /// The picture at the left, as tall as the title, day and date centred
    /// in the rest of the width beside it (a table of two columns without borders).
    fn cover_beside(&mut self, c: &Cover, logo: &Path) {
        const GAP: u32 = 288;
        let Some(size) = std::fs::read(logo).ok().as_deref().and_then(image_size).filter(|s| s.0 > 0 && s.1 > 0) else {
            self.above(c, 240);
            return self.titles(c, false);
        };
        // A caption has room for a few words a line under a narrow picture
        // (bulletin.css: 1.8 in).
        let least = if c.caption.is_some() { 2592 } else { 0 };
        // The title's lines in the column left beside the picture (Garamond
        // averages about 0.45 of its size a letter).
        let wide = self.page.fonts.for_heads().map_or(1.0, |f| f.width);
        let letters = (c.title.chars().count() as f32 * self.page.size as f32 * 9.0 * wide) as u32; // twips
        let mut lines = 1;
        let (mut height, mut width) = (0, 0);
        for _ in 0..3 {
            height = self.titles_height(c, lines);
            width = (u64::from(height) * u64::from(size.0) / u64::from(size.1)) as u32;
            width = width.min(self.page.text / 2);
            let column = self.page.text.saturating_sub(width.max(least) + GAP).max(1);
            let need = letters.div_ceil(column).max(1);
            if need == lines {
                break;
            }
            lines = need;
        }
        let Some((pic, w, _)) = self.picture(logo, width, height, true) else {
            self.above(c, 240);
            return self.titles(c, false);
        };
        let first = w.max(least) + GAP;
        let second = self.page.text.saturating_sub(first);
        // Room above, as above the title of the other covers.
        self.para("Cover", "<w:spacing w:before=\"720\" w:after=\"0\"/>", "");
        self.above(c, 240);
        // With a caption, both are centred in the column, less the gap.
        let (jc, right) = if c.caption.is_some() {
            ("center", format!("<w:ind w:right=\"{GAP}\"/>"))
        } else {
            ("left", String::new())
        };
        let caption = c.caption.as_deref().map_or(String::new(), |t| {
            format!(
                "<w:p><w:pPr><w:pStyle w:val=\"Cover\"/><w:spacing w:before=\"120\" w:after=\"0\"/>{right}</w:pPr>{}</w:p>",
                words_xml(t, "<w:i/>")
            )
        });
        self.body.push_str(&format!(
            "<w:tbl><w:tblPr><w:tblW w:w=\"{t}\" w:type=\"dxa\"/><w:tblLayout w:type=\"fixed\"/>\
<w:tblCellMar><w:left w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"0\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr>\
<w:tblGrid><w:gridCol w:w=\"{first}\"/><w:gridCol w:w=\"{second}\"/></w:tblGrid><w:tr>\
<w:tc><w:tcPr><w:tcW w:w=\"{first}\" w:type=\"dxa\"/><w:vAlign w:val=\"center\"/></w:tcPr>\
<w:p><w:pPr><w:pStyle w:val=\"Cover\"/><w:spacing w:after=\"0\"/>{right}<w:jc w:val=\"{jc}\"/></w:pPr>{pic}</w:p>{caption}</w:tc>\
<w:tc><w:tcPr><w:tcW w:w=\"{second}\" w:type=\"dxa\"/><w:vAlign w:val=\"center\"/></w:tcPr>",
            t = self.page.text
        ));
        self.titles(c, true);
        self.body.push_str("</w:tc></w:tr></w:tbl>");
        self.para("Cover", "<w:spacing w:after=\"240\"/>", "");
    }

    /// The first page to itself, the service starting on the next: a table
    /// of one row as tall as the page, its cells centred top to bottom. The
    /// picture at the left, the page's height, the titles centred beside it
    /// ([`CoverLayout::TitlePage`]); or the picture, of the size chosen,
    /// above the titles ([`CoverLayout::TitlePageTop`]).
    fn title_page(&mut self, c: &Cover, logo: &Path) {
        const GAP: u32 = 360;
        let p = self.page;
        // Room left at the foot for the paragraph that ends the page (one
        // that did not fit would leave a blank page).
        let whole = p.height.saturating_sub(2 * p.margin + 480);
        // Words above the picture: across the page over the table with the
        // picture at the left, else in the page's middle with the rest.
        let above = self.above_height(c, 240);
        let height = if c.layout == CoverLayout::TitlePageTop { whole } else { whole.saturating_sub(above) };
        let cell =
            |w: u32| format!("<w:tc><w:tcPr><w:tcW w:w=\"{w}\" w:type=\"dxa\"/><w:vAlign w:val=\"center\"/></w:tcPr>");
        let table = |cols: &[u32]| {
            let grid: String = cols.iter().map(|w| format!("<w:gridCol w:w=\"{w}\"/>")).collect();
            format!(
                "<w:tbl><w:tblPr><w:tblW w:w=\"{t}\" w:type=\"dxa\"/><w:tblLayout w:type=\"fixed\"/>\
<w:tblCellMar><w:left w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"0\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr>\
<w:tblGrid>{grid}</w:tblGrid><w:tr><w:trPr><w:trHeight w:val=\"{height}\" w:hRule=\"exact\"/></w:trPr>",
                t = p.text
            )
        };
        // The caption under the picture: italic, a little larger than the
        // day and date; its height (lines of `width` twips) taken from the
        // picture's room.
        // The caption under the picture: italic, a little larger than the
        // day and date, and smaller as needed (down to the body's size) to
        // keep it to two lines in `width` twips, or to the lines as typed.
        // Its size, and height with the space above it.
        let wide = (42.0 * p.fonts.text.map_or(1.0, |f| f.width)) as u32;
        let caption_fit = |width: u32| {
            c.caption.as_deref().map(|t| {
                // Italic Garamond averages about 0.42 of its size a letter
                // (a half-point is 10 twips: 4.2 twips a half-point).
                let lines = |size: u32| -> u32 {
                    t.lines()
                        .map(|l| (l.trim().chars().count() as u32 * size * wide / 10).div_ceil(width.max(1)).max(1))
                        .sum()
                };
                let most = (t.lines().count() as u32).max(2);
                let size = (p.size..=p.size + 10).rev().step_by(2).find(|&z| lines(z) <= most).unwrap_or(p.size);
                (size, 360 + lines(size) * size * 23 / 2)
            })
        };
        let caption_para = |w: &mut Self, size: u32| {
            if let Some(t) = c.caption.as_deref() {
                let rpr = format!("<w:i/><w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/>");
                w.para("Cover", "<w:spacing w:before=\"360\" w:after=\"0\"/>", &words_xml(t, &rpr));
            }
        };
        if c.layout == CoverLayout::TitlePageTop {
            // The size chosen, or what the words leave of the page.
            let words = above + caption_fit(p.text).map_or(0, |c| c.1) + self.titles_height(c, 2) + p.size * 23 / 2;
            let room = ((height as f32 * c.size.share()) as u32).min(height.saturating_sub(words));
            let Some((pic, _, _)) = self.picture(logo, p.text, room, true) else {
                self.above(c, 240);
                self.titles(c, false);
                return self.page_break();
            };
            self.body.push_str(&table(&[p.text]));
            self.body.push_str(&cell(p.text));
            self.above(c, 240);
            self.para("Picture", "<w:spacing w:before=\"0\" w:after=\"0\"/>", &pic);
            if let Some((size, _)) = caption_fit(p.text) {
                caption_para(self, size);
            }
            // Room between the picture (or caption) and the title.
            self.para("Cover", "<w:spacing w:before=\"0\" w:after=\"0\"/>", "");
        } else {
            // The picture's width, and the caption's lines under it, depend
            // on each other: a guess, then once more.
            let size = std::fs::read(logo).ok().as_deref().and_then(image_size).unwrap_or((1, 1));
            let fit = |below: u32| {
                let h = height.saturating_sub(below);
                let w = (u64::from(h) * u64::from(size.0) / u64::from(size.1.max(1))) as u32;
                w.min(p.text / 2)
            };
            let mut caption = caption_fit(p.text / 3);
            for _ in 0..2 {
                let below = caption.map_or(0, |c| c.1);
                caption = caption_fit(fit(below).max(p.text / 4));
            }
            let below = caption.map_or(0, |c| c.1);
            let Some((pic, w, _)) = self.picture(logo, p.text / 2, height.saturating_sub(below), true) else {
                self.above(c, 240);
                self.titles(c, false);
                return self.page_break();
            };
            let first = w + GAP;
            let second = p.text.saturating_sub(first);
            self.above(c, 240);
            self.body.push_str(&table(&[first, second]));
            // The gap at the picture's right, so the caption centres under it.
            // (Word wants the margins before vAlign.)
            self.body.push_str(
                &cell(first).replace(
                    "<w:vAlign",
                    &format!("<w:tcMar><w:right w:w=\"{GAP}\" w:type=\"dxa\"/></w:tcMar><w:vAlign"),
                ),
            );
            self.para("Picture", "<w:spacing w:before=\"0\" w:after=\"0\"/>", &pic);
            // Fitted to the picture's width as it came out.
            if let Some((size, _)) = caption_fit(w) {
                caption_para(self, size);
            }
            self.body.push_str("</w:tc>");
            self.body.push_str(&cell(second));
        }
        self.titles(c, true);
        self.body.push_str("</w:tc></w:tr></w:tbl>");
        self.page_break();
    }

    fn back(&mut self, p: &ParishInfo) {
        self.page_break();
        if !p.welcome.trim().is_empty() {
            self.para("Section", "", &text_run("To Our Visitors and Guests\u{2026}", ""));
            for para in p.welcome.split("\n\n").filter(|x| !x.trim().is_empty()) {
                self.para("Prose", "", &text_run(para.trim(), ""));
            }
        }
        if let Some(logo) = &p.logo {
            if let Some(x) = self.image(logo, self.page.text / 3, 1800) {
                self.para("Contact", "<w:spacing w:before=\"480\"/>", &x);
            }
        }
        if !p.name.trim().is_empty() {
            self.para("Contact", "", &text_run(p.name.trim(), "<w:b/>"));
        }
        for v in [&p.place, &p.address, &p.phone, &p.website, &p.email] {
            for line in v.lines().filter(|l| !l.trim().is_empty()) {
                self.para("Contact", "", &text_run(line.trim(), ""));
            }
        }
        if !p.licence.trim().is_empty() {
            self.para("Licence", "", &text_run(p.licence.trim(), ""));
        }
    }
}

impl Writer<'_> {
    /// The pictures on pages of their own, and the blank pages, before the
    /// back page.
    fn spare_pages(&mut self, f: &Fitted) {
        let p = self.page;
        // Room left for the line the picture is on.
        let height = p.height.saturating_sub(2 * p.margin + 300);
        for path in &f.art {
            self.start_page = true;
            let x = self.picture(path, p.text, height, true).map(|(x, _, _)| x).unwrap_or_default();
            self.para("Picture", "<w:spacing w:before=\"0\" w:after=\"0\"/>", &x);
        }
        for _ in 0..f.blank {
            self.start_page = true;
            // (Not quite empty: LibreOffice drops an empty last page.)
            self.para("Normal", "", &text_run("\u{a0}", ""));
        }
    }
}

/// The styles of the text when fitted; each also as "…Last", without the
/// space after it (`Writer::last`).
const FITTED: [&str; 5] = ["ItemLine", "Rubric", "Speech", "Verse", "Prose"];

/// The text's styles when fitted: the spaces of print.css, and lines of an exact height, a little less than there, so that a line or
/// so that Word breaks elsewhere does not start another page.
fn fitted_styles(f: &Fitted) -> Vec<(&'static str, String, String)> {
    let size = f.text.clamp(8.0, 16.0);
    let em = |n: f32| (n * f.gap.clamp(0.0, 2.0) * size * 20.0) as u32;
    let line = (size * f.lead.clamp(1.0, 2.0) * 20.0 * 0.97) as u32;
    let half = (size * 2.0).round() as u32;
    let sz = format!("<w:sz w:val=\"{half}\"/><w:szCs w:val=\"{half}\"/>");
    let space = |before: f32, after: f32| {
        format!(
            "<w:spacing w:before=\"{}\" w:after=\"{}\" w:line=\"{line}\" w:lineRule=\"exact\"/>",
            em(before),
            em(after)
        )
    };
    vec![
        ("ItemLine", format!("<w:keepNext/>{}", space(0.7, 0.25)), sz.clone()),
        ("Rubric", space(0.0, 0.25), format!("<w:i/>{sz}")),
        ("Speech", space(0.0, 0.3), sz.clone()),
        ("Verse", space(0.0, 0.3), sz.clone()),
        ("Prose", format!("{}<w:jc w:val=\"both\"/>", space(0.0, 0.4)), sz),
    ]
}

fn fonts_xml(f: &str) -> String {
    format!("<w:rFonts w:ascii=\"{f}\" w:hAnsi=\"{f}\" w:cs=\"{f}\" w:eastAsia=\"{f}\"/>")
}

/// A font file as Word keeps it in a document (ECMA-376 part 4, 2.8.1): its
/// first 32 bytes mixed with a key, which the font table gives. The key here
/// is made from the file's name.
fn obfuscate(file: &str, mut bytes: Vec<u8>) -> (String, Vec<u8>) {
    let hash = |seed: u64| {
        file.bytes().fold(0xcbf2_9ce4_8422_2325 ^ seed, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
    };
    let key = (u128::from(hash(0)) << 64) | u128::from(hash(1));
    let last_first = key.to_le_bytes();
    for (i, b) in bytes.iter_mut().take(32).enumerate() {
        *b ^= last_first[i % 16];
    }
    let h = format!("{key:032X}");
    (format!("{{{}-{}-{}-{}-{}}}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]), bytes)
}

/// The document's font table with the fonts chosen, their relationships, and
/// their files. A file not found is left out: Word then uses the computer's
/// own font of that name, or another.
fn font_table(fonts: &Fonts, files: FontFiles) -> (String, String, Vec<(String, Vec<u8>)>) {
    let mut table = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:fonts xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">",
    );
    let mut rels = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );
    let mut parts = Vec::new();
    for f in fonts.chosen() {
        let family = if f.kind == crate::fonts::Kind::Serif { "roman" } else { "swiss" };
        table.push_str(&format!("<w:font w:name=\"{}\"><w:family w:val=\"{family}\"/>", f.family));
        for (style, element) in STYLES {
            let file = f.file(style);
            let Some(bytes) = files(&file) else { continue };
            let (key, bytes) = obfuscate(&file, bytes);
            let n = parts.len() + 1;
            table.push_str(&format!("<w:{element} r:id=\"rId{n}\" w:fontKey=\"{key}\"/>"));
            rels.push_str(&format!(
                "<Relationship Id=\"rId{n}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/font\" Target=\"fonts/font{n}.odttf\"/>"
            ));
            parts.push((format!("word/fonts/font{n}.odttf"), bytes));
        }
        table.push_str("</w:font>");
    }
    table.push_str("</w:fonts>");
    rels.push_str("</Relationships>");
    (table, rels, parts)
}

fn styles(page: &Page, fitted: Option<&Fitted>) -> String {
    let s = page.size;
    let style = |id: &str, ppr: &str, rpr: &str| {
        format!(
            "<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"{id}\"><w:name w:val=\"{id}\"/>\
<w:basedOn w:val=\"Normal\"/><w:qFormat/><w:pPr>{ppr}</w:pPr><w:rPr>{rpr}</w:rPr></w:style>"
        )
    };
    let rubric_color = page.rubric_color.map(|c| format!("<w:color w:val=\"{c}\"/>")).unwrap_or_default();
    let mut x = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:docDefaults><w:rPrDefault><w:rPr>{f}\
<w:sz w:val=\"{s}\"/><w:szCs w:val=\"{s}\"/><w:lang w:val=\"en-US\"/></w:rPr></w:rPrDefault>\
<w:pPrDefault><w:pPr><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>\
<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>",
        f = fonts_xml(page.font)
    );
    // The headers' own font, and the line spacing of fonts chosen (exact: not
    // in the styles that also hold pictures).
    let head = page.fonts.heads.map(|f| fonts_xml(f.family)).unwrap_or_default();
    let lines = |size: u32, lead: f32, font: Option<&Font>| match font {
        Some(_) => format!(" w:line=\"{}\" w:lineRule=\"exact\"", (size as f32 * 10.0 * lead) as u32),
        None => String::new(),
    };
    let heads = page.fonts.for_heads();
    x.push_str(&style(
        "Title",
        &format!("<w:jc w:val=\"center\"/><w:spacing w:before=\"1440\" w:after=\"240\"{}/>", lines(s * 2, 1.15, heads)),
        &format!("{head}<w:sz w:val=\"{0}\"/><w:szCs w:val=\"{0}\"/>", s * 2),
    ));
    x.push_str(&style(
        "Cover",
        "<w:jc w:val=\"center\"/><w:spacing w:after=\"120\"/>",
        &format!("<w:sz w:val=\"{0}\"/><w:szCs w:val=\"{0}\"/>", s + 4),
    ));
    x.push_str(&style(
        "Section",
        &format!(
            "<w:keepNext/><w:jc w:val=\"center\"/><w:spacing w:before=\"360\" w:after=\"120\"{}/>",
            lines(s + 4, 1.25, heads)
        ),
        &format!("{head}<w:smallCaps/><w:sz w:val=\"{0}\"/><w:szCs w:val=\"{0}\"/>", s + 4),
    ));
    if let Some(f) = fitted {
        for (id, ppr, rpr) in fitted_styles(f) {
            x.push_str(&style(id, &ppr, &rpr));
            let (before, after) = ppr.split_once(" w:after=\"").unwrap_or((&ppr, ""));
            let rest = after.split_once('"').map_or("", |a| a.1);
            x.push_str(&style(&format!("{id}Last"), &format!("{before} w:after=\"0\"{rest}"), &rpr));
        }
    } else {
        let l = lines(s, page.lead, page.fonts.text);
        x.push_str(&style("ItemLine", &format!("<w:keepNext/><w:spacing w:before=\"200\" w:after=\"60\"{l}/>"), ""));
        let rubric = format!("<w:i/>{rubric_color}");
        x.push_str(&style("Rubric", &format!("<w:spacing w:before=\"60\" w:after=\"60\"{l}/>"), &rubric));
        x.push_str(&style("Speech", &format!("<w:spacing w:after=\"80\"{l}/>"), ""));
        x.push_str(&style("Verse", &format!("<w:spacing w:after=\"60\"{l}/>"), ""));
        x.push_str(&style("Prose", &format!("<w:jc w:val=\"both\"/><w:spacing w:after=\"100\"{l}/>"), ""));
    }
    x.push_str(&style("Picture", "<w:jc w:val=\"center\"/><w:spacing w:before=\"60\" w:after=\"60\"/>", ""));
    x.push_str(&style("Contact", "<w:jc w:val=\"center\"/>", ""));
    x.push_str(&style(
        "Licence",
        "<w:jc w:val=\"center\"/><w:spacing w:before=\"240\"/>",
        &format!("<w:sz w:val=\"{0}\"/><w:szCs w:val=\"{0}\"/>", s.saturating_sub(4)),
    ));
    x.push_str(&style("Footer", "<w:jc w:val=\"center\"/>", ""));
    x.push_str("</w:styles>");
    x
}

const NS: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"";

/// Ends the section of `body` so far with `sect` (its settings, in its last
/// paragraph, as Word keeps them); the next starts on a new page.
fn end_section(body: &mut String, sect: &str) {
    if body.ends_with("</w:p>") {
        if let Some(p) = body.rfind("<w:p>") {
            match body[p..].find("</w:pPr>") {
                Some(i) => body.insert_str(p + i, sect),
                None => body.insert_str(p + 5, &format!("<w:pPr>{sect}</w:pPr>")),
            }
            return;
        }
    }
    body.push_str(&format!("<w:p><w:pPr>{sect}</w:pPr></w:p>"));
}

/// Reads one of the app's font files (by its path within `ui`), to go in
/// the Word file.
pub type FontFiles<'a> = &'a dyn Fn(&str) -> Option<Vec<u8>>;

/// The document as the bytes of a `.docx` file (a bulletin set up for
/// book fold).
pub fn to_docx(doc: &Doc, files: FontFiles) -> Result<Vec<u8>, String> {
    build(doc, false, None, files)
}

/// The bulletin as a `.docx` file with its pages as fitted.
pub fn to_docx_fitted(doc: &Doc, fitted: &Fitted, files: FontFiles) -> Result<Vec<u8>, String> {
    let mut doc = doc.clone();
    for j in &fitted.joined {
        if let Some(p) = doc.entries.get_mut(j.at.0).and_then(|e| e.pieces.get_mut(j.at.1)) {
            j.apply(p);
        }
    }
    build(&doc, false, Some(fitted), files)
}

/// The document as a `.docx` file to turn into a PDF: a bulletin's pages
/// one to a page, each its own size (the PDF is then laid out as a
/// booklet, [`crate::booklet`]).
pub fn to_docx_for_pdf(doc: &Doc, files: FontFiles) -> Result<Vec<u8>, String> {
    build(doc, true, None, files)
}

/// The back page from a Word file, if the bulletin has one.
fn back_page(doc: &Doc) -> Result<Option<BackPage>, String> {
    let Some(file) = doc.back.as_ref().and_then(|p| p.back_page.as_ref()).filter(|_| doc.kind == DocKind::Bulletin)
    else {
        return Ok(None);
    };
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let bytes = std::fs::read(file).map_err(|e| format!("could not read the back page {name}: {e}"))?;
    BackPage::read(&bytes).map(Some).map_err(|e| format!("could not use the back page {name}: {e}"))
}

fn build(doc: &Doc, for_pdf: bool, fitted: Option<&Fitted>, files: FontFiles) -> Result<Vec<u8>, String> {
    let paper = doc.back.as_ref().map(|p| p.paper).unwrap_or_default();
    let mut page = Page::for_kind(doc.kind, paper);
    page.fonts = doc.fonts;
    if let Some(f) = doc.fonts.text {
        page.font = f.family;
        page.hang = (page.hang as f32 * f.columns()) as u32;
    }
    let embed = doc.fonts.chosen().next().is_some();
    // For a PDF, each page as it is: not half a sheet.
    if for_pdf {
        page.landscape = false;
    }
    let back_page = back_page(doc)?;
    let mut w = Writer {
        page: &page,
        fitted,
        start_page: false,
        music_breaks: Vec::new(),
        last: false,
        body: String::new(),
        media: Vec::new(),
    };
    w.cover(doc);
    for (i, e) in doc.entries.iter().enumerate() {
        for (j, p) in e.pieces.iter().enumerate() {
            if fitted.is_some_and(|f| f.breaks.contains(&(i, j))) {
                w.start_page = true;
            }
            w.music_breaks = fitted
                .map(|f| f.music_breaks.iter().filter(|b| (b.0, b.1) == (i, j)).map(|b| b.2).collect())
                .unwrap_or_default();
            w.last = fitted.is_some()
                && j + 1 == e.pieces.len()
                && doc.entries.get(i + 1).is_some_and(|n| matches!(n.pieces.first(), Some(Piece::Line { .. })));
            w.piece(p);
            w.last = false;
        }
    }
    if let Some(f) = fitted {
        w.spare_pages(f);
    }
    if let (None, Some(back)) = (&back_page, &doc.back) {
        w.back(back);
        // Nothing on it: a page all the same.
        if w.start_page {
            w.para("Normal", "", "");
        }
    }

    let orient = if page.landscape { " w:orient=\"landscape\"" } else { "" };
    // The bulletin's first page has the service on it, and its number;
    // the script's is its cover.
    let title_page = if doc.kind == DocKind::Bulletin { "" } else { "<w:titlePg/>" };
    let sect = format!(
        "<w:sectPr><w:footerReference w:type=\"default\" r:id=\"rIdFooter\"/>\
<w:pgSz w:w=\"{}\" w:h=\"{}\"{orient}/>\
<w:pgMar w:top=\"{m}\" w:right=\"{m}\" w:bottom=\"{m}\" w:left=\"{m}\" w:header=\"360\" w:footer=\"360\" w:gutter=\"0\"/>\
{title_page}</w:sectPr>",
        page.width,
        page.height,
        m = page.margin
    );
    // The namespaces the back page's text uses, beside the bulletin's own.
    let mut ns = NS.to_string();
    if let Some(b) = &back_page {
        for (prefix, uri) in &b.namespaces {
            if !ns.contains(&format!("xmlns:{prefix}=")) {
                ns.push_str(&format!(" xmlns:{prefix}=\"{}\"", escape(uri)));
            }
        }
        let ignorable: Vec<&str> =
            b.ignorable.iter().map(String::as_str).filter(|p| ns.contains(&format!("xmlns:{p}="))).collect();
        if !ignorable.is_empty() && ns.contains("xmlns:mc=") {
            ns.push_str(&format!(" mc:Ignorable=\"{}\"", ignorable.join(" ")));
        }
    }
    // A back page from Word: a section of its own (its own margins and
    // columns) on the bulletin's pages, after the bulletin's.
    let mut sect = sect;
    if let Some(b) = &back_page {
        let size = format!("<w:pgSz w:w=\"{}\" w:h=\"{}\"{orient}/>", page.width, page.height);
        let (body, last) = b.for_page(&size);
        end_section(&mut w.body, &sect);
        w.body.push_str(&body);
        if let Some(last) = last {
            sect = last;
        }
    }
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document {ns}><w:body>{}{sect}</w:body></w:document>",
        w.body
    );
    let footer = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:ftr {NS}><w:p><w:pPr><w:pStyle w:val=\"Footer\"/></w:pPr>\
<w:r><w:fldChar w:fldCharType=\"begin\"/></w:r><w:r><w:instrText xml:space=\"preserve\"> PAGE </w:instrText></w:r>\
<w:r><w:fldChar w:fldCharType=\"separate\"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType=\"end\"/></w:r></w:p></w:ftr>"
    );
    let book_fold = if doc.kind == DocKind::Bulletin && !for_pdf { "<w:bookFoldPrinting/>" } else { "" };
    // (Kept when the file is saved again in Word.)
    let embed_fonts = if embed { "<w:embedTrueTypeFonts/>" } else { "" };
    let settings = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:settings xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">{embed_fonts}{book_fold}\
<w:defaultTabStop w:val=\"720\"/><w:compat><w:compatSetting w:name=\"compatibilityMode\" \
w:uri=\"http://schemas.microsoft.com/office/word\" w:val=\"15\"/></w:compat></w:settings>"
    );
    let mut rels = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rIdStyles\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
<Relationship Id=\"rIdSettings\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings\" Target=\"settings.xml\"/>\
<Relationship Id=\"rIdFooter\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer\" Target=\"footer1.xml\"/>",
    );
    for (i, m) in w.media.iter().enumerate() {
        rels.push_str(&format!(
            "<Relationship Id=\"rIdImg{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/{}\"/>",
            i + 1,
            m.name
        ));
    }
    if embed {
        rels.push_str("<Relationship Id=\"rIdFonts\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/fontTable\" Target=\"fontTable.xml\"/>");
    }
    for r in back_page.iter().flat_map(|b| &b.rels) {
        let mode = if r.external { " TargetMode=\"External\"" } else { "" };
        rels.push_str(&format!(
            "<Relationship Id=\"{}\" Type=\"{}\" Target=\"{}\"{mode}/>",
            r.id,
            escape(&r.kind),
            r.target
        ));
    }
    rels.push_str("</Relationships>");
    let mut content_types = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
<Default Extension=\"xml\" ContentType=\"application/xml\"/>\
<Default Extension=\"png\" ContentType=\"image/png\"/>\
<Default Extension=\"jpeg\" ContentType=\"image/jpeg\"/>\
<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
<Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
<Override PartName=\"/word/settings.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml\"/>\
<Override PartName=\"/word/footer1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml\"/>",
    );
    if embed {
        content_types.push_str("<Default Extension=\"odttf\" ContentType=\"application/vnd.openxmlformats-officedocument.obfuscatedFont\"/>\
<Override PartName=\"/word/fontTable.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.fontTable+xml\"/>");
    }
    if let Some(b) = &back_page {
        for (ext, ct) in &b.defaults {
            if !matches!(ext.as_str(), "png" | "jpeg" | "xml" | "rels" | "odttf") {
                content_types.push_str(&format!(
                    "<Default Extension=\"{}\" ContentType=\"{}\"/>",
                    escape(ext),
                    escape(ct)
                ));
            }
        }
        for (part, ct) in &b.overrides {
            content_types.push_str(&format!(
                "<Override PartName=\"{}\" ContentType=\"{}\"/>",
                escape(part),
                escape(ct)
            ));
        }
    }
    content_types.push_str("</Types>");
    let root_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
</Relationships>";

    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let err = |e: zip::result::ZipError| e.to_string();
    let mut add = |name: &str, bytes: &[u8]| -> Result<(), String> {
        zip.start_file(name, opts).map_err(err)?;
        zip.write_all(bytes).map_err(|e| e.to_string())
    };
    add("[Content_Types].xml", content_types.as_bytes())?;
    add("_rels/.rels", root_rels.as_bytes())?;
    add("word/document.xml", document.as_bytes())?;
    let mut styles = styles(&page, fitted);
    if let Some(b) = &back_page {
        styles = styles.replace("</w:styles>", &format!("{}</w:styles>", b.styles));
        // The namespaces its styles use (Word's newer settings, `w14:`…).
        let root = "<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"";
        let mut decl = String::from(root);
        for (prefix, uri) in &b.style_namespaces {
            if !decl.contains(&format!("xmlns:{prefix}=")) {
                decl.push_str(&format!(" xmlns:{prefix}=\"{}\"", escape(uri)));
            }
        }
        let ignorable: Vec<&str> =
            b.style_ignorable.iter().map(String::as_str).filter(|p| decl.contains(&format!("xmlns:{p}="))).collect();
        if !ignorable.is_empty() && decl.contains("xmlns:mc=") {
            decl.push_str(&format!(" mc:Ignorable=\"{}\"", ignorable.join(" ")));
        }
        styles = styles.replacen(root, &decl, 1);
    }
    add("word/styles.xml", styles.as_bytes())?;
    add("word/settings.xml", settings.as_bytes())?;
    add("word/footer1.xml", footer.as_bytes())?;
    add("word/_rels/document.xml.rels", rels.as_bytes())?;
    if embed {
        let (table, rels, parts) = font_table(&doc.fonts, files);
        add("word/fontTable.xml", table.as_bytes())?;
        add("word/_rels/fontTable.xml.rels", rels.as_bytes())?;
        for (path, bytes) in &parts {
            add(path, bytes)?;
        }
    }
    for m in &w.media {
        add(&format!("word/media/{}", m.name), &m.bytes)?;
    }
    for (path, bytes) in back_page.iter().flat_map(|b| &b.parts) {
        add(path, bytes)?;
    }
    Ok(zip.finish().map_err(err)?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bulletins_on_11x17_letter_or_legal() {
        let page = |paper| Page::for_kind(DocKind::Bulletin, paper);
        // Book fold keeps one page's size (half the sheet), the sheet landscape.
        // 17 × 11 in, folded to 8.5 × 11 in pages.
        let t = page(BulletinPaper::Tabloid);
        assert_eq!((t.width, t.height, t.landscape), (12240, 15840, true));
        assert_eq!(t.text + 2 * t.margin, t.width);
        // 11 × 8.5 in, folded to 5.5 × 8.5 in pages.
        let l = page(BulletinPaper::Letter);
        assert_eq!((l.width, l.height), (7920, 12240));
        assert_eq!(l.text + 2 * l.margin, 7920);
        // 14 × 8.5 in, folded to 7 × 8.5 in pages (as the parish's own bulletin).
        let g = page(BulletinPaper::Legal);
        assert_eq!((g.width, g.height, g.landscape), (10080, 12240, true));
        assert_eq!(g.text + 2 * g.margin, 10080);
        assert_eq!(BulletinPaper::default(), BulletinPaper::Tabloid);
    }

    #[test]
    fn a_hymn_verse_carries_on_level_a_psalm_verse_hangs() {
        let page = Page::for_kind(DocKind::Bulletin, BulletinPaper::Legal);
        let verse = |hang| {
            let mut w = Writer {
                page: &page,
                fitted: None,
                start_page: false,
                music_breaks: Vec::new(),
                last: false,
                body: String::new(),
                media: Vec::new(),
            };
            let line = |t: &str| vec![Run { text: t.into(), bold: false, italic: false, color: None, src: None }];
            w.piece(&Piece::Verse {
                number: "2".into(),
                lines: vec![line("O come, thou Wisdom from on high,"), line("who orderest all things mightily;")],
                indents: vec![1, 1],
                tail: None,
                hang,
            });
            w.body
        };
        // Every paragraph of a hymn's verse after the first starts where its
        // text does: no hanging indent.
        let hymn = verse(false);
        assert!(hymn.contains("w:hanging=\"0\""), "{hymn}");
        let psalm = verse(true);
        assert!(psalm.contains("w:hanging=\"360\""), "{psalm}");
    }

    #[test]
    fn lines_of_music_are_crops_of_one_picture() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend(1000u32.to_be_bytes());
        png.extend(300u32.to_be_bytes());
        let file = std::env::temp_dir().join(format!("episco-lines-{}.png", std::process::id()));
        std::fs::write(&file, png).unwrap();
        let page = Page::for_kind(DocKind::Bulletin, BulletinPaper::Tabloid);
        let write = |lines| {
            let mut w = Writer {
                page: &page,
                fitted: None,
                start_page: false,
                music_breaks: vec![2],
                last: false,
                body: String::new(),
                media: Vec::new(),
            };
            w.piece(&Piece::Image { path: file.clone(), alt: String::new(), lines });
            assert_eq!(w.media.len(), 1);
            let tall: u64 = w
                .body
                .split("<wp:extent ")
                .skip(1)
                .map(|x| x.split("cy=\"").nth(1).unwrap().split('"').next().unwrap().parse::<u64>().unwrap())
                .sum();
            (w.body.matches("<w:p>").count(), tall, w.body)
        };
        let (whole, height, _) = write(None);
        let (parts, sum, body) = write(Some(MusicLines { width: 1000, height: 300, cuts: vec![90, 201] }));
        let _ = std::fs::remove_file(&file);
        assert_eq!((whole, parts), (1, 3));
        assert_eq!(sum, height, "as tall as the whole");
        // The line chosen to starts a page, and only that one.
        let starts: Vec<bool> = body.split("<w:p>").skip(1).map(|p| p.contains("<w:pageBreakBefore/>")).collect();
        assert_eq!(starts, [false, false, true]);
        assert!(body.contains("<a:srcRect t=\"30000\" b=\"33000\"/>"), "{body}");
    }

    #[test]
    fn reads_png_and_jpeg_sizes() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend(640u32.to_be_bytes());
        png.extend(120u32.to_be_bytes());
        assert_eq!(image_size(&png), Some((640, 120)));
        // SOI, APP0 (length 4), SOF0 with 100 × 50.
        let jpg = [0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0, 0xFF, 0xC0, 0, 11, 8, 0, 50, 0, 100, 3, 0, 0, 0];
        assert_eq!(image_size(&jpg), Some((100, 50)));
        assert_eq!(image_size(b"GIF89a"), None);
    }

    fn part(docx: &[u8], name: &str) -> String {
        use std::io::Read;
        let mut z = zip::ZipArchive::new(Cursor::new(docx)).unwrap();
        let mut f = z.by_name(name).unwrap();
        let mut s = String::new();
        f.read_to_string(&mut s).unwrap();
        s
    }

    /// A fitted bulletin: its pages start where they were chosen to, its
    /// lines are joined, and the blank pages come before the back page.
    #[test]
    fn a_fitted_bulletin_keeps_its_pages() {
        let run = |t: &str| vec![Run { text: t.into(), bold: false, italic: false, color: None, src: None }];
        let doc = |pieces: Vec<Piece>| {
            let mut d = crate::bulletin::bulletin(&crate::Service::default(), &ParishInfo::default());
            d.entries = vec![crate::bulletin::Entry { cue: None, style: crate::bulletin::BulletinStyle::Full, pieces }];
            d
        };
        let speech = Piece::Speech {
            label: Some("All".into()),
            lines: ["one", "two", "three", "four", "five"].map(run).to_vec(),
            joins: vec![1],
            indents: Vec::new(),
        };
        let title =
            Piece::Line { title: "The Creed".into(), detail: None, incipit: None, reference: None, position: None };
        let mut f: Fitted = serde_json::from_str(
            r#"{"breaks":[[0,1]],"joined":[{"at":[0,2],"lines":[1],"between":" / "}],
                "text":11.5,"lead":1.2,"gap":0.75,"music":1,"blank":2}"#,
        )
        .unwrap();
        let d = doc(vec![Piece::Prose { runs: run("Before") }, title, speech]);
        let text = |x: &str| {
            let mut out = String::new();
            for t in x.replace("<w:br/>", "<w:t>|</w:t>").split("<w:t").skip(1) {
                let t = t.split_once('>').map_or("", |t| t.1);
                out.push_str(t.split("</w:t>").next().unwrap_or(""));
            }
            out
        };
        let made = to_docx_fitted(&d, &f, &|_| None).unwrap();
        let xml = part(&made, "word/document.xml");
        // The title starts a page; then two blank ones, and the back page.
        assert_eq!(xml.matches("<w:pageBreakBefore/>").count(), 4);
        let at = xml.find("<w:pageBreakBefore/>").unwrap();
        assert!(xml[at..].find("The Creed") < xml[at..].find("</w:p>"));
        assert!(!xml.contains("w:type=\"page\""));
        // The first line runs on already; the second printed line is joined
        // to the third.
        assert!(text(&xml).contains("one two|three / four|five"), "{}", text(&xml));
        assert!(part(&made, "word/styles.xml").contains("w:line=\"267\" w:lineRule=\"exact\""));
        // All in one paragraph.
        f.joined[0].lines = None;
        f.joined[0].between = " ".into();
        let xml = part(&to_docx_fitted(&d, &f, &|_| None).unwrap(), "word/document.xml");
        assert!(text(&xml).contains("one two three four five"));
    }

    #[test]
    fn a_back_page_from_word_takes_the_place_of_the_parish_details() {
        use crate::bulletin::{Cover, ParishInfo};
        let dir = std::env::temp_dir().join(format!("episco-back-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("back.docx");
        std::fs::write(&file, crate::backpage::tests::sample()).unwrap();
        let parish = ParishInfo { name: "St. Example".into(), back_page: Some(file), ..Default::default() };
        let doc = Doc {
            kind: DocKind::Bulletin,
            cover: Cover::plain("T"),
            entries: vec![],
            back: Some(parish),
            fonts: Fonts::default(),
        };
        let x = to_docx(&doc, &|_| None).unwrap();
        let body = part(&x, "word/document.xml");
        assert!(body.contains(">This Week<") && !body.contains("St. Example"), "{body}");
        assert!(body.contains("xmlns:w14=") && body.contains("mc:Ignorable=\"w14\""));
        assert!(part(&x, "word/styles.xml").contains("w:styleId=\"BkHeading1\""));
        let rels = part(&x, "word/_rels/document.xml.rels");
        assert!(rels.contains("Target=\"bk/media/image1.png\"") && rels.contains("TargetMode=\"External\""), "{rels}");
        assert!(part(&x, "word/settings.xml").contains("bookFoldPrinting"));
        // For a PDF: one page to a page, no book fold.
        let p = to_docx_for_pdf(&doc, &|_| None).unwrap();
        assert!(!part(&p, "word/settings.xml").contains("bookFoldPrinting"));
        assert!(!part(&p, "word/document.xml").contains("w:orient"));
        // A file that isn't there says so.
        let gone =
            Doc { back: Some(ParishInfo { back_page: Some(dir.join("gone.docx")), ..Default::default() }), ..doc };
        assert!(to_docx(&gone, &|_| None).unwrap_err().contains("gone.docx"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_chosen_font_goes_in_the_file() {
        let part = |bytes: &[u8], name: &str| {
            let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
            let mut out = Vec::new();
            std::io::Read::read_to_end(&mut z.by_name(name).ok()?, &mut out).unwrap();
            Some(out)
        };
        let text = |bytes: &[u8], name: &str| part(bytes, name).map(|b| String::from_utf8(b).unwrap());
        let make = |font: Option<&str>, header: Option<&str>| {
            let parish = ParishInfo {
                font: font.map(String::from),
                header_font: header.map(String::from),
                ..Default::default()
            };
            let doc = crate::bulletin::bulletin(&crate::Service::default(), &parish);
            let file = |f: &str| Some([f.as_bytes(), &[0; 64]].concat());
            to_docx(&doc, &file).unwrap()
        };
        // Garamond as it always was: Word's own, nothing in the file.
        let usual = make(None, None);
        assert!(part(&usual, "word/fontTable.xml").is_none());
        assert!(!text(&usual, "word/settings.xml").unwrap().contains("embedTrueTypeFonts"));
        let styles = text(&usual, "word/styles.xml").unwrap();
        assert!(styles.contains("w:ascii=\"Garamond\"") && !styles.contains("exact"));

        let x = make(Some("lora"), Some("open-sans"));
        let styles = text(&x, "word/styles.xml").unwrap();
        assert_eq!(styles.matches("w:ascii=\"Lora\"").count(), 1);
        assert_eq!(styles.matches("w:ascii=\"Open Sans\"").count(), 2, "the title and the sections");
        assert!(styles.contains("w:line=\"300\" w:lineRule=\"exact\""));
        let table = text(&x, "word/fontTable.xml").unwrap();
        assert_eq!(table.matches("w:fontKey=").count(), 8);
        // The key undoes what was done to the file.
        let key = table.split("w:embedRegular r:id=\"rId1\" w:fontKey=\"{").nth(1).unwrap().split('}').next().unwrap();
        let hex = key.replace('-', "");
        let key: Vec<u8> = (0..16).rev().map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect();
        let mut font = part(&x, "word/fonts/font1.odttf").unwrap();
        assert!(!font.starts_with(b"fonts/lora"));
        font.iter_mut().take(32).enumerate().for_each(|(i, b)| *b ^= key[i % 16]);
        assert!(font.starts_with(b"fonts/lora/Lora-Regular.ttf\0"));

        // Only the headers': the text is as it was.
        let x = make(None, Some("cabin"));
        let styles = text(&x, "word/styles.xml").unwrap();
        assert!(styles.contains("w:ascii=\"Garamond\"") && styles.matches("w:ascii=\"Cabin\"").count() == 2);
        assert_eq!(text(&x, "word/fontTable.xml").unwrap().matches("w:fontKey=").count(), 4);
    }
}
