//! A psalm said or sung antiphonally, side to side: the right side of the
//! church (facing the front) takes one verse, the left side the next, each
//! side's verses printed and shown in its own colour.
//!
//! The front matter says so (`sides: right`, the side that takes the first
//! verse; `right_color: red`, `left_color: green`, by name from [`COLORS`]).
//! Which side takes each verse is kept as the psalm keeps who sings it
//! otherwise: a verse in plain type is the first side's, one in bold the
//! other side's. With sides the bold is not printed or shown; the colour
//! says it. (ui/js/sides.js is the same for the screens and the editor.)

use crate::document::{LiturgyDocument, Span};

/// The colours a side can be given: name and its colour on paper and screen.
pub const COLORS: [(&str, &str); 8] = [
    ("red", "#c00000"),
    ("green", "#2e7d32"),
    ("blue", "#1f5fbf"),
    ("purple", "#7b3fa0"),
    ("orange", "#d26a00"),
    ("brown", "#8b5a2b"),
    ("teal", "#00808a"),
    ("black", "#000000"),
];

/// Front matter: the side that takes the first verse (`right` or `left`).
pub const SIDES: &str = "sides";
pub const RIGHT_COLOR: &str = "right_color";
pub const LEFT_COLOR: &str = "left_color";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Right,
    Left,
}

impl Side {
    fn name(self) -> &'static str {
        match self {
            Side::Right => "right",
            Side::Left => "left",
        }
    }
    fn other(self) -> Side {
        match self {
            Side::Right => Side::Left,
            Side::Left => Side::Right,
        }
    }
}

/// A psalm's two sides and their colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sides {
    /// The side that takes the first verse (its verses are in plain type).
    pub first: Side,
    pub right: &'static str,
    pub left: &'static str,
}

/// A colour by name (any case), else `fallback`.
fn color(name: Option<&str>, fallback: &'static str) -> &'static str {
    let name = name.map(str::trim).unwrap_or("");
    COLORS.iter().map(|(n, _)| *n).find(|n| n.eq_ignore_ascii_case(name)).unwrap_or(fallback)
}

/// A colour's value (`#rrggbb`) by its name.
pub fn hex(name: &str) -> &'static str {
    COLORS.iter().find(|(n, _)| *n == name).map(|(_, h)| *h).unwrap_or("#000000")
}

impl Sides {
    /// The psalm's sides, if it is said side to side.
    pub fn of(doc: &LiturgyDocument) -> Option<Sides> {
        let first = match doc.meta.extra(SIDES)?.trim().to_ascii_lowercase().as_str() {
            "right" => Side::Right,
            "left" => Side::Left,
            _ => return None,
        };
        Some(Sides {
            first,
            right: color(doc.meta.extra(RIGHT_COLOR), "red"),
            left: color(doc.meta.extra(LEFT_COLOR), "green"),
        })
    }

    fn color_of(&self, side: Side) -> &'static str {
        match side {
            Side::Right => self.right,
            Side::Left => self.left,
        }
    }

    /// The side that takes a verse: bold, the second side; else the first.
    pub fn side_of(&self, lines: &[Vec<Span>]) -> Side {
        let words: Vec<&Span> = lines.iter().flatten().filter(|s| !matches!(s.text.trim(), "" | "*")).collect();
        if !words.is_empty() && words.iter().all(|s| s.bold) {
            self.first.other()
        } else {
            self.first
        }
    }

    /// A verse's colour (`#rrggbb`).
    pub fn verse_color(&self, lines: &[Vec<Span>]) -> &'static str {
        hex(self.color_of(self.side_of(lines)))
    }

    /// The congregation's direction, printed before the verses.
    pub fn rubric(&self) -> String {
        let (a, b) = (self.first, self.first.other());
        format!(
            "We will pray the Psalm antiphonally, with the {} side (facing the front) praying the {} verses, and the {} side praying the {} verses.",
            a.name(),
            self.color_of(a),
            b.name(),
            self.color_of(b),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::FrontMatter;

    fn doc(extra: &[(&str, &str)]) -> LiturgyDocument {
        LiturgyDocument {
            meta: FrontMatter {
                extra: extra.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
                ..Default::default()
            },
            blocks: Vec::new(),
        }
    }

    #[test]
    fn a_psalm_without_sides_has_none() {
        assert_eq!(Sides::of(&doc(&[])), None);
        assert_eq!(Sides::of(&doc(&[("sides", "both")])), None);
    }

    #[test]
    fn the_right_side_starts_in_red_the_left_answers_in_green() {
        let s = Sides::of(&doc(&[("sides", "right")])).unwrap();
        assert_eq!(
            s.rubric(),
            "We will pray the Psalm antiphonally, with the right side (facing the front) praying the red verses, and the left side praying the green verses."
        );
        let plain = vec![vec![Span::plain("Hallelujah!")]];
        let bold = vec![vec![Span::bold("Give praise, you servants of the Lord;"), Span::plain(" *")]];
        assert_eq!((s.side_of(&plain), s.verse_color(&plain)), (Side::Right, "#c00000"));
        assert_eq!((s.side_of(&bold), s.verse_color(&bold)), (Side::Left, "#2e7d32"));
    }

    #[test]
    fn colours_are_chosen_by_name_and_the_left_side_can_start() {
        let s = Sides::of(&doc(&[("sides", "Left"), ("right_color", "Blue"), ("left_color", "nonsense")])).unwrap();
        assert_eq!((s.right, s.left), ("blue", "green"));
        assert!(s.rubric().contains("with the left side (facing the front) praying the green verses, and the right side praying the blue verses."));
        assert_eq!(s.verse_color(&[vec![Span::plain("x")]]), "#2e7d32");
    }
}
