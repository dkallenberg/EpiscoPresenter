//! Inline formatting: `**bold**`, `*italic*`, backslash escapes, and places
//! for names in a prayer: `{{sick:, especially N.|}}` (see [`crate::names`]).

use crate::document::{NamePlace, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marker {
    Bold,
    Italic,
}

impl Marker {
    fn literal(self) -> &'static str {
        match self {
            Marker::Bold => "**",
            Marker::Italic => "*",
        }
    }
}

#[derive(Debug)]
enum Tok {
    Text(String),
    Marker(Marker),
}

fn tokenize(src: &str) -> Vec<Tok> {
    let mut toks = Vec::new();
    let mut text = String::new();
    let mut chars = src.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.peek() {
                Some(&next) if next.is_ascii_punctuation() => {
                    text.push(next);
                    chars.next();
                }
                _ => text.push('\\'),
            },
            '*' => {
                if !text.is_empty() {
                    toks.push(Tok::Text(std::mem::take(&mut text)));
                }
                if chars.peek() == Some(&'*') {
                    chars.next();
                    toks.push(Tok::Marker(Marker::Bold));
                } else {
                    toks.push(Tok::Marker(Marker::Italic));
                }
            }
            _ => text.push(c),
        }
    }
    if !text.is_empty() {
        toks.push(Tok::Text(text));
    }
    toks
}

/// A piece of a line: text, or a place for names with its Prayer Book
/// wording (`without`, raw markup).
enum Piece<'a> {
    Text(&'a str),
    Place { place: NamePlace, without: &'a str },
}

/// A place's groups: `sick`, `presiding_bishop+bishop`.
fn groups_of(s: &str) -> Option<Vec<String>> {
    let groups: Vec<String> = s.split('+').map(str::to_string).collect();
    groups.iter().all(|g| !g.is_empty() && g.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')).then_some(groups)
}

/// Splits a line at its places for names, `{{groups:with names|without}}`.
/// Anything not written exactly so is text; `\{{` is a literal `{{`.
fn pieces(src: &str) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    let mut start = 0; // start of the text not yet pushed
    let mut i = 0;
    let bytes = src.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if src[i..].starts_with("{{") {
            if let Some(place) = place_at(&src[i + 2..]) {
                let (place, without, len) = place;
                if start < i {
                    out.push(Piece::Text(&src[start..i]));
                }
                out.push(Piece::Place { place, without });
                i += 2 + len;
                start = i;
                continue;
            }
        }
        i += src[i..].chars().next().map_or(1, char::len_utf8);
    }
    if start < src.len() {
        out.push(Piece::Text(&src[start..]));
    }
    out
}

/// The place written at the start of `s` (just after `{{`): the place, its
/// wording without names, and how many bytes it takes up to and with `}}`.
fn place_at(s: &str) -> Option<(NamePlace, &str, usize)> {
    let end = s.find("}}")?;
    let body = &s[..end];
    let (groups, rest) = body.split_once(':')?;
    let (with, without) = rest.split_once('|')?;
    let groups = groups_of(groups)?;
    Some((NamePlace { groups, with: with.to_string() }, without, end + 2))
}

/// Parses one line of inline markup into formatted spans. A place for names
/// becomes the spans of its Prayer Book wording, each marked with the place
/// (one empty span when it has none); formatting does not run across it.
pub fn parse_inline(src: &str) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    for piece in pieces(src) {
        match piece {
            Piece::Text(t) => {
                for span in parse_formatting(t) {
                    match spans.last_mut() {
                        Some(last) if last.place.is_none() && last.bold == span.bold && last.italic == span.italic => {
                            last.text.push_str(&span.text)
                        }
                        _ => spans.push(span),
                    }
                }
            }
            Piece::Place { place, without } => {
                let place = Box::new(place);
                let mut inner = parse_formatting(without);
                if inner.is_empty() {
                    inner.push(Span::plain(""));
                }
                spans.extend(inner.into_iter().map(|s| Span { place: Some(place.clone()), ..s }));
            }
        }
    }
    spans
}

/// Parses inline formatting (no places) into formatted spans.
///
/// Markers act as toggles. An opening marker with no matching closer later in
/// the line is kept as literal text, so stray asterisks never swallow the rest
/// of a line.
fn parse_formatting(src: &str) -> Vec<Span> {
    let toks = tokenize(src);
    let mut spans: Vec<Span> = Vec::new();
    let (mut bold, mut italic) = (false, false);

    let push = |spans: &mut Vec<Span>, text: &str, bold: bool, italic: bool| {
        if text.is_empty() {
            return;
        }
        match spans.last_mut() {
            Some(last) if last.bold == bold && last.italic == italic => last.text.push_str(text),
            _ => spans.push(Span { text: text.to_string(), bold, italic, place: None }),
        }
    };

    for (i, tok) in toks.iter().enumerate() {
        match tok {
            Tok::Text(t) => push(&mut spans, t, bold, italic),
            Tok::Marker(m) => {
                let open = match m {
                    Marker::Bold => &mut bold,
                    Marker::Italic => &mut italic,
                };
                if *open {
                    *open = false;
                } else if toks[i + 1..].iter().any(|t| matches!(t, Tok::Marker(n) if n == m)) {
                    *open = true;
                } else {
                    push(&mut spans, m.literal(), bold, italic);
                }
            }
        }
    }
    spans
}

/// Escapes characters that would otherwise be read as inline markup (a
/// `{` is escaped where it could start a place for names).
fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '*' || c == '\\' || (c == '{' && chars.peek().is_none_or(|&n| n == '{')) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Serialises spans back to inline markup, places for names included.
/// `parse_inline(&write_inline(x)) == x` for any spans produced by
/// [`parse_inline`].
pub fn write_inline(spans: &[Span]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < spans.len() {
        let place = spans[i].place.as_deref();
        let n = spans[i..].iter().take_while(|s| s.place.as_deref() == place).count();
        let run = &spans[i..i + n];
        match place {
            None => out.push_str(&write_formatting(run)),
            Some(p) => {
                out.push_str("{{");
                out.push_str(&p.groups.join("+"));
                out.push(':');
                out.push_str(&p.with);
                out.push('|');
                out.push_str(&write_formatting(run));
                out.push_str("}}");
            }
        }
        i += n;
    }
    out
}

/// Serialises formatted spans (no places) back to inline markup.
fn write_formatting(spans: &[Span]) -> String {
    // Emit formatting *transitions* rather than wrapping each span, so that
    // adjacent spans never produce ambiguous runs like `****`. Within one
    // transition the bold toggle always precedes the italic toggle, which is
    // exactly how the tokenizer splits `***` (`**` then `*`).
    let mut out = String::new();
    let (mut bold, mut italic) = (false, false);
    let toggle = |out: &mut String, bold: &mut bool, italic: &mut bool, want_b: bool, want_i: bool| {
        if *bold != want_b {
            out.push_str("**");
            *bold = want_b;
        }
        if *italic != want_i {
            out.push('*');
            *italic = want_i;
        }
    };
    for span in spans.iter().filter(|s| !s.text.is_empty()) {
        toggle(&mut out, &mut bold, &mut italic, span.bold, span.italic);
        out.push_str(&escape_text(&span.text));
    }
    toggle(&mut out, &mut bold, &mut italic, false, false);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text() {
        assert_eq!(parse_inline("The Lord be with you."), vec![Span::plain("The Lord be with you.")]);
    }

    #[test]
    fn bold_and_italic() {
        assert_eq!(
            parse_inline("Say **Amen** *softly*."),
            vec![Span::plain("Say "), Span::bold("Amen"), Span::plain(" "), Span::italic("softly"), Span::plain("."),]
        );
    }

    #[test]
    fn whole_line_bold() {
        assert_eq!(parse_inline("**And also with you.**"), vec![Span::bold("And also with you.")]);
    }

    #[test]
    fn unmatched_markers_are_literal() {
        assert_eq!(parse_inline("5 * 3 = 15"), vec![Span::plain("5 * 3 = 15")]);
        assert_eq!(parse_inline("**open"), vec![Span::plain("**open")]);
    }

    #[test]
    fn escapes() {
        assert_eq!(parse_inline(r"\*not italic\*"), vec![Span::plain("*not italic*")]);
        assert_eq!(parse_inline(r"C:\path"), vec![Span::plain(r"C:\path")]);
    }

    #[test]
    fn round_trips_mixed_formatting() {
        let spans = vec![
            Span::bold("a"),
            Span::italic("b"),
            Span { text: "c*d".into(), bold: true, italic: true, place: None },
            Span::plain(r"e\f"),
        ];
        assert_eq!(parse_inline(&write_inline(&spans)), spans);
    }

    #[test]
    fn round_trips_every_three_span_formatting_sequence() {
        let fmts = [(false, false), (true, false), (false, true), (true, true)];
        for a in fmts {
            for b in fmts {
                for c in fmts {
                    let mut spans: Vec<Span> = Vec::new();
                    for (i, (bold, italic)) in [a, b, c].into_iter().enumerate() {
                        let text = format!("t{i}*");
                        match spans.last_mut() {
                            Some(l) if l.bold == bold && l.italic == italic => l.text.push_str(&text),
                            _ => spans.push(Span { text, bold, italic, place: None }),
                        }
                    }
                    let written = write_inline(&spans);
                    assert_eq!(parse_inline(&written), spans, "via {written:?}");
                }
            }
        }
    }

    fn place(groups: &[&str], with: &str) -> Option<Box<NamePlace>> {
        Some(Box::new(NamePlace { groups: groups.iter().map(|g| g.to_string()).collect(), with: with.into() }))
    }

    #[test]
    fn places_for_names() {
        let spans = parse_inline("the departed {{departed:especially N.|[especially *N.*]}}. Pray.");
        let p = place(&["departed"], "especially N.");
        assert_eq!(
            spans,
            vec![
                Span::plain("the departed "),
                Span { place: p.clone(), ..Span::plain("[especially ") },
                Span { place: p.clone(), ..Span::italic("N.") },
                Span { place: p, ..Span::plain("]") },
                Span::plain(". Pray."),
            ]
        );
        assert_eq!(write_inline(&spans), "the departed {{departed:especially N.|[especially *N.*]}}. Pray.");
    }

    #[test]
    fn a_place_with_no_prayer_book_words() {
        let src = "deacons{{presiding_bishop+bishop+clergy:, especially N.|}};";
        let spans = parse_inline(src);
        assert_eq!(spans.len(), 3);
        assert_eq!(spans[1].text, "");
        assert_eq!(spans[1].place, place(&["presiding_bishop", "bishop", "clergy"], ", especially N."));
        assert_eq!(write_inline(&spans), src);
    }

    #[test]
    fn braces_that_are_not_a_place() {
        for src in ["{{not a place}}", "{{Sick:x|y}}", "a {{b", "{{sick:no bar}}"] {
            let spans = parse_inline(src);
            assert!(spans.iter().all(|s| s.place.is_none()), "{src}");
            assert_eq!(parse_inline(&write_inline(&spans)), spans, "{src}");
        }
        let literal = vec![Span::plain("{{sick:a|b}}")];
        assert_eq!(write_inline(&literal), r"\{{sick:a|b}}");
        assert_eq!(parse_inline(&write_inline(&literal)), literal);
    }
}
