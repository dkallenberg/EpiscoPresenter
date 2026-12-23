//! A bulletin's pages laid out for printing as a booklet: two pages side by
//! side on each side of a sheet, in the order that, printed on both sides
//! (flipping on the short edge) and folded in half, reads 1, 2, 3…
//!
//! The pages come from a PDF of the bulletin with one page to each of its
//! pages (the Word file without book fold, turned into a PDF). Pages are
//! added, blank, to make a whole number of sheets: before the last page,
//! so the back page is still on the back.

use lopdf::{dictionary, Document, Object, ObjectId, Stream};

/// Which page (1-based, of `pages`) goes in each place of a booklet:
/// for each sheet, its front (left, right) then its back (left, right).
/// `None` is a blank page.
pub fn order(pages: u32, back_last: bool) -> Vec<[Option<u32>; 4]> {
    let total = pages.div_ceil(4).max(1) * 4;
    // Place p (1-based) of the booklet → page of the PDF.
    let at = |place: u32| -> Option<u32> {
        if back_last && pages > 1 && place == total {
            return Some(pages);
        }
        let last = if back_last && pages > 1 { pages - 1 } else { pages };
        (place <= last).then_some(place)
    };
    (0..total / 4).map(|i| [at(total - 2 * i), at(1 + 2 * i), at(2 + 2 * i), at(total - 1 - 2 * i)]).collect()
}

/// A page's own box: what it inherits from its parents if not its own.
fn inherited(doc: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut id = page;
    for _ in 0..32 {
        let d = doc.get_dictionary(id).ok()?;
        if let Ok(v) = d.get(key) {
            return Some(v.clone());
        }
        id = d.get(b"Parent").and_then(Object::as_reference).ok()?;
    }
    None
}

fn number(o: &Object) -> f32 {
    match o {
        Object::Integer(i) => *i as f32,
        Object::Real(r) => *r,
        _ => 0.0,
    }
}

/// The page's box `[x0 y0 x1 y1]`.
fn media_box(doc: &Document, page: ObjectId) -> [f32; 4] {
    let b = inherited(doc, page, b"MediaBox")
        .map(|o| match o {
            Object::Reference(id) => doc.get_object(id).cloned().unwrap_or(Object::Null),
            o => o,
        })
        .and_then(|o| o.as_array().ok().cloned())
        .unwrap_or_default();
    if b.len() == 4 {
        [number(&b[0]), number(&b[1]), number(&b[2]), number(&b[3])]
    } else {
        [0.0, 0.0, 612.0, 792.0]
    }
}

/// One PDF of the pages of `parts`, in order, each `scale` times its size
/// (the Mac's web view makes a PDF of each page, a point to each CSS pixel).
pub fn join(parts: &[Vec<u8>], scale: f32) -> Result<Vec<u8>, String> {
    let mut out = Document::with_version("1.5");
    let pages_id = out.new_object_id();
    let mut kids = Vec::new();
    for part in parts {
        let mut doc = Document::load_mem(part).map_err(|e| format!("could not read the PDF: {e}"))?;
        doc.renumber_objects_with(out.max_id + 1);
        for page in doc.get_pages().into_values().collect::<Vec<_>>() {
            let b = media_box(&doc, page);
            let mut content = format!("q {scale} 0 0 {scale} {} {} cm\n", -b[0] * scale, -b[1] * scale).into_bytes();
            content.extend(doc.get_page_content(page).map_err(|e| e.to_string())?);
            content.extend(b"\nQ\n");
            let mut content = Stream::new(dictionary! {}, content);
            let _ = content.compress();
            let content = doc.add_object(content);
            let resources = inherited(&doc, page, b"Resources").unwrap_or_else(|| Object::Dictionary(dictionary! {}));
            kids.push(Object::Reference(doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![
                    0.into(), 0.into(), Object::Real((b[2] - b[0]) * scale), Object::Real((b[3] - b[1]) * scale),
                ],
                "Resources" => resources,
                "Contents" => content,
            })));
        }
        out.max_id = doc.max_id;
        out.objects.extend(doc.objects);
    }
    let count = kids.len() as i64;
    out.objects
        .insert(pages_id, Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }));
    let catalog = out.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    out.trailer.set("Root", catalog);
    out.prune_objects();
    let mut bytes = Vec::new();
    out.save_to(&mut bytes).map_err(|e| format!("could not write the PDF: {e}"))?;
    Ok(bytes)
}

/// How many pages `pdf` has.
pub fn page_count(pdf: &[u8]) -> Result<usize, String> {
    Ok(Document::load_mem(pdf).map_err(|e| format!("could not read the PDF: {e}"))?.get_pages().len())
}

/// Lays out the pages of `pdf` (each one page of the bulletin) as a booklet
/// on sheets twice as wide. Returns the new PDF's bytes.
pub fn impose(pdf: &[u8], back_last: bool) -> Result<Vec<u8>, String> {
    let mut doc = Document::load_mem(pdf).map_err(|e| format!("could not read the PDF: {e}"))?;
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    if pages.is_empty() {
        return Err("the PDF has no pages".into());
    }
    // Each page as a picture (a form) to place on a sheet.
    let mut forms = Vec::new();
    let mut size = (0.0f32, 0.0f32);
    for &p in &pages {
        let b = media_box(&doc, p);
        let (w, h) = (b[2] - b[0], b[3] - b[1]);
        size = (size.0.max(w), size.1.max(h));
        let content = doc.get_page_content(p).map_err(|e| e.to_string())?;
        let resources = inherited(&doc, p, b"Resources").unwrap_or_else(|| Object::Dictionary(dictionary! {}));
        let bbox: Vec<Object> = b.iter().map(|&v| Object::Real(v)).collect();
        let mut form = Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Form",
                "BBox" => bbox,
                "Resources" => resources,
            },
            content,
        );
        let _ = form.compress();
        forms.push((doc.add_object(form), b));
    }
    let (w, h) = size;
    let pages_id = doc
        .catalog()
        .and_then(|c| c.get(b"Pages"))
        .and_then(Object::as_reference)
        .map_err(|e| format!("the PDF has no page list: {e}"))?;

    let mut kids = Vec::new();
    for sheet in order(pages.len() as u32, back_last) {
        for side in [[sheet[0], sheet[1]], [sheet[2], sheet[3]]] {
            let mut ops = String::new();
            let mut xobjects = lopdf::Dictionary::new();
            for (slot, page) in side.iter().enumerate() {
                let Some(n) = page else { continue };
                let (form, b) = forms[*n as usize - 1];
                let name = format!("P{n}");
                // Each page centred in its half of the sheet.
                let (pw, ph) = (b[2] - b[0], b[3] - b[1]);
                let x = slot as f32 * w + (w - pw) / 2.0 - b[0];
                let y = (h - ph) / 2.0 - b[1];
                ops.push_str(&format!("q 1 0 0 1 {x:.3} {y:.3} cm /{name} Do Q\n"));
                xobjects.set(name, Object::Reference(form));
            }
            let mut content = Stream::new(dictionary! {}, ops.into_bytes());
            let _ = content.compress();
            let content = doc.add_object(content);
            let page = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![0.into(), 0.into(), Object::Real(2.0 * w), Object::Real(h)],
                "Resources" => dictionary! { "XObject" => xobjects },
                "Contents" => content,
            });
            kids.push(Object::Reference(page));
        }
    }
    let count = kids.len() as i64;
    let list = doc.get_dictionary_mut(pages_id).map_err(|e| e.to_string())?;
    list.set("Kids", kids);
    list.set("Count", count);
    // The sheets have their own boxes; nothing to inherit from the list.
    list.remove(b"MediaBox");
    list.remove(b"Rotate");
    for p in pages {
        doc.delete_object(p);
    }
    doc.prune_objects();
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(|e| format!("could not write the PDF: {e}"))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn booklet_order() {
        // 8 pages on 2 sheets: the outer sheet has 8|1 and 2|7.
        assert_eq!(order(8, true), vec![[Some(8), Some(1), Some(2), Some(7)], [Some(6), Some(3), Some(4), Some(5)]]);
        // 6 pages: two blanks before the back page.
        assert_eq!(order(6, true), vec![[Some(6), Some(1), Some(2), None], [None, Some(3), Some(4), Some(5)]]);
        // Without a back page, the blanks at the end.
        assert_eq!(order(6, false), vec![[None, Some(1), Some(2), None], [Some(6), Some(3), Some(4), Some(5)]]);
        assert_eq!(order(1, true), vec![[None, Some(1), None, None]]);
    }

    /// A PDF of `n` pages, `w` × `h` points, each with its number.
    fn pdf(n: u32, w: i64, h: i64) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
        let resources = doc.add_object(dictionary! { "Font" => dictionary! { "F1" => font } });
        let mut kids = Vec::new();
        for i in 1..=n {
            let c = doc.add_object(Stream::new(
                dictionary! {},
                format!("BT /F1 48 Tf 100 100 Td (Page {i}) Tj ET").into_bytes(),
            ));
            kids.push(Object::Reference(
                doc.add_object(dictionary! { "Type" => "Page", "Parent" => pages_id, "Contents" => c }),
            ));
        }
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages", "Kids" => kids, "Count" => n as i64, "Resources" => resources,
                "MediaBox" => vec![0.into(), 0.into(), w.into(), h.into()],
            }),
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", catalog);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    #[test]
    fn pages_made_one_by_one_are_joined_at_their_printed_size() {
        // Three pages of 672 × 816 CSS pixels: 7 × 8½ in.
        let one = pdf(1, 672, 816);
        let all = join(&[one.clone(), one.clone(), one], 0.75).unwrap();
        assert_eq!(page_count(&all).unwrap(), 3);
        let doc = Document::load_mem(&all).unwrap();
        let last = *doc.get_pages().get(&3).unwrap();
        assert_eq!(media_box(&doc, last), [0.0, 0.0, 504.0, 612.0]);
        let content = String::from_utf8_lossy(&doc.get_page_content(last).unwrap()).into_owned();
        assert!(content.contains("0.75 0 0 0.75") && content.contains("(Page 1) Tj"), "{content}");
        // And as a booklet, keeping its fonts.
        let sheets = impose(&all, true).unwrap();
        assert_eq!(page_count(&sheets).unwrap(), 2);
        assert!(String::from_utf8_lossy(&sheets).contains("Helvetica"));
    }

    #[test]
    fn pages_go_two_to_a_side_of_a_sheet() {
        // Ten 8½ × 11 pages: three 17 × 11 sheets, six sides.
        let out = impose(&pdf(10, 612, 792), true).unwrap();
        let doc = Document::load_mem(&out).unwrap();
        let pages = doc.get_pages();
        assert_eq!(pages.len(), 6);
        let first = *pages.get(&1).unwrap();
        assert_eq!(media_box(&doc, first), [0.0, 0.0, 1224.0, 792.0]);
        // The outer sheet's front: the back page at the left, page 1 at the right.
        let content = String::from_utf8_lossy(&doc.get_page_content(first).unwrap()).into_owned();
        assert!(content.contains("/P10 Do") && content.contains("612.000 0.000 cm /P1 Do"), "{content}");
        // The forms keep the pages' own fonts (inherited from their list).
        let (res, _) = doc.get_page_resources(first).unwrap();
        let xo = res.unwrap().get(b"XObject").unwrap().as_dict().unwrap();
        let form = doc.get_object(xo.get(b"P1").unwrap().as_reference().unwrap()).unwrap().as_stream().unwrap();
        assert!(form.dict.get(b"Resources").is_ok());
        // The sides with blank pages have one page on them.
        let second = String::from_utf8_lossy(&doc.get_page_content(*pages.get(&2).unwrap()).unwrap()).into_owned();
        assert_eq!(second.matches(" Do ").count(), 1, "{second}");
    }
}
