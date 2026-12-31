//! The fonts the bulletin and script can be set in.
//!
//! Each comes with the app (`ui/fonts/<key>`, loaded by `ui/css/fonts.css`)
//! as whole TrueType files, which the Word files carry too, so the pages are
//! alike on every computer. Unless one is chosen the bulletin is in Garamond
//! as it always was: Word's own in the Word file, the app's EB Garamond where
//! the app draws it.
//!
//! The choice is the parish's ([`ParishInfo::font`]) unless a service has its
//! own ([`Service::font`]). The headers (the title on the cover, the section
//! headings and the back page's) are in the text's font unless they have one.

use serde::Serialize;

use crate::bulletin::ParishInfo;
use crate::service::Service;

/// The key for Garamond as it always was (a service's choice, where the
/// parish has another font).
pub const USUAL: &str = "garamond";

/// The key for headers in the text's font (a service's choice, where the
/// parish's have their own).
pub const SAME: &str = "same";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Serif,
    Sans,
}

/// One of the app's fonts.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Font {
    /// What it is called in the files, and its folder in `ui/fonts`.
    pub key: &'static str,
    /// Its name, as in the font files and in Word.
    pub family: &'static str,
    pub kind: Kind,
    /// How much room a line of the Psalter takes, EB Garamond's being 1.
    pub width: f32,
    /// A well-known font it is like, or what it is good for.
    pub note: &'static str,
    /// One to try first.
    pub suggested: bool,
}

/// The four styles of a font: the end of its file's name, and the element
/// for it in Word's font table.
pub const STYLES: [(&str, &str); 4] =
    [("Regular", "embedRegular"), ("Bold", "embedBold"), ("Italic", "embedItalic"), ("BoldItalic", "embedBoldItalic")];

impl Font {
    /// The file of one of its styles, within `ui`.
    pub fn file(&self, style: &str) -> String {
        format!("fonts/{}/{}-{style}.ttf", self.key, self.family.replace(' ', ""))
    }

    /// The columns for speakers and verse numbers are this much wider than
    /// for Garamond.
    pub fn columns(&self) -> f32 {
        self.width.max(1.0)
    }

    fn css(&self) -> String {
        let like = match self.kind {
            Kind::Serif => "Georgia,serif",
            Kind::Sans => "Arial,sans-serif",
        };
        format!("'{}',{like}", self.family)
    }
}

const fn serif(key: &'static str, family: &'static str, width: f32, note: &'static str) -> Font {
    Font { key, family, kind: Kind::Serif, width, note, suggested: false }
}

const fn sans(key: &'static str, family: &'static str, width: f32, note: &'static str) -> Font {
    Font { key, family, kind: Kind::Sans, width, note, suggested: false }
}

const fn suggested(font: Font) -> Font {
    Font { suggested: true, ..font }
}

/// The fonts to choose from, each kind from the narrowest.
pub static FONTS: [Font; 25] = [
    suggested(serif("eb-garamond", "EB Garamond", 1.0, "")),
    serif("cormorant-garamond", "Cormorant Garamond", 1.01, "Light and small; good for headers"),
    suggested(serif("crimson-pro", "Crimson Pro", 1.04, "")),
    serif("tinos", "Tinos", 1.05, "Like Times New Roman"),
    suggested(serif("gentium-plus", "Gentium Plus", 1.07, "")),
    serif("alegreya", "Alegreya", 1.07, ""),
    serif("newsreader", "Newsreader", 1.11, ""),
    serif("vollkorn", "Vollkorn", 1.13, ""),
    serif("spectral", "Spectral", 1.15, ""),
    serif("gelasio", "Gelasio", 1.16, "Like Georgia"),
    serif("lora", "Lora", 1.21, ""),
    serif("libre-baskerville", "Libre Baskerville", 1.34, "Large"),
    sans("alegreya-sans", "Alegreya Sans", 1.01, ""),
    sans("carlito", "Carlito", 1.08, "Like Calibri"),
    sans("cabin", "Cabin", 1.09, "Like Gill Sans"),
    suggested(sans("source-sans-3", "Source Sans 3", 1.09, "")),
    sans("pt-sans", "PT Sans", 1.12, ""),
    sans("lato", "Lato", 1.13, ""),
    suggested(sans("atkinson-hyperlegible-next", "Atkinson Hyperlegible Next", 1.15, "Made for low vision")),
    sans("arimo", "Arimo", 1.16, "Like Arial"),
    sans("nunito-sans", "Nunito Sans", 1.17, ""),
    sans("fira-sans", "Fira Sans", 1.2, ""),
    sans("libre-franklin", "Libre Franklin", 1.2, "Like Franklin Gothic"),
    sans("open-sans", "Open Sans", 1.24, ""),
    sans("opendyslexic", "OpenDyslexic", 1.42, "Made for dyslexia"),
];

/// The font called `key`; none for Garamond as it always was, or one this
/// version of the app does not have.
pub fn find(key: &str) -> Option<&'static Font> {
    FONTS.iter().find(|f| f.key == key.trim())
}

/// The fonts of a document.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Fonts {
    /// `None`: Garamond as it always was.
    pub text: Option<&'static Font>,
    /// The headers' (`None`: the text's).
    pub heads: Option<&'static Font>,
}

impl Fonts {
    /// The parish's, but for what the service has of its own.
    pub fn of(service: Option<&Service>, parish: &ParishInfo) -> Fonts {
        let pick = |own: Option<&String>, usual: &Option<String>| own.or(usual.as_ref()).and_then(|k| find(k));
        let text = pick(service.and_then(|s| s.font.as_ref()), &parish.font);
        let heads = pick(service.and_then(|s| s.header_font.as_ref()), &parish.header_font);
        Fonts { text, heads: heads.filter(|h| Some(*h) != text) }
    }

    /// Those chosen, each once.
    pub fn chosen(&self) -> impl Iterator<Item = &'static Font> {
        self.text.into_iter().chain(self.heads)
    }

    /// The headers' font as drawn (`None`: Garamond).
    pub fn for_heads(&self) -> Option<&'static Font> {
        self.heads.or(self.text)
    }

    /// For the document's element in the previews: the fonts as CSS
    /// variables (bulletin.css), and their names, to load before measuring
    /// (docfonts.js). Nothing when none is chosen.
    pub fn attributes(&self) -> String {
        let names: Vec<&str> = self.chosen().map(|f| f.family).collect();
        if names.is_empty() {
            return String::new();
        }
        let mut css = String::new();
        if let Some(f) = self.text {
            css.push_str(&format!("--text-font:{};--columns:{};", f.css(), f.columns()));
        }
        if let Some(f) = self.heads {
            css.push_str(&format!("--head-font:{};", f.css()));
        }
        format!(" data-fonts=\"{}\" style=\"{css}\"", names.join("|"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn every_font_is_there_with_its_licence() {
        let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui");
        let css = std::fs::read_to_string(ui.join("css/fonts.css")).unwrap();
        for f in &FONTS {
            for (style, _) in STYLES {
                let file = f.file(style);
                assert!(std::fs::read(ui.join(&file)).unwrap().starts_with(&[0, 1, 0, 0]), "{file}: TrueType");
                assert!(css.contains(&format!("font-family: \"{}\";", f.family)) && css.contains(&file), "{file}");
            }
            let licence = |name| ui.join(format!("fonts/{}/{name}.txt", f.key)).is_file();
            assert!(licence("OFL") || licence("LICENSE"), "{}", f.key);
        }
        assert_eq!(FONTS.iter().filter(|f| f.kind == Kind::Serif).count(), 12);
    }

    #[test]
    fn a_service_may_have_its_own() {
        let mut parish = ParishInfo::default();
        let mut s = Service::default();
        assert_eq!(Fonts::of(Some(&s), &parish), Fonts::default());
        assert_eq!(Fonts::default().attributes(), "");
        parish.font = Some("lora".into());
        parish.header_font = Some("cabin".into());
        let keys = |s: &Service| {
            let f = Fonts::of(Some(s), &parish);
            (f.text.map(|f| f.key), f.heads.map(|f| f.key))
        };
        assert_eq!(keys(&s), (Some("lora"), Some("cabin")));
        s.font = Some(USUAL.into());
        assert_eq!(keys(&s), (None, Some("cabin")));
        s.header_font = Some(SAME.into());
        assert_eq!(keys(&s), (None, None));
        // Headers in the text's own font; a font from a later version.
        s.font = Some("cabin".into());
        s.header_font = None;
        assert_eq!(keys(&s), (Some("cabin"), None));
        s.font = Some("not-yet-made".into());
        assert_eq!(keys(&s), (None, Some("cabin")));
    }
}
