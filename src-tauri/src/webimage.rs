//! Pictures for the website bulletin, made small enough for a web page.
//!
//! Each picture goes inside the bulletin's HTML as a `data:` URL, so its
//! size is the page's. A picture wider than a website shows it (twice that,
//! for sharp phone screens) is scaled down, then saved as PNG or JPEG,
//! whichever is smaller (PNG unless JPEG is clearly smaller, since music is
//! sharp black lines). A picture already small enough is kept as it is.

use std::io::Cursor;
use std::path::Path;

use base64::Engine as _;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType as PngFilter, PngEncoder};
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageEncoder};

/// Widest a picture needs to be: the bulletin's column is about 670 pixels
/// wide, and phones show twice as many pixels.
pub const MUSIC_WIDTH: u32 = 1400;
/// The logo is shown at most 220 pixels wide.
pub const LOGO_WIDTH: u32 = 440;
/// JPEG quality: no visible loss in photographs.
const JPEG_QUALITY: u8 = 82;

/// A picture ready for the web page.
#[derive(Debug)]
pub struct WebImage {
    pub mime: &'static str,
    pub bytes: Vec<u8>,
    /// The size of the file it came from.
    pub before: usize,
}

impl WebImage {
    pub fn data_url(&self) -> String {
        format!("data:{};base64,{}", self.mime, base64::engine::general_purpose::STANDARD.encode(&self.bytes))
    }
}

fn mime_of(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => return None,
    })
}

fn png(img: &DynamicImage) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let enc = PngEncoder::new_with_quality(&mut out, CompressionType::Best, PngFilter::Adaptive);
    enc.write_image(img.as_bytes(), img.width(), img.height(), img.color().into()).ok()?;
    Some(out)
}

fn jpeg(img: &DynamicImage) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let enc = JpegEncoder::new_with_quality(Cursor::new(&mut out), JPEG_QUALITY);
    enc.write_image(img.as_bytes(), img.width(), img.height(), img.color().into()).ok()?;
    Some(out)
}

/// The picture at `path`, at most `max_width` pixels wide, or why it cannot
/// go on the web page (in plain words).
pub fn for_web(path: &Path, max_width: u32) -> Result<WebImage, String> {
    let bytes = std::fs::read(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "the file is missing".to_string(),
        _ => format!("it could not be read ({e})"),
    })?;
    let before = bytes.len();
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // Drawings stay drawings; a GIF may move.
    if ext == "svg" || ext == "gif" {
        return Ok(WebImage { mime: mime_of(&ext).unwrap_or("image/gif"), bytes, before });
    }
    let img = image::load_from_memory(&bytes).map_err(|_| match ext.as_str() {
        "heic" | "heif" => "HEIC pictures (from an iPhone) cannot be read: save it as JPEG or PNG".to_string(),
        "pdf" => "a PDF is not a picture: save the page as PNG".to_string(),
        "" => "it is not a picture this program can read".to_string(),
        e => format!("{} pictures cannot be read: save it as PNG or JPEG", e.to_uppercase()),
    })?;
    let resized = img.width() > max_width;
    let img = if resized { img.resize(max_width, u32::MAX, FilterType::Lanczos3) } else { img };

    // Black-and-white music needs no colour; a picture with no see-through
    // part needs no transparency.
    let opaque = !img.color().has_alpha() || img.pixels().all(|(_, _, p)| p.0[3] == 255);
    let grey = img.pixels().all(|(_, _, p)| p.0[0] == p.0[1] && p.0[1] == p.0[2]);
    let img = match (grey, opaque) {
        (true, true) => DynamicImage::ImageLuma8(img.to_luma8()),
        (true, false) => DynamicImage::ImageLumaA8(img.to_luma_alpha8()),
        (false, true) => DynamicImage::ImageRgb8(img.to_rgb8()),
        (false, false) => DynamicImage::ImageRgba8(img.to_rgba8()),
    };
    let as_png = png(&img).ok_or("it could not be made smaller")?;
    let as_jpeg = if opaque { jpeg(&img) } else { None };
    let (mime, made) = match as_jpeg {
        // Sharp lines (music) blur in JPEG: only when it saves a good deal.
        Some(j) if j.len() * 10 < as_png.len() * 7 => ("image/jpeg", j),
        _ => ("image/png", as_png),
    };
    // Already small enough as it was.
    if let (false, Some(orig)) = (resized, mime_of(&ext)) {
        if before <= made.len() {
            return Ok(WebImage { mime: orig, bytes, before });
        }
    }
    Ok(WebImage { mime, bytes: made, before })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{GrayImage, Luma, Rgb, RgbImage};

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("episco-webimage-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d.join(name)
    }

    #[test]
    fn a_large_scan_of_music_comes_down_to_web_size() {
        // A page of "music": black lines on white, as a colour scan, 3000 wide.
        let mut img = RgbImage::from_pixel(3000, 1200, Rgb([255, 255, 255]));
        for y in (100..1100).step_by(24) {
            for x in 80..2920 {
                img.put_pixel(x, y, Rgb([0, 0, 0]));
            }
        }
        let path = tmp("scan.bmp");
        img.save(&path).unwrap();
        let w = for_web(&path, MUSIC_WIDTH).unwrap();
        assert_eq!(w.mime, "image/png");
        let back = image::load_from_memory(&w.bytes).unwrap();
        assert_eq!((back.width(), back.height()), (1400, 560));
        assert!(w.bytes.len() * 20 < w.before, "{} → {}", w.before, w.bytes.len());
        assert!(w.data_url().starts_with("data:image/png;base64,"));
    }

    #[test]
    fn small_pictures_keep_their_size_and_unreadable_ones_say_why() {
        let path = tmp("logo.png");
        GrayImage::from_pixel(200, 200, Luma([30])).save(&path).unwrap();
        let w = for_web(&path, LOGO_WIDTH).unwrap();
        assert!(w.bytes.len() <= w.before, "never larger than the file");
        assert_eq!(image::load_from_memory(&w.bytes).unwrap().width(), 200, "not made larger");
        let heic = tmp("photo.heic");
        std::fs::write(&heic, b"not really").unwrap();
        assert!(for_web(&heic, MUSIC_WIDTH).unwrap_err().contains("HEIC"));
        assert_eq!(for_web(&tmp("gone.png"), MUSIC_WIDTH).err().as_deref(), Some("the file is missing"));
    }
}
