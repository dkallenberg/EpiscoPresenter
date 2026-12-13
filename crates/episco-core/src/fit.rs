//! Fitting an item's text to each screen's slides.
//!
//! Every slide type holds so many lines of text: the number set in the
//! Layout tool, or what its text box holds at its type size. The sanctuary
//! keeps the slides as written (the `---` breaks) and only splits one that
//! is too long. A hymn verse on the sanctuary is split into even parts (ten
//! lines: five and five), at the end of a line, measured with its lines
//! wrapped at whole words as the sanctuary and the Editor wrap them. The live stream's boxes usually hold more, so it runs the
//! written slides together where they fit (two verses of a hymn, more of
//! the Creed), and splits where they do not.
//!
//! A split falls at the end of a line where it can, else at the punctuation
//! nearest the end of the room (a full stop, semicolon or colon before a
//! comma, a comma before a space), and a response stays on the slide of the
//! line it answers. `--- stream` and `--- sanctuary` in a file break one
//! screen only.
//!
//! The operator steps through both screens together: a step begins wherever
//! either screen begins a slide, and the other screen holds its slide.

use crate::category::ElementCategory;
use crate::document::{split_indent, with_indent, Block, Line, LiturgyDocument, Slide, Span};
use crate::look::{Layout, Output};
use crate::template::Templates;

/// Room between paragraphs, in lines (none in a box of a line or two).
const GAP: f32 = 0.25;

fn gap(cap: &Capacity) -> f32 {
    if cap.lines < 4.0 {
        0.0
    } else {
        GAP
    }
}

/// How much text one slide type holds, and how it lays text out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Capacity {
    /// Lines of text a slide holds.
    pub lines: f32,
    /// Characters a line holds (less a speaker label's column).
    pub chars: usize,
    /// A paragraph's lines run together (the stream's hymn verses).
    pub join: bool,
    /// Rubrics are shown, so they take room.
    pub rubrics: bool,
    /// Written slides run together where they fit.
    pub pack: bool,
    /// How far past `lines` a written slide may run before it is split
    /// (the text shrinks a little to fit): 1.0 when the operator set the
    /// number of lines.
    pub slack: f32,
    /// A slide too long is split into even parts at line ends, its lines
    /// wrapped at whole words (a hymn's verses on the sanctuary).
    pub balance: bool,
}

impl Capacity {
    /// No fitting: the slides as written.
    pub const AS_WRITTEN: Capacity = Capacity {
        lines: f32::INFINITY,
        chars: 1000,
        join: false,
        rubrics: false,
        pack: false,
        slack: 1.0,
        balance: false,
    };
}

/// The built-in text box of each slide type: width, height and type size on
/// the 1920×1080 stage, and whether lines run together. These match the
/// defaults in `ui/js/templates.js`.
const TEXT_BOXES: &[(&str, f32, f32, f32, bool)] = &[
    ("stream.left_panel", 800.0, 908.0, 52.0, false),
    ("stream.bottom_bar", 1808.0, 344.0, 50.0, false),
    ("stream.lower_third", 1228.0, 116.0, 50.0, false),
    ("stream.hymn", 960.0, 830.0, 52.0, true),
    ("sanctuary.prayer", 1780.0, 718.0, 73.0, false),
    ("sanctuary.psalm", 1780.0, 718.0, 73.0, false),
    ("sanctuary.hymn", 1700.0, 920.0, 76.0, false),
];

/// The slide type an item's slides use on a screen (as `slideTypeFor` in
/// `ui/js/templates.js`), or `None` for the fixed layouts.
pub fn slide_type(output: Output, layout: Layout, category: ElementCategory) -> Option<&'static str> {
    match output {
        Output::Sanctuary => match layout {
            // A hymn's verses: a verse a slide, a long one split in two.
            Layout::Lyrics => Some("sanctuary.hymn"),
            Layout::InfoBar | Layout::LowerThird => None,
            _ if category == ElementCategory::Homily => Some("sanctuary.sermon"),
            _ if category == ElementCategory::Psalm => Some("sanctuary.psalm"),
            _ => Some("sanctuary.prayer"),
        },
        Output::Stream => match layout {
            Layout::LeftPanel => Some("stream.left_panel"),
            Layout::LeftPanelWide => Some("stream.hymn"),
            Layout::BottomBar => Some("stream.bottom_bar"),
            Layout::LowerThird => Some("stream.lower_third"),
            _ => None,
        },
    }
}

/// Lines of text a sanctuary slide holds: the Confession's slides, whose
/// type size is about right.
pub const SANCTUARY_LINES: f32 = 9.0;

/// Lines of a hymn verse a sanctuary slide holds: a longer verse is split.
pub const SANCTUARY_HYMN_LINES: f32 = 6.0;

/// The slide types whose text can be fitted.
pub fn fits(key: &str) -> bool {
    TEXT_BOXES.iter().any(|t| t.0 == key)
}

/// What a slide type holds, with the operator's changes from the Layout tool
/// (a moved or resized text box, a new type size, "Lines per slide").
pub fn capacity(key: Option<&str>, templates: &Templates) -> Capacity {
    let Some((key, w, h, size, join)) = key.and_then(|k| TEXT_BOXES.iter().find(|t| t.0 == k)).copied() else {
        return Capacity::AS_WRITTEN;
    };
    let custom = templates.get(key);
    let text = custom.and_then(|t| t.elements.get("text"));
    let w = text.and_then(|e| e.w).unwrap_or(w);
    let h = text.and_then(|e| e.h).unwrap_or(h);
    let size = text.and_then(|e| e.size).unwrap_or(size).max(8.0);
    let stream = key.starts_with("stream.");
    let set = custom.and_then(|t| t.max_lines);
    let join = custom.and_then(|t| t.line_breaks.as_deref()).map(|b| b == "join").unwrap_or(join);
    if !stream {
        // The sanctuary: nine lines a slide, the size of the Confession's
        // slides; a slide that would need text more than about 10% smaller
        // is split. Shorter slides keep their larger type. A hymn verse:
        // six lines, exactly (as `sanctuaryHymnWrap` in `ui/js/templates.js`).
        let hymn = key == "sanctuary.hymn";
        let usual = if hymn { SANCTUARY_HYMN_LINES } else { SANCTUARY_LINES };
        let lines = set.map(|n| n as f32).unwrap_or(usual).max(1.0);
        // The type size at which that many lines (and the room between
        // paragraphs) fill the box (line height 1.25).
        let fill = (h / (lines * 1.25 + 0.6)).min(size);
        return Capacity {
            lines,
            chars: ((w / (fill * 0.5)) as usize).max(10),
            join,
            rubrics: false,
            pack: false,
            slack: if hymn { 1.0 } else { 1.1 },
            balance: hymn,
        };
    }
    // The stream fills its boxes.
    let lines = set.map(|n| n as f32).unwrap_or_else(|| (h / (size * 1.25)).round()).max(1.0);
    Capacity {
        lines,
        chars: ((w / (size * 0.46)) as usize).max(10),
        join,
        // Rubrics are for the bulletin and the script; one that chose
        // the live stream is still shown.
        rubrics: false,
        pack: stream,
        slack: if set.is_some() { 1.0 } else { 1.2 },
        balance: false,
    }
}

/// The slides of both screens and the steps through them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fitted {
    /// The sanctuary's slide at each step (a slide repeats while the stream
    /// moves on through a longer passage).
    pub steps: Vec<Slide>,
    /// The stream's slides, when they differ from the steps.
    pub stream: Vec<Slide>,
    /// The stream's slide at each step (empty with `stream`).
    pub stream_at: Vec<usize>,
}

/// Fits `doc` to both screens. `keep` says which blocks are shown at all
/// (a reading's slides leave out its text).
pub fn fit(doc: &LiturgyDocument, sanctuary: Capacity, stream: Capacity, keep: &dyn Fn(&Block) -> bool) -> Fitted {
    let a = layout(doc, Output::Sanctuary, sanctuary, keep);
    let b = layout(doc, Output::Stream, stream, keep);
    if a.is_empty() || b.is_empty() {
        return Fitted { steps: a.into_iter().map(|s| s.0).collect(), ..Default::default() };
    }
    let mut starts: Vec<Pos> = a.iter().chain(b.iter()).map(|s| s.1).collect();
    starts.sort_unstable();
    starts.dedup();
    let at = |list: &[(Slide, Pos)], p: Pos| list.iter().rposition(|s| s.1 <= p).unwrap_or(0);
    let same = a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| x == y);
    if same {
        return Fitted { steps: a.into_iter().map(|s| s.0).collect(), ..Default::default() };
    }
    let steps = starts.iter().map(|&p| a[at(&a, p)].0.clone()).collect();
    let stream_at = starts.iter().map(|&p| at(&b, p)).collect();
    Fitted { steps, stream: b.into_iter().map(|s| s.0).collect(), stream_at }
}

/// Where a slide begins in the document: block, line, character.
type Pos = (usize, usize, usize);

#[derive(Debug, Clone)]
struct Part {
    block: Block,
    at: Pos,
}

/// How a written slide began, weakest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Begins {
    Start,
    /// A `---` break: the stream may run text on across it.
    Break,
    /// A break for this screen only: always kept.
    Own,
    Heading,
}

struct Draft {
    heading: Option<String>,
    section_start: bool,
    level: Option<u8>,
    parts: Vec<Part>,
    begins: Begins,
    start: Pos,
}

/// One screen's slides, each with where it begins.
fn layout(doc: &LiturgyDocument, output: Output, cap: Capacity, keep: &dyn Fn(&Block) -> bool) -> Vec<(Slide, Pos)> {
    let drafts = gather(doc, output, keep);
    let mut packed: Vec<Draft> = Vec::new();
    for d in drafts {
        if let Some(prev) = packed.last_mut() {
            if cap.pack && d.begins == Begins::Break && mergeable(prev) && mergeable(&d) {
                let both = total(prev.parts.iter().chain(&d.parts), &cap);
                if both <= cap.lines + 0.01 {
                    prev.parts.extend(d.parts);
                    continue;
                }
            }
        }
        packed.push(d);
    }
    let mut out = Vec::new();
    for d in packed {
        let too_long = total(d.parts.iter(), &cap) > cap.lines * cap.slack + 0.01;
        let pieces = match (too_long && mergeable(&d), cap.balance) {
            (true, true) => balanced(d.parts, &cap),
            (true, false) => split(d.parts, &cap),
            _ => vec![d.parts],
        };
        for (i, parts) in pieces.into_iter().enumerate() {
            let start = if i == 0 { d.start } else { parts.first().map_or(d.start, |p| p.at) };
            let slide = Slide {
                heading: d.heading.clone(),
                section_start: d.section_start && i == 0,
                level: d.level.filter(|_| d.section_start && i == 0),
                blocks: parts.into_iter().map(|p| p.block).collect(),
                sanctuary: None,
                stream: None,
                operator: None,
            };
            out.push((slide, start));
        }
    }
    out
}

/// A slide that may be run together with another, or split: text only.
fn mergeable(d: &Draft) -> bool {
    !d.parts.is_empty() && d.parts.iter().all(|p| matches!(p.block, Block::Paragraph { .. }))
}

struct Gather<'a> {
    out: Vec<Draft>,
    heading: Option<String>,
    parts: Vec<Part>,
    /// Text was seen since the last break (perhaps all left out).
    saw: bool,
    fresh: bool,
    fresh_at: Pos,
    level: Option<u8>,
    begins: Begins,
    /// The other screen broke a paragraph in two just here: this screen
    /// puts the halves back together (a verse split on the sanctuary only
    /// stays one verse on the stream).
    rejoin: bool,
    keep: &'a dyn Fn(&Block) -> bool,
}

impl Gather<'_> {
    fn flush(&mut self) -> bool {
        let pushed = if !self.parts.is_empty() {
            let start = if self.fresh { self.fresh_at } else { self.parts[0].at };
            self.out.push(Draft {
                heading: self.heading.clone(),
                section_start: self.fresh,
                level: self.level.filter(|_| self.fresh),
                parts: std::mem::take(&mut self.parts),
                begins: if self.fresh { Begins::Heading } else { self.begins },
                start,
            });
            true
        } else if self.fresh && self.heading.is_some() && !self.saw {
            // A heading alone: a title slide.
            self.out.push(Draft {
                heading: self.heading.clone(),
                section_start: true,
                level: self.level,
                parts: Vec::new(),
                begins: Begins::Heading,
                start: self.fresh_at,
            });
            true
        } else {
            false
        };
        if pushed || self.saw {
            self.fresh = false;
        }
        self.saw = false;
        pushed
    }
}

/// The written slides for one screen (its own breaks and the `---` ones).
fn gather(doc: &LiturgyDocument, output: Output, keep: &dyn Fn(&Block) -> bool) -> Vec<Draft> {
    let mut g = Gather {
        out: Vec::new(),
        heading: None,
        parts: Vec::new(),
        saw: false,
        fresh: false,
        fresh_at: (0, 0, 0),
        level: None,
        begins: Begins::Start,
        rejoin: false,
        keep,
    };
    // Music carrying its own words: the music or the words, by the item's rule.
    let shown = crate::shows::shown(doc, output.into());
    for (i, block) in doc.blocks.iter().enumerate() {
        let rejoin = std::mem::take(&mut g.rejoin);
        match block {
            Block::SlideBreak => {
                let pushed = g.flush();
                g.begins = if pushed { Begins::Break } else { g.begins.max(Begins::Break) };
                // The music before the Gospel is a slide of its own: the
                // slides after it (the announcement …) are not under its
                // heading, so they keep their speakers' labels.
                if pushed && g.heading.as_deref() == Some(crate::propers::GOSPEL_MUSIC) {
                    g.heading = None;
                    g.level = None;
                }
            }
            Block::OutputBreak { output: o } if *o == output => {
                g.flush();
                g.begins = Begins::Own;
            }
            Block::OutputBreak { .. } => {
                // Only right after the paragraph it breaks.
                g.rejoin = i > 0 && g.parts.last().is_some_and(|p| p.at.0 == i - 1);
            }
            Block::Paragraph { on, role, lines } if rejoin && shown[i] && (g.keep)(block) => {
                g.saw = true;
                let last = g.parts.last_mut().map(|p| &mut p.block);
                match last {
                    Some(Block::Paragraph { on: o, role: r, lines: before }) if r == role && o == on => {
                        before.extend(lines.iter().cloned())
                    }
                    _ => g.parts.push(Part { block: block.clone(), at: (i, 0, 0) }),
                }
            }
            Block::Heading { text, level } => {
                if !g.parts.is_empty() || g.fresh || g.saw {
                    g.flush();
                }
                g.heading = Some(text.clone());
                g.level = Some(*level);
                g.fresh = true;
                g.fresh_at = (i, 0, 0);
            }
            other => {
                g.saw = true;
                if shown[i] && (g.keep)(other) {
                    g.parts.push(Part { block: other.clone(), at: (i, 0, 0) });
                }
            }
        }
    }
    g.flush();
    let mut out = g.out;
    if let Some(first) = out.first_mut() {
        if first.begins != Begins::Heading {
            first.begins = Begins::Start;
        }
    }
    out
}

// ---- measuring --------------------------------------------------------------

fn is_rubric(b: &Block) -> bool {
    matches!(b, Block::Paragraph { role: Some(r), .. } if r.is_rubric())
}

fn is_response(b: &Block) -> bool {
    matches!(b, Block::Paragraph { role: Some(r), .. } if r.is_congregational())
}

/// Characters a line of this block holds (a label takes a column).
fn line_chars(b: &Block, cap: &Capacity) -> usize {
    match b {
        // The label is set smaller than the text (about 0.6 of its width a
        // letter), with a gap after it.
        Block::Paragraph { role: Some(r), .. } if !r.label().eq_ignore_ascii_case("antiphon") => {
            let label = (r.label().chars().count() as f32 + 1.5) * 0.6;
            ((cap.chars as f32) - label) as usize
        }
        _ => cap.chars,
    }
    .max(8)
}

fn text_len(line: &[Span]) -> (usize, usize) {
    let (indent, bare) = split_indent(line);
    (indent, bare.iter().map(|s| s.text.chars().count()).sum())
}

fn line_rows(line: &[Span], chars: usize) -> f32 {
    let (indent, n) = text_len(line);
    ((n + indent * 3).max(1) as f32 / chars as f32).ceil()
}

/// Lines a block takes on a slide.
fn rows(b: &Block, cap: &Capacity) -> f32 {
    let Block::Paragraph { lines, .. } = b else { return 0.0 };
    // A rubric that chose its places is on this screen (the others were
    // left out); the rest only where the screen shows rubrics.
    let chosen = matches!(b, Block::Paragraph { on: Some(_), .. });
    if is_rubric(b) && !cap.rubrics && !chosen {
        return 0.0;
    }
    if cap.balance && !is_rubric(b) {
        // The sanctuary's hymn: no verse numbers, lines wrapped at words.
        return lines.iter().map(|l| wrapped_rows(l, cap.chars)).sum();
    }
    let chars = line_chars(b, cap);
    if cap.join || is_rubric(b) {
        let n: usize = lines.iter().map(|l| text_len(l).1 + 1).sum();
        return (n.max(1) as f32 / chars as f32).ceil();
    }
    lines.iter().map(|l| line_rows(l, chars)).sum()
}

/// Rows a line takes wrapped at whole words, `chars` to a row (a word
/// longer than a row is broken). As `wrapLine` in `ui/js/templates.js`.
pub fn wrapped_rows(line: &[Span], chars: usize) -> f32 {
    let chars = chars.max(1);
    let (_, bare) = split_indent(line);
    let text: String = bare.iter().map(|s| s.text.as_str()).collect();
    let (mut rows, mut used) = (1usize, 0usize);
    for word in text.split_whitespace() {
        let mut n = word.chars().count();
        if used > 0 && used + 1 + n <= chars {
            used += 1 + n;
            continue;
        }
        if used > 0 {
            rows += 1;
        }
        while n > chars {
            rows += 1;
            n -= chars;
        }
        used = n;
    }
    rows as f32
}

fn total<'a>(parts: impl Iterator<Item = &'a Part>, cap: &Capacity) -> f32 {
    let mut sum = 0.0;
    let mut shown: usize = 0;
    for p in parts {
        let r = rows(&p.block, cap);
        if r > 0.0 {
            sum += r;
            shown += 1;
        }
    }
    sum + gap(cap) * shown.saturating_sub(1) as f32
}

// ---- splitting ---------------------------------------------------------------

/// Fills slides with the parts in order.
struct Filler<'a> {
    cap: &'a Capacity,
    slides: Vec<Vec<Part>>,
    cur: Vec<Part>,
    used: f32,
}

impl Filler<'_> {
    fn gap(&self) -> f32 {
        if self.cur.iter().any(|p| rows(&p.block, self.cap) > 0.0) {
            gap(self.cap)
        } else {
            0.0
        }
    }

    fn room(&self) -> f32 {
        self.cap.lines - self.used - self.gap()
    }

    fn add(&mut self, part: Part) {
        let r = rows(&part.block, self.cap);
        if r > 0.0 {
            self.used += self.gap() + r;
        }
        self.cur.push(part);
    }

    fn flush(&mut self) {
        if !self.cur.is_empty() {
            self.slides.push(std::mem::take(&mut self.cur));
        }
        self.used = 0.0;
    }

    /// A part kept whole, on a new slide if it does not fit here.
    fn whole(&mut self, part: Part) {
        let r = rows(&part.block, self.cap);
        if r > self.room() + 0.01 && !self.cur.is_empty() {
            self.flush();
        }
        self.add(part);
    }

    /// A paragraph split line by line (and within a line if it must be),
    /// leaving `reserve` lines after its last line for a response.
    fn paragraph(&mut self, part: Part, reserve: f32) {
        let Block::Paragraph { on, role, lines } = part.block.clone() else {
            return self.whole(part);
        };
        let chars = line_chars(&part.block, self.cap);
        let b = part.at.0;
        let n = lines.len();
        let mut piece: Vec<Line> = Vec::new();
        let mut piece_at = part.at;
        let mut piece_rows = 0.0;
        // Room for the piece being built.
        let base = |f: &Filler| f.room();
        let mut room = base(self);
        let commit = |f: &mut Filler, piece: &mut Vec<Line>, at: Pos| {
            if !piece.is_empty() {
                f.add(Part {
                    block: Block::Paragraph { on: on.clone(), role: role.clone(), lines: std::mem::take(piece) },
                    at,
                });
            }
        };
        for (j, line) in lines.into_iter().enumerate() {
            let last = j + 1 == n;
            let (indent, mut rest) = split_indent(&line);
            let mut off = 0;
            loop {
                let r = line_rows(&with_indent(&rest, indent), chars);
                let avail = room - piece_rows - if last { reserve } else { 0.0 };
                if r <= avail + 0.01 {
                    piece.push(with_indent(&rest, indent));
                    piece_rows += r;
                    break;
                }
                if !piece.is_empty() || !self.cur.is_empty() {
                    commit(self, &mut piece, piece_at);
                    self.flush();
                    piece_rows = 0.0;
                    room = base(self);
                    piece_at = (b, j, off);
                    continue;
                }
                // Alone on a slide and still too long: split the line.
                let fit_rows = avail.max(1.0).floor();
                let limit = ((fit_rows * chars as f32) as usize).saturating_sub(indent * 3).max(chars / 2);
                match split_line(&rest, limit) {
                    Some((head, tail, used)) => {
                        piece.push(with_indent(&head, indent));
                        commit(self, &mut piece, piece_at);
                        self.flush();
                        piece_rows = 0.0;
                        room = base(self);
                        off += used;
                        piece_at = (b, j, off);
                        rest = tail;
                    }
                    None => {
                        piece.push(with_indent(&rest, indent));
                        piece_rows += r;
                        break;
                    }
                }
            }
        }
        commit(self, &mut piece, piece_at);
    }
}

/// Splits a slide's parts into slides that fit.
fn split(parts: Vec<Part>, cap: &Capacity) -> Vec<Vec<Part>> {
    // Groups: rubrics go with what follows; a short response goes with the
    // words it answers.
    let mut groups: Vec<Vec<Part>> = Vec::new();
    let mut pending: Vec<Part> = Vec::new();
    for p in parts {
        if is_rubric(&p.block) {
            pending.push(p);
            continue;
        }
        let answers = is_response(&p.block) && rows(&p.block, cap) <= 2.0;
        match groups.last_mut() {
            Some(g) if pending.is_empty() && answers && g.last().is_some_and(|l| !is_response(&l.block)) => g.push(p),
            _ => {
                let mut g = std::mem::take(&mut pending);
                g.push(p);
                groups.push(g);
            }
        }
    }
    if !pending.is_empty() {
        groups.push(pending);
    }

    let mut f = Filler { cap, slides: Vec::new(), cur: Vec::new(), used: 0.0 };
    for g in groups {
        let need = total(g.iter(), cap);
        if need <= f.room() + 0.01 {
            g.into_iter().for_each(|p| f.add(p));
            continue;
        }
        if !f.cur.is_empty() && need <= cap.lines + 0.01 {
            f.flush();
            g.into_iter().for_each(|p| f.add(p));
            continue;
        }
        // Too long for one slide: split the words, keeping the response(s)
        // at the end with the last of them.
        let responses = g.iter().rev().take_while(|p| is_response(&p.block)).count().min(g.len() - 1);
        let lead = g.len() - responses;
        let reserve = if responses > 0 { total(g[lead..].iter(), cap) + gap(cap) } else { 0.0 };
        for (k, p) in g.into_iter().enumerate() {
            if k < lead && rows(&p.block, cap) > 0.0 {
                f.paragraph(p, if k + 1 == lead { reserve } else { 0.0 });
            } else {
                f.whole(p);
            }
        }
    }
    f.flush();
    f.slides
}

/// Splits a slide (a hymn verse) into as few slides as hold it, of about
/// even length, each starting at the beginning of a line. A break may move
/// a line from the middle to follow a line that ends a sentence or clause;
/// otherwise the longer part comes first.
fn balanced(parts: Vec<Part>, cap: &Capacity) -> Vec<Vec<Part>> {
    // The lines shown: (part, line, rows, ends a sentence or clause).
    let mut lines: Vec<(usize, usize, f32, bool)> = Vec::new();
    for (p, part) in parts.iter().enumerate() {
        let Block::Paragraph { lines: ls, .. } = &part.block else { continue };
        if rows(&part.block, cap) <= 0.0 {
            continue;
        }
        for (j, l) in ls.iter().enumerate() {
            let r = wrapped_rows(l, cap.chars);
            if r > cap.lines + 0.01 {
                // One line too long for a slide: split as anything else.
                return split(parts, cap);
            }
            let text: String = l.iter().map(|s| s.text.as_str()).collect();
            let strong =
                text.trim_end().trim_end_matches(['"', '\'', '’', '”', ')']).ends_with(['.', ';', ':', '!', '?']);
            lines.push((p, j, r, strong));
        }
    }
    let total: f32 = lines.iter().map(|l| l.2).sum();
    let k = (total / cap.lines - 0.01).ceil().max(1.0) as usize;
    if k < 2 || lines.len() < 2 {
        return vec![parts];
    }
    // Where each slide after the first begins (an index into `lines`).
    let mut cuts: Vec<usize> = Vec::new();
    let (mut start, mut done) = (0usize, 0.0f32);
    for piece in 1..k {
        // What is left, shared out evenly, the longer parts first.
        let ideal = done + ((total - done) / (k - piece + 1) as f32 - 0.01).ceil();
        let mut best: Option<(usize, f32, (u8, i32, u8))> = None;
        let mut before = 0.0;
        for c in start + 1..lines.len() {
            before += lines[c - 1].2;
            let after = total - done - before;
            if before > cap.lines + 0.01 {
                break;
            }
            if after > cap.lines * (k - piece) as f32 + 0.01 {
                continue;
            }
            let cum = done + before;
            let off = cum - ideal;
            let near_strong = lines[c - 1].3 && off.abs() <= lines[c - 1].2.max(1.0) + 0.01;
            // Strong punctuation nearby first, then nearest the middle, then
            // the longer part first.
            let key = (u8::from(!near_strong), (off.abs() * 100.0) as i32, u8::from(off < 0.0));
            if best.as_ref().is_none_or(|b| key < b.2) {
                best = Some((c, before, key));
            }
        }
        let Some((c, before, _)) = best else { return split(parts, cap) };
        cuts.push(c);
        start = c;
        done += before;
    }
    let starts: Vec<(usize, usize)> = cuts.iter().map(|&c| (lines[c].0, lines[c].1)).collect();
    let mut out: Vec<Vec<Part>> = vec![Vec::new()];
    for (p, part) in parts.into_iter().enumerate() {
        let here: Vec<usize> = starts.iter().filter(|s| s.0 == p).map(|s| s.1).collect();
        let Block::Paragraph { on, role, lines: ls } = &part.block else {
            out.last_mut().expect("one").push(part);
            continue;
        };
        if here.is_empty() {
            out.last_mut().expect("one").push(part);
            continue;
        }
        let mut from = 0;
        for j in here.into_iter().chain(std::iter::once(ls.len())) {
            if j > from {
                let at = if from == 0 { part.at } else { (part.at.0, from, 0) };
                let block = Block::Paragraph { on: on.clone(), role: role.clone(), lines: ls[from..j].to_vec() };
                out.last_mut().expect("one").push(Part { block, at });
            }
            if j < ls.len() {
                out.push(Vec::new());
            }
            from = j;
        }
    }
    out.retain(|s| !s.is_empty());
    out
}

/// Where the sanctuary begins each slide of a hymn after its first, as
/// (block, line): the breaks written in it, and where a verse too long is
/// split (the Editor marks those).
pub fn sanctuary_starts(doc: &LiturgyDocument, cap: Capacity) -> Vec<(usize, usize)> {
    layout(doc, Output::Sanctuary, cap, &|_| true).into_iter().skip(1).map(|(_, p)| (p.0, p.1)).collect()
}

/// Splits a line at the best place at or before `limit` characters: after a
/// full stop, semicolon, colon, question or exclamation mark; else after a
/// comma; else at a space. Returns the two halves and how many characters
/// the first took (with the space after it).
fn split_line(line: &[Span], limit: usize) -> Option<(Line, Line, usize)> {
    let text: String = line.iter().map(|s| s.text.as_str()).collect();
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= limit {
        return None;
    }
    let limit = limit.min(chars.len() - 1);
    let floor = limit * 2 / 5;
    let after = |set: &[char]| {
        (floor.max(1)..=limit).rev().find(|&i| chars.get(i) == Some(&' ') && i > 0 && set.contains(&chars[i - 1]))
    };
    let at = after(&['.', ';', ':', '?', '!'])
        .or_else(|| after(&[',']))
        .or_else(|| (1..=limit).rev().find(|&i| chars[i] == ' '))?;
    // `at` is a space: the head ends before it, the tail starts after it.
    let mut skip = at;
    while chars.get(skip) == Some(&' ') {
        skip += 1;
    }
    if skip >= chars.len() {
        return None;
    }
    Some((take_chars(line, 0, at), take_chars(line, skip, chars.len()), skip))
}

/// The spans covering characters `from..to` of a line.
fn take_chars(line: &[Span], from: usize, to: usize) -> Line {
    let mut out = Vec::new();
    let mut pos = 0;
    for s in line {
        let n = s.text.chars().count();
        let (a, b) = (from.max(pos), to.min(pos + n));
        if a < b {
            let text: String = s.text.chars().skip(a - pos).take(b - a).collect();
            out.push(Span { text, ..s.clone() });
        }
        pos += n;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::role::Role;

    fn doc(text: &str) -> LiturgyDocument {
        crate::ewm::parse(&format!("---\ntitle: T\n---\n{text}")).unwrap().document
    }

    fn cap(lines: f32, chars: usize, pack: bool) -> Capacity {
        Capacity { lines, chars, join: false, rubrics: pack, pack, slack: 1.0, balance: false }
    }

    fn texts(s: &Slide) -> Vec<String> {
        s.blocks.iter().map(|b| b.plain_text()).collect()
    }

    #[test]
    fn music_with_its_words_the_sanctuary_shows_the_words_the_stream_both() {
        let d = doc("![](a.png){words}\n\n[Celebrant] Blessed be God.\n[People] **And blessed be his kingdom.**\n");
        let f = fit(&d, Capacity::AS_WRITTEN, Capacity::AS_WRITTEN, &|_| true);
        assert_eq!(texts(&f.steps[0]), ["Blessed be God.", "And blessed be his kingdom."]);
        assert_eq!(f.stream.len(), 1);
        assert_eq!(texts(&f.stream[0]), ["", "Blessed be God.", "And blessed be his kingdom."]);
        assert!(matches!(f.stream[0].blocks[0], Block::Image { .. }));
    }

    #[test]
    fn the_stream_runs_written_slides_together_where_they_fit() {
        let d = doc("[1] One\nline\n\n---\n\n[2] Two\nline\n\n---\n\n[3] Three\nline\n\n---\n\n# Next\n\n[4] Four\n");
        let f = fit(&d, Capacity::AS_WRITTEN, cap(5.0, 40, true), &|_| true);
        // Four sanctuary slides; the stream holds two verses a slide, and
        // starts again at the heading.
        assert_eq!(f.steps.len(), 4);
        assert_eq!(f.stream.len(), 3);
        assert_eq!(f.stream_at, [0, 0, 1, 2]);
        assert_eq!(texts(&f.stream[0]), ["One\nline", "Two\nline"]);
        assert!(f.stream[2].section_start);
    }

    #[test]
    fn same_slides_need_no_stream_list() {
        let d = doc("[Priest] A\n\n---\n\n[People] B\n");
        let f = fit(&d, Capacity::AS_WRITTEN, Capacity::AS_WRITTEN, &|_| true);
        assert_eq!(f.steps.len(), 2);
        assert!(f.stream.is_empty() && f.stream_at.is_empty());
    }

    #[test]
    fn the_gospel_acclamation_heading_is_its_own_slide_only() {
        let d: LiturgyDocument = "---\ntitle: The Holy Gospel\ntype: gospel\n---\n# Gospel Acclamation\n![Alleluia](a.png)\n\n---\n\n[Deacon] The Holy Gospel of our Lord Jesus Christ according to Mark.\n[People] **Glory to you, Lord Christ.**\n"
            .parse()
            .unwrap();
        let f = fit(&d, Capacity::AS_WRITTEN, Capacity::AS_WRITTEN, &|_| true);
        assert_eq!(f.steps[0].heading.as_deref(), Some("Gospel Acclamation"));
        assert_eq!(f.steps[1].heading, None);
        assert!(f.stream.iter().skip(1).all(|s| s.heading.is_none()));
    }

    #[test]
    fn a_long_slide_splits_at_punctuation_and_keeps_the_response() {
        let d = doc(
            "[Priest] Almighty God, unto whom all hearts be open, all desires known, and from whom no secrets are hid; cleanse the thoughts of our hearts by the inspiration of thy Holy Spirit.\n[People] **Amen.**\n",
        );
        // Three lines of 40 characters a slide (35 with the label column).
        let f = fit(&d, Capacity::AS_WRITTEN, cap(3.0, 40, true), &|_| true);
        assert_eq!(f.steps.len(), f.stream_at.len());
        assert!(f.stream.len() >= 3, "{:?}", f.stream);
        for s in &f.stream {
            assert!(
                total(
                    s.blocks.iter().map(|b| Part { block: b.clone(), at: (0, 0, 0) }).collect::<Vec<_>>().iter(),
                    &cap(3.0, 40, true)
                ) <= 3.01
            );
        }
        // Each piece ends at punctuation where there is some.
        let first = f.stream[0].blocks[0].plain_text();
        assert!(first.ends_with(',') || first.ends_with(';'), "{first}");
        // The response is on the slide with the last words.
        let last = f.stream.last().unwrap();
        assert_eq!(last.blocks.last().unwrap().role(), Some(&Role::People));
        assert!(last.blocks.len() == 2, "{last:?}");
        // Nothing is lost.
        let all: Vec<String> = f
            .stream
            .iter()
            .flat_map(|s| s.blocks.iter().filter(|b| b.role() == Some(&Role::Priest)).map(|b| b.plain_text()))
            .collect();
        assert_eq!(all.join(" "), d.blocks[0].plain_text());
        // The sanctuary holds its one slide.
        assert!(f.steps.iter().all(|s| s == &f.steps[0]));
    }

    #[test]
    fn own_breaks_and_title_slides() {
        let d = doc("# The First Reading\n---\n[Reader] The word of the Lord.\n--- stream\n[People] **Thanks be to God.**\n--- sanctuary\n[Reader] x\n");
        let f = fit(&d, Capacity::AS_WRITTEN, cap(10.0, 40, true), &|_| true);
        // Sanctuary: title, then "word … Thanks", then "x"; stream: title,
        // "word", then "Thanks … x" (the sanctuary's break is not the stream's).
        assert_eq!(f.steps.len(), 4);
        assert!(f.steps[0].is_title());
        assert_eq!(texts(&f.steps[1]), ["The word of the Lord.", "Thanks be to God."]);
        assert_eq!(texts(&f.stream[2]), ["Thanks be to God.", "x"]);
        assert_eq!(f.stream_at, [0, 1, 2, 2]);
    }

    #[test]
    fn a_verse_broken_on_one_screen_stays_one_verse_on_the_other() {
        let d = doc("[Verse 1] Crown him\nthe Lamb\n--- sanctuary\n[Verse 1] awake, my soul\nand sing\n\n---\n\n[Verse 2] Crown him\n");
        let f = fit(&d, Capacity::AS_WRITTEN, cap(10.0, 40, true), &|_| true);
        // The sanctuary: the verse in two, then verse 2.
        assert_eq!(f.steps.len(), 3);
        assert_eq!(texts(&f.steps[0]), ["Crown him\nthe Lamb"]);
        assert_eq!(texts(&f.steps[1]), ["awake, my soul\nand sing"]);
        // The stream: one verse 1, with verse 2 run on after it.
        assert_eq!(f.stream.len(), 1);
        assert_eq!(texts(&f.stream[0]), ["Crown him\nthe Lamb\nawake, my soul\nand sing", "Crown him"]);
        assert_eq!(f.stream_at, [0, 0, 0]);
        // A different speaker after the break is not run into the verse.
        let d = doc("[Priest] A\n--- sanctuary\n[People] **B**\n");
        let f = fit(&d, Capacity::AS_WRITTEN, cap(10.0, 40, true), &|_| true);
        assert_eq!(texts(&f.stream[0]), ["A", "B"]);
    }

    #[test]
    fn left_out_text_and_indents() {
        let d = doc("# Reading\n---\nThe text itself.\n\n---\n\n[Reader] The word of the Lord.\n");
        let keep = |b: &Block| !matches!(b, Block::Paragraph { role: None, .. });
        let f = fit(&d, Capacity::AS_WRITTEN, Capacity::AS_WRITTEN, &keep);
        assert_eq!(f.steps.len(), 2);
        let ind = doc("[All] Our Father in heaven,\n\thallowed be your Name,\n      on earth as in heaven.\n");
        let Block::Paragraph { lines, .. } = &ind.blocks[0] else { panic!() };
        assert_eq!(split_indent(&lines[1]).0, 1);
        assert_eq!(split_indent(&lines[2]).0, 2);
        assert_eq!(crate::ewm::to_string(&ind).matches('\t').count(), 3);
    }

    #[test]
    fn rubrics_take_no_room_on_any_slides() {
        let t = Templates::default();
        for key in ["sanctuary.prayer", "stream.left_panel", "stream.lower_third"] {
            let cap = capacity(Some(key), &t);
            assert!(!cap.rubrics, "{key}");
            let d = doc("\n[Rubric] *All stand.*\n\n[Rubric: stream] *The choir sings.*\n");
            assert_eq!(rows(&d.blocks[0], &cap), 0.0, "{key}");
            assert!(rows(&d.blocks[1], &cap) > 0.0, "{key}");
        }
    }

    fn hymn(cap_lines: f32) -> Capacity {
        Capacity { lines: cap_lines, chars: 44, join: false, rubrics: false, pack: false, slack: 1.0, balance: true }
    }

    fn verse(n: usize) -> String {
        (1..=n).map(|i| format!("Line {i} of the verse,")).collect::<Vec<_>>().join("\n")
    }

    fn line_counts(f: &Fitted) -> Vec<usize> {
        f.steps
            .iter()
            .map(|s| {
                s.blocks.iter().map(|b| if let Block::Paragraph { lines, .. } = b { lines.len() } else { 0 }).sum()
            })
            .collect()
    }

    #[test]
    fn a_long_hymn_verse_takes_two_even_slides_on_the_sanctuary_only() {
        let d = doc(&format!("[1] {}\n\n---\n\n[2] {}\n", verse(10), verse(6)));
        let f = fit(&d, hymn(6.0), cap(20.0, 60, true), &|_| true);
        assert_eq!(line_counts(&f), [5, 5, 6], "ten lines: five and five; six stay whole");
        // The second half keeps the verse's number (the sanctuary shows none).
        assert!(matches!(&f.steps[1].blocks[0], Block::Paragraph { role: Some(Role::Custom(n)), .. } if n == "1"));
        // The stream keeps the verse whole and holds it.
        assert_eq!(f.stream_at[..2], [0, 0]);
        // Seven lines: four, then three.
        let f = fit(&doc(&format!("[1] {}\n", verse(7))), hymn(6.0), Capacity::AS_WRITTEN, &|_| true);
        assert_eq!(line_counts(&f), [4, 3]);
        // Thirteen lines: three slides.
        let f = fit(&doc(&format!("[1] {}\n", verse(13))), hymn(6.0), Capacity::AS_WRITTEN, &|_| true);
        assert_eq!(line_counts(&f), [5, 4, 4]);
    }

    #[test]
    fn a_hymn_split_falls_after_a_full_stop_near_the_middle() {
        let text = "[1] One,\nTwo,\nThree.\nFour,\nFive,\nSix,\nSeven,\nEight\n";
        let f = fit(&doc(text), hymn(6.0), Capacity::AS_WRITTEN, &|_| true);
        assert_eq!(line_counts(&f), [3, 5], "after “Three.”, not four and four");
        // Too far from the middle: even halves.
        let text = "[1] One.\nTwo,\nThree,\nFour,\nFive,\nSix,\nSeven,\nEight\n";
        assert_eq!(line_counts(&fit(&doc(text), hymn(6.0), Capacity::AS_WRITTEN, &|_| true)), [4, 4]);
    }

    #[test]
    fn hymn_lines_are_measured_wrapped_at_words() {
        let line = |t: &str| vec![Span::plain(t)];
        assert_eq!(wrapped_rows(&line("O God our help in ages past"), 44), 1.0);
        assert_eq!(wrapped_rows(&line("aaaa bbbb cccc"), 9), 2.0, "“aaaa bbbb” then “cccc”");
        assert_eq!(wrapped_rows(&line("aaaaaaaaaaaaaaaaaaaa"), 9), 3.0, "a long word is broken");
        assert_eq!(wrapped_rows(&line(""), 9), 1.0);
        // Four lines that each wrap to two rows: eight rows, split in two.
        let long = "A line long enough that it has to wrap on the sanctuary screen";
        let text = format!("[1] {long}\n{long}\n{long}\n{long}\n");
        assert_eq!(line_counts(&fit(&doc(&text), hymn(6.0), Capacity::AS_WRITTEN, &|_| true)), [2, 2]);
    }

    #[test]
    fn a_sanctuary_break_placed_in_a_verse_is_kept() {
        // Seven lines broken by hand after the second: two and five, each
        // short enough; the stream keeps the verse whole.
        let text = "[1] One\nTwo\n\n--- sanctuary\n\n[1] Three\nFour\nFive\nSix\nSeven\n";
        let d = doc(text);
        let f = fit(&d, hymn(6.0), cap(20.0, 60, true), &|_| true);
        assert_eq!(line_counts(&f), [2, 5]);
        assert_eq!(f.stream.len(), 1);
        assert_eq!(sanctuary_starts(&d, hymn(6.0)).len(), 1);
        // A verse split automatically: its start is inside the verse.
        let d = doc(&format!("[1] {}\n", verse(8)));
        assert_eq!(sanctuary_starts(&d, hymn(6.0)), [(0, 4)]);
    }

    #[test]
    fn capacity_follows_the_layout_tool() {
        let mut t = Templates::new();
        assert_eq!(capacity(Some("stream.lower_third"), &t).lines, 2.0);
        assert_eq!(capacity(Some("sanctuary.title"), &t), Capacity::AS_WRITTEN);
        let sanctuary = capacity(Some("sanctuary.prayer"), &t);
        assert_eq!((sanctuary.lines, sanctuary.slack), (9.0, 1.1), "nine lines, at most about 10% smaller");
        assert_eq!(capacity(Some("stream.left_panel"), &t).lines, 14.0);
        t.insert(
            "stream.lower_third".into(),
            crate::template::SlideTemplate { max_lines: Some(3), ..Default::default() },
        );
        assert_eq!(capacity(Some("stream.lower_third"), &t).lines, 3.0);
        assert!(capacity(Some("stream.hymn"), &t).join);
        let hymn = capacity(Some("sanctuary.hymn"), &t);
        assert_eq!((hymn.lines, hymn.slack, hymn.balance, hymn.chars), (6.0, 1.0, true, 44));
    }
}

#[cfg(test)]
mod library_texts {
    #[test]
    fn sense_lines_round_trip() {
        for f in ["nicene-creed", "lords-prayer", "confession", "rite1/nicene-creed", "rite1/confession"] {
            let path = format!("{}/../../library/{f}.ewm", env!("CARGO_MANIFEST_DIR"));
            let text = std::fs::read_to_string(&path).unwrap();
            let parsed = crate::ewm::parse(&text).unwrap();
            assert!(parsed.warnings.is_empty(), "{f}: {:?}", parsed.warnings);
            let again = crate::ewm::to_string(&parsed.document);
            assert_eq!(crate::ewm::parse(&again).unwrap().document, parsed.document, "{f}");
        }
    }
}
