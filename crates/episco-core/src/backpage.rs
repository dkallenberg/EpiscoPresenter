//! The bulletin's back page from a Word file: the parish lays it out in
//! Word (announcements, a calendar, a map), and the bulletin takes it as
//! its last page in place of the welcome and contact details made from the
//! parish details.
//!
//! [`BackPage::read`] takes the file's text, tables and pictures, its own
//! styles (renamed, so they keep their look beside the bulletin's), its
//! lists and its theme's fonts, for [`crate::docx`] to put after a page
//! break. [`preview_html`] draws it, near enough, for the preview.
//!
//! A `.docx` is read as text: the few elements needed are found by name,
//! which the files Word writes allow.

use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};

/// The prefix of the back page's style names and relationship ids.
const PREFIX: &str = "Bk";

const REL_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// A relationship of the bulletin's document to a part from the back page.
#[derive(Debug, Clone, PartialEq)]
pub struct Rel {
    pub id: String,
    pub kind: String,
    /// As written in the relationship (escaped).
    pub target: String,
    pub external: bool,
}

/// The back page, ready to go into the bulletin's Word file.
#[derive(Debug, Clone, Default)]
pub struct BackPage {
    /// Its paragraphs and tables (`<w:p>`, `<w:tbl>`…), for inside `<w:body>`.
    pub body: String,
    /// Its styles (`<w:style>`…), for inside `<w:styles>`.
    pub styles: String,
    /// Namespace prefixes its body uses, with their URIs.
    pub namespaces: Vec<(String, String)>,
    /// Prefixes Word may ignore (`mc:Ignorable`).
    pub ignorable: Vec<String>,
    /// The same for its styles (Word's newer settings, `w14:`…, are in them).
    pub style_namespaces: Vec<(String, String)>,
    pub style_ignorable: Vec<String>,
    /// The settings of its last section (`<w:sectPr>`, at the end of the
    /// body): its margins and columns. Those of any section before it are in
    /// the body, as Word has them.
    pub last_section: Option<String>,
    /// Relationships of the document to the parts below (pictures, links).
    pub rels: Vec<Rel>,
    /// Parts to add, by their path in the package (`word/media/…`).
    pub parts: Vec<(String, Vec<u8>)>,
    /// Content types by extension (`png` → `image/png`).
    pub defaults: Vec<(String, String)>,
    /// Content types by part (`/word/numbering.xml` → …).
    pub overrides: Vec<(String, String)>,
}

// ---------------------------------------------------------------------------
// Reading XML as text
// ---------------------------------------------------------------------------

/// Where the next `<name` tag (not a longer name) starts at or after `from`.
fn find_tag(xml: &str, from: usize, name: &str) -> Option<usize> {
    let pat = format!("<{name}");
    let mut at = from;
    while let Some(i) = xml.get(at..)?.find(&pat) {
        let start = at + i;
        let next = xml.as_bytes().get(start + pat.len()).copied();
        if matches!(next, Some(b' ' | b'>' | b'/' | b'\t' | b'\n' | b'\r')) {
            return Some(start);
        }
        at = start + pat.len();
    }
    None
}

/// The end of the opening tag that starts at `start` (after its `>`), and
/// whether it closes itself.
fn open_end(xml: &str, start: usize) -> (usize, bool) {
    // Attribute values may hold `>`: skip over quoted text.
    let b = xml.as_bytes();
    let mut i = start;
    let mut quote = None;
    while i < b.len() {
        match (quote, b[i]) {
            (None, q @ (b'"' | b'\'')) => quote = Some(q),
            (Some(q), c) if c == q => quote = None,
            (None, b'>') => return (i + 1, i > 0 && b[i - 1] == b'/'),
            _ => {}
        }
        i += 1;
    }
    (b.len(), true)
}

/// The end of the element `name` that starts at `start` (after its close).
fn element_end(xml: &str, start: usize, name: &str) -> usize {
    let (after, closed) = open_end(xml, start);
    if closed {
        return after;
    }
    let close = format!("</{name}>");
    let mut depth = 1;
    let mut at = after;
    loop {
        let next_open = find_tag(xml, at, name);
        let Some(next_close) = xml[at..].find(&close).map(|i| at + i) else {
            return xml.len();
        };
        match next_open {
            Some(o) if o < next_close => {
                let (e, self_closed) = open_end(xml, o);
                if !self_closed {
                    depth += 1;
                }
                at = e;
            }
            _ => {
                depth -= 1;
                at = next_close + close.len();
                if depth == 0 {
                    return at;
                }
            }
        }
    }
}

/// Each element `name` in `xml` (not inside another of the same name), as
/// its range.
fn elements(xml: &str, name: &str) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(s) = find_tag(xml, at, name) {
        let e = element_end(xml, s, name);
        out.push(s..e);
        at = e;
    }
    out
}

/// The element's content (between its tags), or "" if it closes itself.
fn inner<'a>(xml: &'a str, name: &str) -> &'a str {
    let (after, closed) = open_end(xml, 0);
    if closed {
        return "";
    }
    xml[after..].strip_suffix(&format!("</{name}>")).unwrap_or(&xml[after..])
}

/// The first element `name` in `xml`.
fn first<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let s = find_tag(xml, 0, name)?;
    Some(&xml[s..element_end(xml, s, name)])
}

/// An attribute of the opening tag at the start of `xml` (unescaped).
fn attr(xml: &str, name: &str) -> Option<String> {
    let tag = &xml[..open_end(xml, 0).0];
    for q in ['"', '\''] {
        let pat = format!(" {name}={q}");
        let pat2 = format!("\n{name}={q}");
        let pat3 = format!("\t{name}={q}");
        if let Some(i) = tag.find(&pat).or_else(|| tag.find(&pat2)).or_else(|| tag.find(&pat3)) {
            let rest = &tag[i + pat.len()..];
            let end = rest.find(q)?;
            return Some(unescape(&rest[..end]));
        }
    }
    None
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// `xml` without any element `name`.
fn strip(xml: &str, name: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut at = 0;
    while let Some(s) = find_tag(xml, at, name) {
        out.push_str(&xml[at..s]);
        at = element_end(xml, s, name);
    }
    out.push_str(&xml[at..]);
    out
}

/// Sets the `w:val` of every element `name` (`w:pStyle`…) through `map`.
fn rename_vals(xml: &str, names: &[&str], map: &HashMap<String, String>) -> String {
    let mut out = xml.to_string();
    for name in names {
        let mut next = String::with_capacity(out.len());
        let mut at = 0;
        while let Some(s) = find_tag(&out, at, name) {
            let (e, _) = open_end(&out, s);
            next.push_str(&out[at..s]);
            let tag = &out[s..e];
            match attr(tag, "w:val").and_then(|v| map.get(&v)) {
                Some(new) => {
                    let old = attr(tag, "w:val").unwrap_or_default();
                    next.push_str(&replace_attr(tag, "w:val", &old, new));
                }
                None => next.push_str(tag),
            }
            at = e;
        }
        next.push_str(&out[at..]);
        out = next;
    }
    out
}

/// The tag with `name="old"` made `name="new"`.
fn replace_attr(tag: &str, name: &str, old: &str, new: &str) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('"', "&quot;");
    for q in ['"', '\''] {
        let from = format!("{name}={q}{}{q}", if q == '"' { esc(old) } else { old.to_string() });
        if tag.contains(&from) {
            return tag.replacen(&from, &format!("{name}=\"{}\"", esc(new)), 1);
        }
    }
    tag.to_string()
}

// ---------------------------------------------------------------------------
// The package
// ---------------------------------------------------------------------------

struct Package {
    files: HashMap<String, Vec<u8>>,
}

impl Package {
    fn open(bytes: &[u8]) -> Result<Package, String> {
        let not_word = || "it isn't a Word document (.docx)".to_string();
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| not_word())?;
        let mut files = HashMap::new();
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
            if f.is_dir() {
                continue;
            }
            let mut b = Vec::new();
            f.read_to_end(&mut b).map_err(|e| e.to_string())?;
            files.insert(f.name().trim_start_matches('/').to_string(), b);
        }
        Ok(Package { files })
    }

    fn text(&self, name: &str) -> Option<String> {
        self.files.get(name).map(|b| String::from_utf8_lossy(b).into_owned())
    }

    /// The main document's path (`word/document.xml`).
    fn main(&self) -> Result<String, String> {
        let rels = self.text("_rels/.rels").unwrap_or_default();
        let path = elements(&rels, "Relationship")
            .into_iter()
            .map(|r| &rels[r])
            .find(|r| attr(r, "Type").is_some_and(|t| t.ends_with("/officeDocument")))
            .and_then(|r| attr(r, "Target"))
            .map(|t| t.trim_start_matches('/').to_string())
            .unwrap_or_else(|| "word/document.xml".into());
        if !self.files.contains_key(&path) {
            return Err("it isn't a Word document (.docx)".into());
        }
        Ok(path)
    }

    /// The relationships of the part `path`: id → (type, target path or
    /// URL as written, external).
    fn rels(&self, path: &str) -> HashMap<String, (String, String, bool)> {
        let (dir, file) = split(path);
        let rels = self.text(&join(dir, &format!("_rels/{file}.rels"))).unwrap_or_default();
        elements(&rels, "Relationship")
            .into_iter()
            .filter_map(|r| {
                let r = &rels[r];
                let external = attr(r, "TargetMode").is_some_and(|m| m.eq_ignore_ascii_case("external"));
                Some((attr(r, "Id")?, (attr(r, "Type")?, attr(r, "Target")?, external)))
            })
            .collect()
    }

    /// The content type of a part by its path.
    fn content_type(&self, path: &str) -> Option<String> {
        let ct = self.text("[Content_Types].xml")?;
        let part = format!("/{path}");
        for r in elements(&ct, "Override") {
            let o = &ct[r];
            if attr(o, "PartName").is_some_and(|p| p.eq_ignore_ascii_case(&part)) {
                return attr(o, "ContentType");
            }
        }
        let ext = path.rsplit('.').next()?.to_ascii_lowercase();
        for r in elements(&ct, "Default") {
            let d = &ct[r];
            if attr(d, "Extension").is_some_and(|e| e.eq_ignore_ascii_case(&ext)) {
                return attr(d, "ContentType");
            }
        }
        None
    }

    /// The part a relationship of `of` with `type` ending in `kind` points at.
    fn related(&self, of: &str, kind: &str) -> Option<String> {
        let (dir, _) = split(of);
        self.rels(of)
            .into_values()
            .find(|(t, _, ext)| !ext && t.ends_with(kind))
            .map(|(_, target, _)| join(dir, &target))
    }
}

/// A path's folder and file name.
fn split(path: &str) -> (&str, &str) {
    match path.rfind('/') {
        Some(i) => (&path[..i], &path[i + 1..]),
        None => ("", path),
    }
}

/// `target` (relative, or from the package's root with `/`) seen from `dir`.
fn join(dir: &str, target: &str) -> String {
    let mut parts: Vec<&str> =
        if target.starts_with('/') { Vec::new() } else { dir.split('/').filter(|p| !p.is_empty()).collect() };
    for p in target.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

/// The style ids defined in a styles part, with the default paragraph style's.
struct Styles {
    /// Each `<w:style>` element.
    list: Vec<String>,
    /// Source id → the bulletin's.
    renamed: HashMap<String, String>,
    /// The default paragraph style's new id.
    paragraph_default: Option<String>,
    /// The file's own defaults for text and paragraphs.
    run_defaults: String,
    para_defaults: String,
}

fn read_styles(xml: &str) -> Styles {
    let mut list = Vec::new();
    let mut renamed = HashMap::new();
    let mut paragraph_default = None;
    for r in elements(xml, "w:style") {
        let s = &xml[r];
        let Some(id) = attr(s, "w:styleId") else { continue };
        let new = format!("{PREFIX}{}", id.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>());
        if attr(s, "w:type").as_deref() == Some("paragraph")
            && attr(s, "w:default").is_some_and(|d| d == "1" || d == "true")
        {
            paragraph_default = Some(new.clone());
        }
        renamed.insert(id, new);
        list.push(s.to_string());
    }
    let defaults = first(xml, "w:docDefaults").unwrap_or("");
    let run_defaults = first(defaults, "w:rPrDefault")
        .and_then(|d| first(inner(d, "w:rPrDefault"), "w:rPr"))
        .map(|r| inner(r, "w:rPr").to_string())
        .unwrap_or_default();
    let para_defaults = first(defaults, "w:pPrDefault")
        .and_then(|d| first(inner(d, "w:pPrDefault"), "w:pPr"))
        .map(|p| inner(p, "w:pPr").to_string())
        .unwrap_or_default();
    Styles { list, renamed, paragraph_default, run_defaults, para_defaults }
}

/// Elements whose `w:val` names a style.
const STYLE_REFS: [&str; 8] =
    ["w:pStyle", "w:rStyle", "w:tblStyle", "w:basedOn", "w:next", "w:link", "w:numStyleLink", "w:styleLink"];

impl Styles {
    /// The styles for the bulletin: renamed, none the default, those at the
    /// root of their family based on the file's own defaults.
    fn for_bulletin(&self) -> String {
        let defaults_id = format!("{PREFIX}Defaults");
        let mut out = format!(
            "<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"{defaults_id}\"><w:name w:val=\"Back page defaults\"/>\
<w:semiHidden/><w:pPr>{}</w:pPr><w:rPr>{}</w:rPr></w:style>",
            self.para_defaults, self.run_defaults
        );
        for s in &self.list {
            let mut s = rename_vals(s, &STYLE_REFS, &self.renamed);
            let (end, _) = open_end(&s, 0);
            let mut tag = s[..end].to_string();
            let id = attr(&tag, "w:styleId").unwrap_or_default();
            if let Some(new) = self.renamed.get(&id) {
                tag = replace_attr(&tag, "w:styleId", &id, new);
            }
            for d in ["1", "true"] {
                tag = tag.replace(&format!(" w:default=\"{d}\""), "");
            }
            s.replace_range(..end, &tag);
            // Its name too, so Word does not take it for the bulletin's own.
            if let Some(n) = find_tag(&s, 0, "w:name") {
                let (e, _) = open_end(&s, n);
                let name = attr(&s[n..e], "w:val").unwrap_or_default();
                s.replace_range(
                    n..e,
                    &format!("<w:name w:val=\"{} (back page)\"/>", name.replace('&', "&amp;").replace('"', "&quot;")),
                );
            }
            let paragraph = attr(&s, "w:type").as_deref() == Some("paragraph");
            if paragraph && find_tag(&s, 0, "w:basedOn").is_none() {
                // After its name (and aliases), as Word orders them.
                let after = ["w:aliases", "w:name"]
                    .iter()
                    .find_map(|t| find_tag(&s, 0, t).map(|i| element_end(&s, i, t)))
                    .unwrap_or_else(|| open_end(&s, 0).0);
                s.insert_str(after, &format!("<w:basedOn w:val=\"{defaults_id}\"/>"));
            }
            out.push_str(&s);
        }
        out
    }
}

/// Each paragraph without a style given the file's default paragraph style.
fn default_paragraph_style(body: &str, id: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut at = 0;
    let style = format!("<w:pStyle w:val=\"{id}\"/>");
    while let Some(s) = find_tag(body, at, "w:p") {
        let (after, closed) = open_end(body, s);
        out.push_str(&body[at..s]);
        if closed {
            // An empty paragraph.
            let tag = body[s..after].trim_end_matches("/>").trim_end();
            out.push_str(&format!("{tag}><w:pPr>{style}</w:pPr></w:p>"));
            at = after;
            continue;
        }
        // (Any space after the tag kept, before what goes in.)
        let rest = &body[after..];
        let space = rest.len() - rest.trim_start().len();
        let after = after + space;
        out.push_str(&body[s..after]);
        at = after;
        let rest = &body[after..];
        if rest.starts_with("<w:pPr") {
            let end = element_end(rest, 0, "w:pPr");
            let ppr = &rest[..end];
            if find_tag(ppr, 0, "w:pStyle").is_some() {
                continue;
            }
            let (pe, pclosed) = open_end(ppr, 0);
            if pclosed {
                out.push_str(&format!("<w:pPr>{style}</w:pPr>"));
            } else {
                out.push_str(&ppr[..pe]);
                out.push_str(&style);
                out.push_str(&ppr[pe..]);
            }
            at = after + end;
        } else {
            out.push_str(&format!("<w:pPr>{style}</w:pPr>"));
        }
    }
    out.push_str(&body[at..]);
    out
}

/// The body's content, with its sections' settings (columns, margins) but
/// without what refers to parts not taken (notes, comments).
fn body_of(document: &str) -> Result<String, String> {
    let s = find_tag(document, 0, "w:body").ok_or("it has no text")?;
    let body = inner(&document[s..element_end(document, s, "w:body")], "w:body");
    let mut body = body.to_string();
    for name in
        ["w:footnoteReference", "w:endnoteReference", "w:commentRangeStart", "w:commentRangeEnd", "w:commentReference"]
    {
        body = strip(&body, name);
    }
    Ok(body)
}

/// The namespace declarations of the root element of `xml`.
fn namespaces(xml: &str, root: &str) -> (Vec<(String, String)>, Vec<String>) {
    let Some(start) = find_tag(xml, 0, root) else {
        return (Vec::new(), Vec::new());
    };
    let tag = &xml[start..open_end(xml, start).0];
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = tag[at..].find("xmlns:") {
        let s = at + i + 6;
        let Some(eq) = tag[s..].find('=') else { break };
        let prefix = tag[s..s + eq].to_string();
        let q = tag.as_bytes().get(s + eq + 1).copied().unwrap_or(b'"') as char;
        let vs = s + eq + 2;
        let Some(ve) = tag[vs..].find(q) else { break };
        out.push((prefix, tag[vs..vs + ve].to_string()));
        at = vs + ve;
    }
    let ignorable =
        attr(tag, "mc:Ignorable").map(|v| v.split_whitespace().map(str::to_string).collect()).unwrap_or_default();
    (out, ignorable)
}

/// The prefix for relationships' namespace in `ns` (usually `r`).
fn rel_prefix(ns: &[(String, String)]) -> String {
    ns.iter().find(|(_, u)| u == REL_NS).map(|(p, _)| p.clone()).unwrap_or_else(|| "r".into())
}

/// Each relationship id the body refers to (`r:embed="rId5"`…), in order.
fn rel_ids(body: &str, prefix: &str) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    let pat = format!("{prefix}:");
    let b = body.as_bytes();
    let mut at = 0;
    while let Some(i) = body[at..].find(&pat) {
        let s = at + i;
        at = s + pat.len();
        // An attribute: after a space, a name, then ="…".
        if s == 0 || !matches!(b[s - 1], b' ' | b'\n' | b'\t' | b'\r') {
            continue;
        }
        let mut j = at;
        while j < b.len() && b[j].is_ascii_alphanumeric() {
            j += 1;
        }
        if j + 1 >= b.len() || b[j] != b'=' || !matches!(b[j + 1], b'"' | b'\'') {
            continue;
        }
        let q = b[j + 1];
        let vs = j + 2;
        let Some(ve) = body[vs..].find(q as char) else { continue };
        out.push((vs, vs + ve, body[vs..vs + ve].to_string()));
        at = vs + ve;
    }
    out
}

impl BackPage {
    /// Reads a Word file (`.docx`) as a back page.
    pub fn read(bytes: &[u8]) -> Result<BackPage, String> {
        let pkg = Package::open(bytes)?;
        let main = pkg.main()?;
        let (dir, _) = split(&main);
        let document = pkg.text(&main).unwrap_or_default();
        let (ns, ignorable) = namespaces(&document, "w:document");
        let mut body = body_of(&document)?;
        let mut out = BackPage { namespaces: ns.clone(), ignorable, ..Default::default() };

        // Its styles, renamed.
        let styles_xml = pkg.related(&main, "/styles").and_then(|p| pkg.text(&p));
        if let Some(x) = &styles_xml {
            (out.style_namespaces, out.style_ignorable) = namespaces(x, "w:styles");
        }
        let styles = styles_xml.map(|x| read_styles(&x));
        if let Some(st) = &styles {
            body = rename_vals(&body, &STYLE_REFS, &st.renamed);
            out.styles = st.for_bulletin();
            let id = st.paragraph_default.clone().unwrap_or_else(|| format!("{PREFIX}Defaults"));
            body = default_paragraph_style(&body, &id);
        }

        // The parts it refers to: pictures, links and anything else.
        let rels = pkg.rels(&main);
        let prefix = rel_prefix(&ns);
        let mut new_ids: HashMap<String, String> = HashMap::new();
        let mut copied: HashSet<String> = HashSet::new();
        for (_, _, id) in rel_ids(&body, &prefix) {
            if new_ids.contains_key(&id) {
                continue;
            }
            let Some((kind, target, external)) = rels.get(&id) else { continue };
            let n = new_ids.len() + 1;
            let new_id = format!("rId{PREFIX}{n}");
            if *external {
                out.rels.push(Rel {
                    id: new_id.clone(),
                    kind: kind.clone(),
                    target: target.replace('&', "&amp;"),
                    external: true,
                });
                new_ids.insert(id, new_id);
                continue;
            }
            let Some(new_path) = copy_part(&pkg, &join(dir, target), &mut out, &mut copied) else { continue };
            let new_target = new_path.strip_prefix("word/").unwrap_or(&new_path).to_string();
            out.rels.push(Rel { id: new_id.clone(), kind: kind.clone(), target: new_target, external: false });
            new_ids.insert(id, new_id);
        }
        // The ids written anew, from the end so the places stay true.
        for (s, e, id) in rel_ids(&body, &prefix).into_iter().rev() {
            if let Some(new) = new_ids.get(&id) {
                body.replace_range(s..e, new);
            }
        }

        // Lists, with their styles renamed too.
        if let Some(path) = pkg.related(&main, "/numbering") {
            if let Some(x) = pkg.text(&path) {
                let x = match &styles {
                    Some(st) => rename_vals(&x, &STYLE_REFS, &st.renamed),
                    None => x,
                };
                out.parts.push(("word/numbering.xml".into(), x.into_bytes()));
                // Its pictures (picture bullets), apart from the bulletin's.
                copy_rels(&pkg, &path, "word/_rels/numbering.xml.rels", &mut out, &mut copied);
                out.rels.push(Rel {
                    id: format!("rId{PREFIX}Numbering"),
                    kind: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering".into(),
                    target: "numbering.xml".into(),
                    external: false,
                });
                out.overrides.push((
                    "/word/numbering.xml".into(),
                    "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml".into(),
                ));
            }
        }
        // Its theme, for the fonts its styles name by the theme ("Body").
        if let Some(path) = pkg.related(&main, "/theme") {
            if let Some(b) = pkg.files.get(&path) {
                out.parts.push(("word/theme/theme1.xml".into(), b.clone()));
                copy_rels(&pkg, &path, "word/theme/_rels/theme1.xml.rels", &mut out, &mut copied);
                out.rels.push(Rel {
                    id: format!("rId{PREFIX}Theme"),
                    kind: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme".into(),
                    target: "theme/theme1.xml".into(),
                    external: false,
                });
                out.overrides.push((
                    "/word/theme/theme1.xml".into(),
                    "application/vnd.openxmlformats-officedocument.theme+xml".into(),
                ));
            }
        }

        // Its drawings' ids, apart from the bulletin's own.
        let body = renumber_drawings(&body);
        // Its sections: the first starts a new page (the back page), the
        // last's settings apart, to end the bulletin's body.
        let body = first_section_on_a_new_page(&body);
        let (body, last) = split_last_section(&body);
        out.body = body;
        out.last_section = last;
        Ok(out)
    }
}

/// Where a part of the Word file goes in the bulletin's: under `word/bk/`,
/// its place below `word/` kept, so the parts it refers to by relative
/// paths (a chart's workbook) are where it looks for them.
fn mirror(path: &str) -> Option<String> {
    path.strip_prefix("word/").filter(|p| !p.is_empty()).map(|p| format!("word/bk/{p}"))
}

/// Adds part `src` (and the parts it refers to) to the back page, with its
/// content type. Returns its new path.
fn copy_part(pkg: &Package, src: &str, out: &mut BackPage, copied: &mut HashSet<String>) -> Option<String> {
    let new = mirror(src)?;
    let bytes = pkg.files.get(src)?;
    if !copied.insert(src.to_string()) {
        return Some(new);
    }
    out.parts.push((new.clone(), bytes.clone()));
    if let Some(ct) = pkg.content_type(src) {
        let ext = src.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        // By its extension, if the file says so for all of them.
        let by_ext =
            pkg.text("[Content_Types].xml").is_some_and(|t| {
                elements(&t, "Default")
                    .into_iter()
                    .any(|r| attr(&t[r], "Extension").is_some_and(|e| e.eq_ignore_ascii_case(&ext)))
            }) && !pkg.text("[Content_Types].xml").is_some_and(|t| t.contains(&format!("PartName=\"/{src}\"")));
        if by_ext {
            if !out.defaults.iter().any(|(e, _)| *e == ext) {
                out.defaults.push((ext, ct));
            }
        } else {
            out.overrides.push((format!("/{new}"), ct));
        }
    }
    // Its own relationships, as they are (the paths below it are kept).
    let (dir, file) = split(src);
    let rels_src = join(dir, &format!("_rels/{file}.rels"));
    if let (Some(rels), Some(rels_new)) = (pkg.files.get(&rels_src), mirror(&rels_src)) {
        out.parts.push((rels_new, rels.clone()));
        for (_, target, external) in pkg.rels(src).into_values() {
            if !external {
                copy_part(pkg, &join(dir, &target), out, copied);
            }
        }
    }
    Some(new)
}

/// Writes the relationships of a part put at its usual place (lists, the
/// theme) as `rels_path`, the parts they name copied under `word/bk/`.
fn copy_rels(pkg: &Package, src: &str, rels_path: &str, out: &mut BackPage, copied: &mut HashSet<String>) {
    let rels = pkg.rels(src);
    if rels.is_empty() {
        return;
    }
    let (dir, _) = split(src);
    let mut x = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );
    for (id, (kind, target, external)) in rels {
        let (target, mode) = if external {
            (target, " TargetMode=\"External\"")
        } else {
            match copy_part(pkg, &join(dir, &target), out, copied) {
                Some(new) => (format!("/{new}"), ""),
                None => continue,
            }
        };
        let esc = |s: &str| s.replace('&', "&amp;").replace('"', "&quot;");
        x.push_str(&format!(
            "<Relationship Id=\"{}\" Type=\"{}\" Target=\"{}\"{mode}/>",
            esc(&id),
            esc(&kind),
            esc(&target)
        ));
    }
    x.push_str("</Relationships>");
    out.parts.push((rels_path.to_string(), x.into_bytes()));
}

/// The body without the settings of its last section (the `<w:sectPr>`
/// after its last paragraph), and those settings.
fn split_last_section(body: &str) -> (String, Option<String>) {
    let mut at = 0;
    let mut last = None;
    // The last section's settings are the body's own: not in a paragraph.
    while let Some(s) = ["w:p", "w:tbl", "w:sdt", "w:sectPr"]
        .iter()
        .filter_map(|n| find_tag(body, at, n).map(|i| (i, *n)))
        .min_by_key(|(i, _)| *i)
    {
        let e = element_end(body, s.0, s.1);
        if s.1 == "w:sectPr" {
            last = Some(s.0..e);
        }
        at = e;
    }
    match last {
        Some(r) => (format!("{}{}", &body[..r.start], &body[r.end..]), Some(body[r].to_string())),
        None => (body.to_string(), None),
    }
}

/// The body with its first section starting a new page (not carrying on
/// from the bulletin's last), whatever it was set to.
fn first_section_on_a_new_page(body: &str) -> String {
    let Some(s) = find_tag(body, 0, "w:sectPr") else { return body.to_string() };
    let e = element_end(body, s, "w:sectPr");
    format!("{}{}{}", &body[..s], strip(&body[s..e], "w:type"), &body[e..])
}

impl BackPage {
    /// The body and its last section's settings for pages of `pg_size`
    /// (a `<w:pgSz/>`): the bulletin's pages, whatever size the file's were.
    pub fn for_page(&self, pg_size: &str) -> (String, Option<String>) {
        let fit = |x: &str| {
            let mut out = String::with_capacity(x.len());
            let mut at = 0;
            while let Some(s) = find_tag(x, at, "w:pgSz") {
                out.push_str(&x[at..s]);
                out.push_str(pg_size);
                at = element_end(x, s, "w:pgSz");
            }
            out.push_str(&x[at..]);
            out
        };
        (fit(&self.body), self.last_section.as_deref().map(fit))
    }
}

/// The ids of drawings (`<wp:docPr id="1"`), made apart from the bulletin's.
fn renumber_drawings(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut at = 0;
    while let Some(s) = find_tag(body, at, "wp:docPr") {
        let (e, _) = open_end(body, s);
        out.push_str(&body[at..s]);
        let tag = &body[s..e];
        match attr(tag, "id").and_then(|v| v.parse::<u32>().ok().map(|n| (v, n))) {
            Some((v, n)) => out.push_str(&replace_attr(tag, "id", &v, &(n + 5000).to_string())),
            None => out.push_str(tag),
        }
        at = e;
    }
    out.push_str(&body[at..]);
    out
}

// ---------------------------------------------------------------------------
// The preview
// ---------------------------------------------------------------------------

/// What a paragraph or run looks like, as far as the preview shows it.
#[derive(Debug, Clone, Default)]
struct Look {
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    caps: Option<bool>,
    /// Half-points.
    size: Option<u32>,
    color: Option<String>,
    font: Option<String>,
    align: Option<String>,
    /// Twips.
    before: Option<u32>,
    after: Option<u32>,
    /// Line spacing as a multiple of single.
    line: Option<f32>,
    /// In a list (bulleted or numbered).
    list: Option<bool>,
}

impl Look {
    fn over(&self, base: &Look) -> Look {
        Look {
            bold: self.bold.or(base.bold),
            italic: self.italic.or(base.italic),
            underline: self.underline.or(base.underline),
            caps: self.caps.or(base.caps),
            size: self.size.or(base.size),
            color: self.color.clone().or_else(|| base.color.clone()),
            font: self.font.clone().or_else(|| base.font.clone()),
            align: self.align.clone().or_else(|| base.align.clone()),
            before: self.before.or(base.before),
            after: self.after.or(base.after),
            line: self.line.or(base.line),
            list: self.list.or(base.list),
        }
    }

    fn run_css(&self) -> String {
        let mut c = String::new();
        if self.bold == Some(true) {
            c.push_str("font-weight:bold;");
        }
        if self.italic == Some(true) {
            c.push_str("font-style:italic;");
        }
        if self.underline == Some(true) {
            c.push_str("text-decoration:underline;");
        }
        if self.caps == Some(true) {
            c.push_str("text-transform:uppercase;");
        }
        if let Some(s) = self.size {
            c.push_str(&format!("font-size:{}pt;", s as f32 / 2.0));
        }
        if let Some(col) = &self.color {
            if col.len() == 6 && col.chars().all(|c| c.is_ascii_hexdigit()) {
                c.push_str(&format!("color:#{col};"));
            }
        }
        if let Some(f) = &self.font {
            let f = f.replace(['\'', '"', ';'], "");
            // Word's Garamond (and Goudy, much like it) is often Word's alone: the app's own, as narrow
            // (bulletin.css), or its lines would break sooner than Word's.
            let like = if ["garamond", "goudy"].iter().any(|n| f.to_ascii_lowercase().contains(n)) {
                "'EB Garamond','Adobe Garamond Pro',"
            } else {
                ""
            };
            c.push_str(&format!("font-family:'{f}',{like}Georgia,serif;"));
        }
        c
    }

    fn para_css(&self) -> String {
        let mut c = self.run_css();
        if let Some(a) = &self.align {
            let a = match a.as_str() {
                "center" => "center",
                "right" | "end" => "right",
                "both" | "distribute" => "justify",
                _ => "left",
            };
            c.push_str(&format!("text-align:{a};"));
        }
        c.push_str(&format!(
            "margin:{}pt 0 {}pt;",
            self.before.unwrap_or(0) as f32 / 20.0,
            self.after.unwrap_or(0) as f32 / 20.0
        ));
        if let Some(l) = self.line {
            c.push_str(&format!("line-height:{:.2};", l * 1.15));
        }
        c
    }
}

/// A `<w:b/>`-like switch in `props`: on, off, or not said.
fn switch(props: &str, name: &str) -> Option<bool> {
    let s = find_tag(props, 0, name)?;
    let tag = &props[s..open_end(props, s).0];
    Some(!matches!(attr(tag, "w:val").as_deref(), Some("0" | "false" | "off" | "none")))
}

fn val(props: &str, name: &str, key: &str) -> Option<String> {
    let s = find_tag(props, 0, name)?;
    attr(&props[s..open_end(props, s).0], key)
}

/// The look given by a `<w:rPr>`'s or `<w:pPr>`'s content.
fn look_of(rpr: &str, ppr: &str) -> Look {
    let underline = val(rpr, "w:u", "w:val").map(|v| v != "none");
    Look {
        bold: switch(rpr, "w:b"),
        italic: switch(rpr, "w:i"),
        underline,
        caps: switch(rpr, "w:caps"),
        size: val(rpr, "w:sz", "w:val").and_then(|v| v.parse().ok()),
        color: val(rpr, "w:color", "w:val").filter(|c| c != "auto"),
        font: val(rpr, "w:rFonts", "w:ascii"),
        align: val(ppr, "w:jc", "w:val"),
        before: val(ppr, "w:spacing", "w:before").and_then(|v| v.parse().ok()),
        after: val(ppr, "w:spacing", "w:after").and_then(|v| v.parse().ok()),
        // Lines "auto" are in 240ths of single spacing; others are exact.
        line: val(ppr, "w:spacing", "w:line")
            .filter(|_| val(ppr, "w:spacing", "w:lineRule").as_deref().unwrap_or("auto") == "auto")
            .and_then(|l| l.parse::<f32>().ok())
            .map(|n| n / 240.0),
        list: find_tag(ppr, 0, "w:numPr").map(|_| val(ppr, "w:numId", "w:val").as_deref() != Some("0")),
    }
}

/// The properties' content of the first `<w:rPr>` / `<w:pPr>` in `xml`.
fn props<'a>(xml: &'a str, name: &str) -> &'a str {
    first(xml, name).map(|p| inner(p, name)).unwrap_or("")
}

/// A table's or cell's borders, each as CSS (`none` where it says none).
#[derive(Debug, Clone, Default)]
struct Borders {
    top: Option<String>,
    right: Option<String>,
    bottom: Option<String>,
    left: Option<String>,
    inside_h: Option<String>,
    inside_v: Option<String>,
}

impl Borders {
    /// From the content of a `<w:tblBorders>` or `<w:tcBorders>`.
    fn read(xml: &str) -> Borders {
        let side = |names: [&str; 2]| {
            names.iter().find_map(|n| {
                let kind = val(xml, n, "w:val")?;
                if matches!(kind.as_str(), "none" | "nil") {
                    return Some("none".to_string());
                }
                // In eighths of a point.
                let size = val(xml, n, "w:sz").and_then(|v| v.parse::<f32>().ok()).unwrap_or(4.0) / 8.0;
                let color = val(xml, n, "w:color")
                    .filter(|c| c.len() == 6 && c.chars().all(|c| c.is_ascii_hexdigit()))
                    .unwrap_or_else(|| "000000".into());
                Some(format!("{size}pt solid #{color}"))
            })
        };
        Borders {
            top: side(["w:top", "w:top"]),
            right: side(["w:right", "w:end"]),
            bottom: side(["w:bottom", "w:bottom"]),
            left: side(["w:left", "w:start"]),
            inside_h: side(["w:insideH", "w:insideH"]),
            inside_v: side(["w:insideV", "w:insideV"]),
        }
    }

    fn over(&self, base: &Borders) -> Borders {
        let or = |a: &Option<String>, b: &Option<String>| a.clone().or_else(|| b.clone());
        Borders {
            top: or(&self.top, &base.top),
            right: or(&self.right, &base.right),
            bottom: or(&self.bottom, &base.bottom),
            left: or(&self.left, &base.left),
            inside_h: or(&self.inside_h, &base.inside_h),
            inside_v: or(&self.inside_v, &base.inside_v),
        }
    }
}

/// A table's cell, for the preview.
struct Cell<'a> {
    xml: &'a str,
    /// Its `<w:tcPr>`'s content.
    pr: &'a str,
    /// The table's column it starts at, and how many it spans.
    col: usize,
    span: usize,
    /// Merged with the cell above.
    merged: bool,
}

struct Preview<'a> {
    /// Each table style's borders, and the style it is based on.
    table_styles: HashMap<String, (Borders, Option<String>)>,
    styles: HashMap<String, (Look, Option<String>)>,
    defaults: Look,
    default_para: Option<String>,
    images: HashMap<String, (&'a [u8], String)>,
}

impl Preview<'_> {
    /// The look of style `id`, with what it is based on.
    fn style(&self, id: &str, depth: u32) -> Look {
        match self.styles.get(id) {
            Some((look, Some(base))) if depth < 10 => look.over(&self.style(base, depth + 1)),
            Some((look, _)) => look.clone(),
            None => Look::default(),
        }
    }

    fn blocks(&self, xml: &str, out: &mut String) {
        // Paragraphs and tables in order (and those in content controls).
        let mut at = 0;
        loop {
            let next = ["w:p", "w:tbl", "w:sdt"]
                .iter()
                .filter_map(|n| find_tag(xml, at, n).map(|i| (i, *n)))
                .min_by_key(|(i, _)| *i);
            let Some((s, name)) = next else { break };
            let e = element_end(xml, s, name);
            let el = &xml[s..e];
            match name {
                "w:p" => self.paragraph(el, out),
                "w:tbl" => self.table(el, out),
                _ => self.blocks(first(el, "w:sdtContent").unwrap_or(""), out),
            }
            at = e;
        }
    }

    /// The borders of table style `id`, with those of what it is based on.
    fn style_borders(&self, id: &str, depth: u32) -> Borders {
        match self.table_styles.get(id) {
            Some((own, Some(base))) if depth < 10 => own.over(&self.style_borders(base, depth + 1)),
            Some((own, _)) => own.clone(),
            None => Borders::default(),
        }
    }

    fn table(&self, xml: &str, out: &mut String) {
        let tpr = props(xml, "w:tblPr");
        let borders = Borders::read(props(tpr, "w:tblBorders"))
            .over(&val(tpr, "w:tblStyle", "w:val").map(|s| self.style_borders(&s, 0)).unwrap_or_default());
        // Its columns' widths, as Word keeps them.
        let grid = first(xml, "w:tblGrid").unwrap_or("");
        let widths: Vec<u32> = elements(grid, "w:gridCol")
            .into_iter()
            .map(|c| attr(&grid[c], "w:w").and_then(|w| w.parse().ok()).unwrap_or(0))
            .collect();
        if !widths.is_empty() && widths.iter().all(|w| *w > 0) {
            let total: u32 = widths.iter().sum();
            out.push_str(&format!(
                "<table class=\"bk-table fixed\" style=\"width:min({}pt,100%)\"><colgroup>",
                total as f32 / 20.0
            ));
            for w in &widths {
                out.push_str(&format!("<col style=\"width:{:.2}%\">", *w as f32 * 100.0 / total as f32));
            }
            out.push_str("</colgroup>");
        } else {
            out.push_str("<table class=\"bk-table\">");
        }
        // Each row's cells, with the column each starts at and how many it
        // spans, to find those merged with the one above.
        let rows: Vec<(&str, Vec<Cell>)> = elements(xml, "w:tr")
            .into_iter()
            .map(|r| {
                let row = &xml[r];
                let num = |x: &str, name: &str| val(x, name, "w:val").and_then(|v| v.parse::<usize>().ok());
                let mut col = num(props(row, "w:trPr"), "w:gridBefore").unwrap_or(0);
                let cells = elements(row, "w:tc")
                    .into_iter()
                    .map(|c| {
                        let xml = &row[c];
                        let pr = props(xml, "w:tcPr");
                        let span = num(pr, "w:gridSpan").unwrap_or(1).max(1);
                        // (`<w:vMerge/>` carries on the cell above.)
                        let merged = find_tag(pr, 0, "w:vMerge").is_some()
                            && val(pr, "w:vMerge", "w:val").as_deref() != Some("restart");
                        let cell = Cell { xml, pr, col, span, merged };
                        col += span;
                        cell
                    })
                    .collect();
                (row, cells)
            })
            .collect();
        let columns = rows.iter().flat_map(|(_, r)| r.last()).map(|c| c.col + c.span).max().unwrap_or(1);
        for (i, (row, cells)) in rows.iter().enumerate() {
            match val(props(row, "w:trPr"), "w:trHeight", "w:val").and_then(|v| v.parse::<u32>().ok()) {
                Some(h) => out.push_str(&format!("<tr style=\"height:{}pt\">", h as f32 / 20.0)),
                // Beside a merged cell taller than its rows, the last row has
                // the rest of its height, as in Word.
                None if i + 1 < rows.len() && rows[i + 1].1.iter().any(|c| c.merged) => {
                    out.push_str("<tr style=\"height:1px\">")
                }
                None => out.push_str("<tr>"),
            }
            for (k, cell) in cells.iter().enumerate() {
                if cell.merged && i > 0 {
                    continue; // drawn with the cell it carries on
                }
                if k == 0 && cell.col > 0 {
                    out.push_str(&format!("<td colspan=\"{}\"></td>", cell.col));
                }
                let down = 1 + rows[i + 1..]
                    .iter()
                    .take_while(|(_, r)| r.iter().any(|c| c.col == cell.col && c.merged))
                    .count();
                let own = Borders::read(props(cell.pr, "w:tcBorders"));
                let side = |own: &Option<String>, edge: bool, outer: &Option<String>, inside: &Option<String>| {
                    own.clone().or_else(|| if edge { outer.clone() } else { inside.clone() }).unwrap_or("none".into())
                };
                let stand = match val(cell.pr, "w:vAlign", "w:val").as_deref() {
                    Some("center") => "vertical-align:middle;",
                    Some("bottom") => "vertical-align:bottom;",
                    _ => "",
                };
                let css = format!(
                    "{stand}border-top:{};border-right:{};border-bottom:{};border-left:{};",
                    side(&own.top, i == 0, &borders.top, &borders.inside_h),
                    side(&own.right, cell.col + cell.span >= columns, &borders.right, &borders.inside_v),
                    side(&own.bottom, i + down >= rows.len(), &borders.bottom, &borders.inside_h),
                    side(&own.left, cell.col == 0, &borders.left, &borders.inside_v),
                );
                out.push_str(&format!("<td colspan=\"{}\" rowspan=\"{down}\" style=\"{css}\">", cell.span));
                self.blocks(inner(cell.xml, "w:tc"), out);
                out.push_str("</td>");
            }
            out.push_str("</tr>");
        }
        out.push_str("</table>");
    }

    fn paragraph(&self, xml: &str, out: &mut String) {
        let ppr = props(xml, "w:pPr");
        let style = val(ppr, "w:pStyle", "w:val").or_else(|| self.default_para.clone());
        let base = style.as_deref().map(|s| self.style(s, 0)).unwrap_or_default().over(&self.defaults);
        // The paragraph's own settings.
        let own = look_of(props(ppr, "w:rPr"), ppr);
        let para =
            Look { bold: None, italic: None, underline: None, caps: None, size: None, color: None, font: None, ..own }
                .over(&base);
        let mut text = String::new();
        // The smallest of its runs' looks: the paragraph's own, so that its
        // lines are as high as their text, not as the page's (a line of 4 pt
        // is often the space between two paragraphs).
        let mut least: Option<Look> = None;
        // Its runs, without the stand-ins for older versions of Word of
        // pictures and text boxes.
        let body = strip(xml, "mc:Fallback");
        let boxed = find_tag(&body, 0, "w:txbxContent").is_some();
        for r in elements(&body, "w:r") {
            let run = &body[r];
            // (Its own look, not that of the text in a text box.)
            let own = strip(run, "w:txbxContent");
            let rpr = props(&own, "w:rPr");
            let rs = val(rpr, "w:rStyle", "w:val").map(|s| self.style(&s, 0)).unwrap_or_default();
            let look = look_of(rpr, "").over(&rs).over(&base);
            let mut content = String::new();
            let mut at = 0;
            loop {
                let next = ["w:t", "w:tab", "w:br", "w:cr", "w:drawing", "w:sym"]
                    .iter()
                    .filter_map(|n| find_tag(run, at, n).map(|i| (i, *n)))
                    .min_by_key(|(i, _)| *i);
                let Some((s, name)) = next else { break };
                let e = element_end(run, s, name);
                match name {
                    "w:t" => content.push_str(&escape_html(&unescape(inner(&run[s..e], "w:t")))),
                    "w:tab" => content.push_str("<span class=\"bk-tab\"></span>"),
                    "w:br" | "w:cr" => content.push_str("<br>"),
                    "w:drawing" => content.push_str(&self.drawing(&run[s..e])),
                    _ => {}
                }
                at = e;
            }
            if content.is_empty() {
                continue;
            }
            let css = look.run_css();
            text.push_str(&format!("<span style=\"{css}\">{content}</span>"));
            if least.as_ref().is_none_or(|l| look.size.unwrap_or(20) < l.size.unwrap_or(20)) {
                least = Some(look);
            }
        }
        let least = least.unwrap_or_else(|| {
            // An empty one: as high as its mark.
            let rpr = props(ppr, "w:rPr");
            let rs = val(rpr, "w:rStyle", "w:val").map(|s| self.style(&s, 0)).unwrap_or_default();
            look_of(rpr, "").over(&rs).over(&base)
        });
        // (10 pt where nothing says, as Word has it.)
        let para = Look { size: least.size.or(Some(20)), font: least.font, ..para };
        if text.is_empty() {
            text.push_str("&nbsp;");
        }
        // A break at the end leaves a line after it, as in Word.
        if let Some(t) = text.strip_suffix("<br></span>") {
            text = format!("{t}<br>\u{200b}</span>");
        }
        // A list's item: a bullet (its own numbers are Word's to count).
        let class = if para.list == Some(true) { "bk bk-li" } else { "bk" };
        // (A web page's paragraph can't hold a text box's paragraphs.)
        let tag = if boxed { "div" } else { "p" };
        out.push_str(&format!("<{tag} class=\"{class}\" style=\"{}\">{text}</{tag}>", para.para_css()));
    }

    /// A picture or a text box.
    fn drawing(&self, drawing: &str) -> String {
        let emu = |k: &str| val(drawing, "wp:extent", k).and_then(|v| v.parse::<u64>().ok()).map(|v| v / 9525);
        let (w, h) = (emu("cx").unwrap_or(100), emu("cy").unwrap_or(100));
        // Where it goes: in its line, on a line of its own, or floating.
        let (class, place) = match find_tag(drawing, 0, "wp:anchor") {
            None => ("", String::new()),
            Some(a) => {
                let anchor = &drawing[a..];
                // Floating over the text (no wrapping): where Word puts it,
                // from its paragraph, taking no room.
                let floating = ["wp:wrapNone", "wp:wrapThrough", "wp:wrapTight", "wp:wrapSquare"]
                    .iter()
                    .any(|t| find_tag(anchor, 0, t).is_some());
                let offset = |axis: &str| -> i64 {
                    first(anchor, axis)
                        .and_then(|p| first(p, "wp:posOffset"))
                        .and_then(|o| inner(o, "wp:posOffset").trim().parse::<i64>().ok())
                        .map(|v| v / 9525)
                        .unwrap_or(0)
                };
                if !floating {
                    (" anchored", String::new())
                } else {
                    let place = format!(";left:{}px;top:{}px", offset("wp:positionH"), offset("wp:positionV"));
                    // Text wrapping around it (square, tight): beside it.
                    let over = find_tag(anchor, 0, "wp:wrapNone").is_some();
                    (if over { " floating" } else { " floating beside" }, place)
                }
            }
        };
        if find_tag(drawing, 0, "w:txbxContent").is_some() {
            return self.text_box(drawing, class, &format!("width:{w}px;min-height:{h}px{place}"));
        }
        let Some((bytes, mime)) =
            first(drawing, "a:blip").and_then(|b| attr(b, "r:embed")).and_then(|id| self.images.get(&id))
        else {
            return String::new();
        };
        let src = format!("data:{mime};base64,{}", base64(bytes));
        format!("<img class=\"bk-pic{class}\" style=\"width:{w}px;height:{h}px{place}\" src=\"{src}\" alt=\"\">")
    }

    /// A text box: its words, in its border and colour. (Taller than Word
    /// has it if its words need it here, so that none are lost.)
    fn text_box(&self, drawing: &str, class: &str, place: &str) -> String {
        let mut css = place.to_string();
        let shape = strip(&strip(drawing, "w:txbxContent"), "a:extLst");
        let shape = props(&shape, "wps:spPr").to_string();
        let color = |xml: &str| {
            val(xml, "a:srgbClr", "val")
                .or_else(|| val(xml, "a:sysClr", "lastClr"))
                .filter(|c| c.len() == 6 && c.chars().all(|c| c.is_ascii_hexdigit()))
        };
        if let Some(line) = first(&shape, "a:ln").filter(|l| find_tag(l, 0, "a:noFill").is_none()) {
            let width = attr(line, "w").and_then(|w| w.parse::<f32>().ok()).unwrap_or(9525.0) / 12700.0;
            css.push_str(&format!(";border:{width}pt solid #{}", color(line).unwrap_or_else(|| "000000".into())));
        }
        let inside = strip(&shape, "a:ln");
        if let Some(c) = first(&inside, "a:solidFill").and_then(color) {
            css.push_str(&format!(";background:#{c}"));
        }
        // The space around its words, and where they stand in it.
        let inset = |side: &str, usual: f32| {
            val(drawing, "wps:bodyPr", side).and_then(|v| v.parse::<f32>().ok()).unwrap_or(usual) / 12700.0
        };
        css.push_str(&format!(
            ";padding:{}pt {}pt {}pt {}pt",
            inset("tIns", 45720.0),
            inset("rIns", 91440.0),
            inset("bIns", 45720.0),
            inset("lIns", 91440.0)
        ));
        match val(drawing, "wps:bodyPr", "anchor").as_deref() {
            Some("ctr") => css.push_str(";justify-content:center"),
            Some("b") => css.push_str(";justify-content:flex-end"),
            _ => {}
        }
        let mut words = String::new();
        for t in elements(drawing, "w:txbxContent") {
            self.blocks(inner(&drawing[t], "w:txbxContent"), &mut words);
        }
        format!("<span class=\"bk-box{class}\" style=\"{css}\">{words}</span>")
    }
}

/// The back page drawn as HTML for the preview (near enough: its text,
/// sizes, alignment, tables and pictures).
pub fn preview_html(bytes: &[u8]) -> Result<String, String> {
    let pkg = Package::open(bytes)?;
    let main = pkg.main()?;
    let (dir, _) = split(&main);
    let document = pkg.text(&main).unwrap_or_default();
    let body = body_of(&document)?;
    let (body, last) = split_last_section(&body);
    let styles_xml = pkg.related(&main, "/styles").and_then(|p| pkg.text(&p)).unwrap_or_default();
    let st = read_styles(&styles_xml);
    let mut styles = HashMap::new();
    let mut table_styles = HashMap::new();
    let mut default_para = None;
    for s in &st.list {
        let Some(id) = attr(s, "w:styleId") else { continue };
        if attr(s, "w:type").as_deref() == Some("paragraph")
            && attr(s, "w:default").is_some_and(|d| d == "1" || d == "true")
        {
            default_para = Some(id.clone());
        }
        if attr(s, "w:type").as_deref() == Some("table") {
            let borders = Borders::read(props(props(s, "w:tblPr"), "w:tblBorders"));
            table_styles.insert(id.clone(), (borders, val(s, "w:basedOn", "w:val")));
        }
        let look = look_of(props(s, "w:rPr"), props(s, "w:pPr"));
        styles.insert(id, (look, val(s, "w:basedOn", "w:val")));
    }
    let defaults = look_of(&st.run_defaults, &st.para_defaults);
    let mut images = HashMap::new();
    for (id, (kind, target, external)) in pkg.rels(&main) {
        if external || !kind.ends_with("/image") {
            continue;
        }
        let path = join(dir, &target);
        let mime = match path.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "bmp" => "image/bmp",
            "svg" => "image/svg+xml",
            "webp" => "image/webp",
            _ => continue, // EMF and WMF: not in a web page
        };
        if let Some(b) = pkg.files.get(&path) {
            images.insert(id, (b.as_slice(), mime.to_string()));
        }
    }
    let p = Preview { table_styles, styles, defaults, default_para, images };
    let mut out = String::new();
    // Each section, in its columns (as many as Word has, of equal width:
    // near enough).
    let mut at = 0;
    while at < body.len() {
        let (end, sect) = match find_tag(&body, at, "w:sectPr") {
            Some(s) => {
                // The paragraph that holds the settings ends the section.
                let e = element_end(&body, s, "w:sectPr");
                let close = body[e..].find("</w:p>").map(|i| e + i + 6).unwrap_or(body.len());
                (close, Some(body[s..e].to_string()))
            }
            None => (body.len(), last.clone()),
        };
        let part = &body[at..end];
        let columns = sect
            .as_deref()
            .and_then(|x| val(x, "w:cols", "w:num"))
            .and_then(|n| n.parse::<u32>().ok())
            .filter(|n| *n > 1);
        match columns {
            Some(n) => {
                let x = sect.as_deref().unwrap_or("");
                let gap = val(x, "w:cols", "w:space").and_then(|v| v.parse::<u32>().ok()).unwrap_or(720);
                // Each column's width and the space after it, if not equal
                // (pages.js lays them out as Word does: filled in turn, or
                // balanced when another section follows on the page).
                let cols = first(x, "w:cols").unwrap_or("");
                let widths: Vec<String> = elements(cols, "w:col")
                    .into_iter()
                    .map(|r| {
                        let c = &cols[r];
                        format!("{}:{}", attr(c, "w:w").unwrap_or_default(), attr(c, "w:space").unwrap_or_default())
                    })
                    .collect();
                let last_section = end >= body.len();
                out.push_str(&format!(
                    "<div class=\"bk-cols\" data-cols=\"{n}\" data-space=\"{gap}\" data-widths=\"{}\" data-fill=\"{}\" style=\"column-count:{n};column-gap:{}pt\">",
                    widths.join(" "),
                    if last_section { "auto" } else { "balance" },
                    gap as f32 / 20.0
                ));
                p.blocks(&strip(part, "w:sectPr"), &mut out);
                out.push_str("</div>");
            }
            None => p.blocks(&strip(part, "w:sectPr"), &mut out),
        }
        at = end;
    }
    Ok(out)
}

/// Bytes as base64 (for a picture in the preview).
fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n =
            (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        for k in 0..4 {
            if k <= c.len() {
                out.push(A[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    /// A small Word file: a centred heading in its own style, a paragraph
    /// with no style, a picture and a link.
    pub(crate) fn sample() -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let o = SimpleFileOptions::default();
        let mut add = |n: &str, b: &[u8]| {
            zip.start_file(n, o).unwrap();
            zip.write_all(b).unwrap();
        };
        add("[Content_Types].xml", br#"<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="png" ContentType="image/png"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#);
        add("_rels/.rels", br#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#);
        add("word/_rels/document.xml.rels", br#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/><Relationship Id="rId7" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/><Relationship Id="rId8" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://example.org/?a=1&amp;b=2" TargetMode="External"/></Relationships>"#);
        add("word/styles.xml", br#"<?xml version="1.0"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/><w:sz w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="160" w:line="259" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:jc w:val="center"/></w:pPr><w:rPr><w:b/><w:sz w:val="32"/></w:rPr></w:style></w:styles>"#);
        add("word/media/image1.png", b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01");
        add("word/document.xml", br#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="w14"><w:body><w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>This Week</w:t></w:r></w:p><w:p w14:paraId="1"><w:r><w:rPr><w:i/></w:rPr><w:t xml:space="preserve">Coffee &amp; fellowship </w:t></w:r><w:hyperlink r:id="rId8"><w:r><w:t>online</w:t></w:r></w:hyperlink><w:r><w:footnoteReference w:id="1"/></w:r></w:p><w:p><w:r><w:drawing><wp:inline><wp:extent cx="952500" cy="476250"/><wp:docPr id="1" name="Picture 1"/><a:graphic><a:graphicData><a:blip r:embed="rId7"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p><w:p/><w:sectPr><w:pgSz w:w="12240" w:h="15840"/></w:sectPr></w:body></w:document>"#);
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn a_word_file_becomes_the_back_page() {
        let b = BackPage::read(&sample()).unwrap();
        // Its own styles, renamed, the defaults under them.
        assert!(
            b.styles.contains("w:styleId=\"BkHeading1\"") && b.styles.contains("<w:basedOn w:val=\"BkNormal\"/>"),
            "{}",
            b.styles
        );
        assert!(b.styles.contains("<w:name w:val=\"heading 1 (back page)\"/>"));
        assert!(
            b.styles.contains(
                "w:styleId=\"BkNormal\"><w:name w:val=\"Normal (back page)\"/><w:basedOn w:val=\"BkDefaults\"/>"
            ),
            "{}",
            b.styles
        );
        assert!(b.styles.contains("Calibri") && !b.styles.contains("w:default="));
        assert!(b.body.contains("<w:pStyle w:val=\"BkHeading1\"/>"));
        // A paragraph with no style has the file's default; an empty one too.
        assert!(b.body.contains("<w:p w14:paraId=\"1\"><w:pPr><w:pStyle w:val=\"BkNormal\"/></w:pPr>"), "{}", b.body);
        assert!(b.body.contains("<w:p><w:pPr><w:pStyle w:val=\"BkNormal\"/></w:pPr></w:p>"), "{}", b.body);
        // Its page settings and its notes are not taken.
        assert!(!b.body.contains("sectPr") && !b.body.contains("footnoteReference"));
        assert_eq!(b.last_section.as_deref(), Some("<w:sectPr><w:pgSz w:w=\"12240\" w:h=\"15840\"/></w:sectPr>"));
        let (_, last) = b.for_page("<w:pgSz w:w=\"10080\" w:h=\"12240\"/>");
        assert_eq!(last.as_deref(), Some("<w:sectPr><w:pgSz w:w=\"10080\" w:h=\"12240\"/></w:sectPr>"));
        // The picture and the link, under new ids.
        assert!(b.body.contains("r:embed=\"rIdBk") && b.body.contains("r:id=\"rIdBk"), "{}", b.body);
        assert!(b.parts.iter().any(|(p, _)| p == "word/bk/media/image1.png"));
        assert!(b.rels.iter().any(|r| r.external && r.target == "https://example.org/?a=1&amp;b=2"));
        assert!(b.body.contains("<wp:docPr id=\"5001\""));
        assert!(b.namespaces.iter().any(|(p, _)| p == "w14") && b.ignorable == ["w14"]);
    }

    #[test]
    fn the_preview_shows_its_text_and_look() {
        let h = preview_html(&sample()).unwrap();
        assert!(
            h.contains("text-align:center") && h.contains("font-weight:bold") && h.contains("font-size:16pt"),
            "{h}"
        );
        assert!(h.contains(">This Week<") && h.contains("Coffee &amp; fellowship ") && h.contains(">online<"), "{h}");
        assert!(h.contains("font-style:italic") && h.contains("font-family:'Calibri'"), "{h}");
        assert!(
            h.contains(
                "<img class=\"bk-pic\" style=\"width:100px;height:50px\" src=\"data:image/png;base64,iVBORw0KGgo"
            ),
            "{h}"
        );
        assert!(h.contains("&nbsp;"), "the empty paragraph keeps its line");
    }

    /// The sample file with `body` as its text.
    fn with_body(body: &str) -> Vec<u8> {
        let mut from = zip::ZipArchive::new(Cursor::new(sample())).unwrap();
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for i in 0..from.len() {
            let mut f = from.by_index(i).unwrap();
            let mut b = Vec::new();
            f.read_to_end(&mut b).unwrap();
            if f.name() == "word/document.xml" {
                b = format!("<w:document xmlns:w=\"w\"><w:body>{body}</w:body></w:document>").into_bytes();
            }
            zip.start_file(f.name(), SimpleFileOptions::default()).unwrap();
            zip.write_all(&b).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn small_lines_are_small_in_the_preview() {
        let h = preview_html(&with_body(
            "<w:p><w:r><w:rPr><w:sz w:val=\"8\"/></w:rPr><w:t>\u{a0}</w:t></w:r></w:p>\
<w:p><w:pPr><w:rPr><w:sz w:val=\"10\"/></w:rPr></w:pPr></w:p>\
<w:p><w:r><w:rPr><w:rFonts w:ascii=\"Garamond\"/></w:rPr><w:t>A</w:t></w:r></w:p>",
        ))
        .unwrap();
        // The paragraph's own size, not only its text's.
        assert!(h.starts_with("<p class=\"bk\" style=\"font-size:4pt;"), "{h}");
        assert!(h.contains("<p class=\"bk\" style=\"font-size:5pt;"), "{h}");
        assert!(h.contains("font-family:'Garamond','EB Garamond'"), "{h}");
    }

    #[test]
    fn a_table_keeps_its_merged_cells_widths_and_borders() {
        let h = preview_html(&with_body(
            "<w:tbl><w:tblPr><w:tblBorders><w:top w:val=\"single\" w:sz=\"8\" w:color=\"auto\"/><w:insideV w:val=\"none\"/></w:tblBorders></w:tblPr>\
<w:tblGrid><w:gridCol w:w=\"1000\"/><w:gridCol w:w=\"3000\"/></w:tblGrid>\
<w:tr><w:tc><w:tcPr><w:vMerge w:val=\"restart\"/></w:tcPr><w:p><w:r><w:t>Left</w:t></w:r></w:p></w:tc><w:tc><w:p/></w:tc></w:tr>\
<w:tr><w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p><w:r><w:t>Hidden</w:t></w:r></w:p></w:tc><w:tc><w:p/></w:tc></w:tr></w:tbl>",
        ))
        .unwrap();
        assert!(
            h.contains("width:min(200pt,100%)")
                && h.contains("<col style=\"width:25.00%\"><col style=\"width:75.00%\">"),
            "{h}"
        );
        assert!(
            h.contains("<td colspan=\"1\" rowspan=\"2\" style=\"border-top:1pt solid #000000;border-right:none;"),
            "{h}"
        );
        assert!(!h.contains("Hidden") && h.matches("<td").count() == 3, "{h}");
    }

    #[test]
    fn a_text_box_is_drawn_with_its_words() {
        let h = preview_html(&with_body(
            "<w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr><w:r><mc:AlternateContent><mc:Choice><w:drawing><wp:inline><wp:extent cx=\"952500\" cy=\"476250\"/>\
<wps:wsp><wps:spPr><a:noFill/><a:ln w=\"12700\"><a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill></a:ln></wps:spPr>\
<wps:txbx><w:txbxContent><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Copyright</w:t></w:r></w:p></w:txbxContent></wps:txbx><wps:bodyPr lIns=\"12700\" anchor=\"ctr\"/></wps:wsp></wp:inline></w:drawing></mc:Choice>\
<mc:Fallback><w:pict><w:txbxContent><w:p><w:r><w:t>Copyright</w:t></w:r></w:p></w:txbxContent></w:pict></mc:Fallback></mc:AlternateContent></w:r></w:p>",
        ))
        .unwrap();
        // Once, in a paragraph that may hold others.
        assert!(h.starts_with("<div class=\"bk\"") && h.ends_with("</div>"), "{h}");
        assert_eq!(h.matches("Copyright").count(), 1, "{h}");
        assert!(h.contains("width:100px;min-height:50px;border:1pt solid #FF0000;padding:3.6pt 7.2pt 3.6pt 1pt;justify-content:center"), "{h}");
        assert!(!h.contains("background"), "{h}");
    }

    #[test]
    fn not_a_word_file() {
        assert!(BackPage::read(b"hello").unwrap_err().contains(".docx"));
    }

    #[test]
    fn base64_as_usual() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
    }
}
