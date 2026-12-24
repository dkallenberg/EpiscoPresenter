//! Where a picture of music can be cut between its lines, so that the
//! bulletin and script can start a new page there instead of carrying the
//! whole picture over and leaving a gap.
//!
//! The picture itself is not changed: only the rows to cut at are found
//! ([`MusicLines`]), and the preview and the Word file each show the one
//! picture in parts. Lines of music are found by their staves (five long
//! level lines, evenly spaced). A cut goes through blank paper only, above
//! the next staff and below the words under this one. Whenever the picture
//! is not plainly so (no staves, a crooked scan, staves that go together
//! but are not joined), it is kept whole.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use episco_core::bulletin::{Doc, MusicLines, Piece};
use image::{GrayImage, ImageDecoder, ImageReader, Luma};

/// Darker than this is ink (thin staff lines are often grey).
const INK: u8 = 200;

/// Finds the lines of music in the document's pictures.
pub fn split(doc: &mut Doc) {
    for piece in doc.entries.iter_mut().flat_map(|e| &mut e.pieces) {
        if let Piece::Image { path, lines, .. } = piece {
            *lines = lines_of(path);
        }
    }
}

type Found = HashMap<PathBuf, (SystemTime, u64, Option<MusicLines>)>;

/// The lines of the picture at `path`, remembered until the file changes
/// (the preview is redrawn often). `None`: keep it whole.
fn lines_of(path: &Path) -> Option<MusicLines> {
    static FOUND: OnceLock<Mutex<Found>> = OnceLock::new();
    let meta = std::fs::metadata(path).ok()?;
    let (time, len) = (meta.modified().ok()?, meta.len());
    let found = FOUND.get_or_init(Default::default);
    if let Some((t, l, lines)) = found.lock().unwrap_or_else(|e| e.into_inner()).get(path) {
        if (*t, *l) == (time, len) {
            return lines.clone();
        }
    }
    let lines = read(path).and_then(|img| {
        let cuts = cuts(&img);
        (!cuts.is_empty()).then(|| MusicLines { width: img.width(), height: img.height(), cuts })
    });
    found.lock().unwrap_or_else(|e| e.into_inner()).insert(path.to_path_buf(), (time, len, lines.clone()));
    lines
}

/// The picture in greys, on white. Only PNG and JPEG, which the Word file
/// takes; not a photograph that is turned when shown.
fn read(path: &Path) -> Option<GrayImage> {
    let reader = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    if !matches!(reader.format()?, image::ImageFormat::Png | image::ImageFormat::Jpeg) {
        return None;
    }
    let mut decoder = reader.into_decoder().ok()?;
    if decoder.orientation().ok()? != image::metadata::Orientation::NoTransforms {
        return None;
    }
    let img = image::DynamicImage::from_decoder(decoder).ok()?;
    if !img.color().has_alpha() {
        return Some(img.into_luma8());
    }
    let img = img.into_luma_alpha8();
    Some(GrayImage::from_fn(img.width(), img.height(), |x, y| {
        let [l, a] = img.get_pixel(x, y).0.map(u32::from);
        Luma([((l * a + 255 * (255 - a)) / 255) as u8])
    }))
}

/// A staff: its top and bottom lines' rows, and the space between two lines.
#[derive(Debug, Clone, Copy)]
struct Staff {
    top: u32,
    bottom: u32,
    space: f32,
}

/// The rows to cut at, from the top.
fn cuts(img: &GrayImage) -> Vec<u32> {
    let ink = |x: u32, y: u32| img.get_pixel(x, y).0[0] < INK;
    let count: Vec<u32> = (0..img.height()).map(|y| (0..img.width()).filter(|&x| ink(x, y)).count() as u32).collect();
    let Some(staves) = staves(&count, img.width()) else { return Vec::new() };

    // Staves joined by a line down the page (a barline, a brace) are one
    // line of music.
    let mut systems: Vec<Vec<Staff>> = Vec::new();
    for s in staves {
        let joined = systems
            .last()
            .and_then(|l| l.last())
            .is_some_and(|above| (0..img.width()).any(|x| (above.bottom..=s.top).all(|y| ink(x, y))));
        match systems.last_mut() {
            Some(l) if joined => l.push(s),
            _ => systems.push(vec![s]),
        }
    }
    // Each must start alike: a treble staff, then a bass one, are for one
    // player though nothing joins them.
    let alike = |l: &Vec<Staff>| (l.len(), clef_hangs(img, &l[0]));
    if systems.iter().any(|l| alike(l) != alike(&systems[0])) {
        return Vec::new();
    }
    systems.windows(2).filter_map(|w| cut_between(img, &count, w[0].last()?, w[1].first()?)).collect()
}

/// The staves, from how much ink each row has. `None` when some long level
/// lines are not part of one (a box, chant on four lines).
fn staves(count: &[u32], width: u32) -> Option<Vec<Staff>> {
    // Runs of rows with ink for over half the width: (first, last).
    let mut lines: Vec<(u32, u32)> = Vec::new();
    for (y, _) in count.iter().enumerate().filter(|(_, &n)| n * 2 > width) {
        let y = y as u32;
        match lines.last_mut() {
            Some(l) if l.1 + 1 == y => l.1 = y,
            _ => lines.push((y, y)),
        }
    }
    if lines.is_empty() || lines.len() % 5 != 0 {
        return None;
    }
    lines
        .chunks(5)
        .map(|five| {
            let mid = |l: &(u32, u32)| (l.0 + l.1) as f32 / 2.0;
            let space = (mid(&five[4]) - mid(&five[0])) / 4.0;
            let even = five.windows(2).all(|w| (mid(&w[1]) - mid(&w[0]) - space).abs() <= (space * 0.2).max(1.0));
            (even && space >= 3.0).then_some(Staff { top: five[0].0, bottom: five[4].1, space })
        })
        .collect()
}

/// Whether the clef hangs below the staff, as a treble clef does and a bass
/// clef does not.
fn clef_hangs(img: &GrayImage, s: &Staff) -> bool {
    let y = s.bottom + (s.space * 0.6) as u32;
    if y >= img.height() {
        return false;
    }
    // From where the staff starts, about a clef's width.
    let start = (0..img.width()).find(|&x| img.get_pixel(x, s.bottom).0[0] < INK).unwrap_or(0);
    let end = (start + (s.space * 3.5) as u32).min(img.width());
    (start..end).any(|x| img.get_pixel(x, y).0[0] < INK)
}

/// The row to cut at between two staves: in the middle of the widest blank
/// band, below at least the first line of words if there are any. `None`
/// when no band is plainly it.
fn cut_between(img: &GrayImage, count: &[u32], above: &Staff, below: &Staff) -> Option<u32> {
    // Blank bands: (first row, the row after).
    let mut bands: Vec<(u32, u32)> = Vec::new();
    for y in above.bottom + 1..below.top {
        if count[y as usize] > 0 {
            continue;
        }
        match bands.last_mut() {
            Some(b) if b.1 == y => b.1 = y + 1,
            _ => bands.push((y, y + 1)),
        }
    }
    // An end at the staff itself, so that words touching it count as words
    // (with no band below them to cut at).
    bands.push((below.top, below.top));
    // Words spread across the page; a bracket or a tempo mark does not.
    let words = bands.windows(2).position(|w| {
        let (from, to) = (w[0].1, w[1].0);
        let wide = (0..img.width()).filter(|&x| (from..to).any(|y| img.get_pixel(x, y).0[0] < INK)).count();
        wide as u32 * 100 > img.width() * 15 && (to - from) as f32 > above.space * 0.6
    });
    let mut sizes: Vec<(u32, u32)> =
        bands[words.map_or(0, |i| i + 1)..].iter().map(|b| (b.1 - b.0, b.0 + (b.1 - b.0) / 2)).collect();
    sizes.sort_by(|a, b| b.cmp(a));
    let &(best, row) = sizes.first()?;
    // Too narrow, or another as wide (between two verses' words?).
    let unclear = sizes.get(1).is_some_and(|&(next, _)| best * 10 < next * 12);
    (best >= 2 && best as f32 >= above.space * 0.3 && !unclear).then_some(row)
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: u32 = 600;

    fn fill(img: &mut GrayImage, x: std::ops::Range<u32>, y: std::ops::Range<u32>) {
        for y in y {
            for x in x.clone() {
                img.put_pixel(x, y, Luma([0]));
            }
        }
    }

    /// Five lines 10 apart from `top`, with a clef that hangs below (treble)
    /// or not.
    fn staff(img: &mut GrayImage, top: u32, treble: bool) {
        for i in 0..5 {
            fill(img, 0..W, top + i * 10..top + i * 10 + 1);
        }
        fill(img, 10..20, top..top + if treble { 52 } else { 30 });
    }

    /// A line of words 12 tall from `top`.
    fn words(img: &mut GrayImage, top: u32) {
        for i in 0..10 {
            fill(img, 50 + i * 50..80 + i * 50, top..top + 12);
        }
    }

    fn page(h: u32) -> GrayImage {
        GrayImage::from_pixel(W, h, Luma([255]))
    }

    #[test]
    fn cuts_below_the_words_and_above_a_bracket() {
        let mut img = page(400);
        for top in [20, 150, 280] {
            staff(&mut img, top, true);
            words(&mut img, top + 60);
        }
        // A triplet's bracket over the second staff.
        fill(&mut img, 200..260, 140..143);
        let c = cuts(&img);
        assert_eq!(c.len(), 2);
        assert!((92..140).contains(&c[0]) && (222..280).contains(&c[1]), "{c:?}");
    }

    #[test]
    fn verses_stay_together() {
        let mut img = page(300);
        staff(&mut img, 20, true);
        for v in [80, 97, 114] {
            words(&mut img, v);
        }
        staff(&mut img, 170, true);
        let c = cuts(&img);
        assert!(c.len() == 1 && (126..170).contains(&c[0]), "{c:?}");
    }

    #[test]
    fn staves_that_go_together_are_not_cut_apart() {
        let grand = |joined: bool| {
            let mut img = page(500);
            for top in [20, 260] {
                staff(&mut img, top, true);
                staff(&mut img, top + 100, false);
                if joined {
                    fill(&mut img, 0..2, top..top + 141);
                }
            }
            cuts(&img)
        };
        let c = grand(true);
        assert!(c.len() == 1 && (161..260).contains(&c[0]), "{c:?}");
        // Nothing joins them: whole.
        assert!(grand(false).is_empty());
    }

    #[test]
    fn anything_else_is_kept_whole() {
        // No staves; one staff; words that touch the next staff's notes; a
        // ruled box.
        assert!(cuts(&page(100)).is_empty());
        let mut one = page(100);
        staff(&mut one, 20, true);
        assert!(cuts(&one).is_empty());
        let mut tight = page(200);
        staff(&mut tight, 10, true);
        words(&mut tight, 70);
        staff(&mut tight, 110, true);
        fill(&mut tight, 300..303, 75..110);
        assert!(cuts(&tight).is_empty());
        let mut boxed = page(300);
        staff(&mut boxed, 20, true);
        staff(&mut boxed, 150, true);
        fill(&mut boxed, 0..W, 280..282);
        assert!(cuts(&boxed).is_empty());
    }
}
