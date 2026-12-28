//! A service and the files it uses as one file (`….episcoservice`), to carry
//! on a USB stick or keep as a backup. It is a zip:
//!
//! ```text
//! package.json                 the list: every file, its size and fingerprint
//! service/service.toml         the service's own folder
//! service/liturgies/….ewm
//! library/media/window.png     what it uses from the parish library
//! decks/<deck id>.pdf          Google Slides decks, as downloaded
//! ```
//!
//! Nothing is taken from one until every file in the list has been unpacked
//! to a folder of its own and matches its fingerprint. A later version may
//! add other folders: a reader that doesn't know them leaves them alone. One
//! that older versions must not open gets a higher [`FORMAT`].

use std::collections::HashSet;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// The form of file this version writes, and the newest it reads.
pub const FORMAT: u32 = 1;
pub const EXTENSION: &str = "episcoservice";
/// The folders within it.
pub const SERVICE: &str = "service/";
pub const LIBRARY: &str = "library/";
pub const DECKS: &str = "decks/";

const LIST: &str = "package.json";
/// Far more than any service: a list longer than this is not one of ours.
const MOST_FILES: usize = 10_000;
const MOST_LIST: u64 = 16 * 1024 * 1024;

/// One file in the package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackedFile {
    /// `service/liturgies/creed.ewm`, always with `/`.
    pub path: String,
    pub size: u64,
    /// Its SHA-256, in hex.
    pub sha256: String,
    /// When it was last changed (seconds since 1970).
    #[serde(default)]
    pub modified: u64,
}

/// What the package holds (`package.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    /// The service's folder name, the same on every computer of a parish.
    pub service: String,
    #[serde(default)]
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    /// Who saved it (the name chosen with the library folder), and when
    /// (seconds since 1970).
    #[serde(default)]
    pub made_by: String,
    #[serde(default)]
    pub made_at: u64,
    /// The app's version.
    #[serde(default)]
    pub app: String,
    /// Which version of the service in the parish library this is (see
    /// handoff.rs), so the presentation computer can tell when it changes.
    #[serde(default)]
    pub print: String,
    /// Files the service uses that could not be put in, as it names them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_out: Vec<String>,
    #[serde(default)]
    pub files: Vec<PackedFile>,
}

/// A file to put in: its place in the package, and where it is now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub path: String,
    pub from: PathBuf,
}

/// Whether a path in a package stays inside its folder on every computer.
pub fn is_safe(path: &str) -> bool {
    !path.is_empty()
        && !path.contains(['\\', ':'])
        && !path.chars().any(char::is_control)
        && path.split('/').all(|p| !p.is_empty() && !p.starts_with('.'))
}

fn hex(digest: impl AsRef<[u8]>) -> String {
    digest.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// Copies everything from `from` to `to`: how much, and its fingerprint.
fn copy_hashed(from: &mut impl Read, to: &mut impl Write) -> std::io::Result<(u64, String)> {
    let mut hash = Sha256::new();
    let mut size = 0;
    let mut buf = vec![0; 256 * 1024];
    loop {
        let n = from.read(&mut buf)?;
        if n == 0 {
            return Ok((size, hex(hash.finalize())));
        }
        hash.update(&buf[..n]);
        to.write_all(&buf[..n])?;
        size += n as u64;
    }
}

/// A file's size and fingerprint.
pub fn fingerprint(path: &Path) -> std::io::Result<(u64, String)> {
    copy_hashed(&mut File::open(path)?, &mut std::io::sink())
}

/// Texts are made smaller; pictures and videos already are.
fn is_text(path: &str) -> bool {
    [".toml", ".ewm", ".json", ".svg", ".txt"].iter().any(|e| path.to_ascii_lowercase().ends_with(e))
}

/// Writes `items` to `out` as one file, with `about` as its list (its
/// `format` and `files` are filled in), and reads it back to be sure. Made
/// beside `out` and put in its place only when whole.
pub fn write(out: &Path, mut about: Manifest, items: &[Item]) -> Result<Manifest, String> {
    let mut name = out.file_name().ok_or("bad file name")?.to_os_string();
    name.push(".part");
    let part = out.with_file_name(name);
    let made = write_part(&part, &mut about, items)
        .and_then(|()| check(&part))
        .and_then(|_| std::fs::rename(&part, out).map_err(|e| format!("could not save {}: {e}", out.display())));
    if made.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    made.map(|()| about)
}

fn write_part(part: &Path, about: &mut Manifest, items: &[Item]) -> Result<(), String> {
    let failed = |e: &dyn std::fmt::Display| format!("could not save {}: {e}", part.display());
    let mut zip = ZipWriter::new(BufWriter::new(File::create(part).map_err(|e| failed(&e))?));
    about.format = FORMAT;
    about.files.clear();
    let mut seen = HashSet::new();
    for item in items {
        if !is_safe(&item.path) || !seen.insert(item.path.to_lowercase()) {
            return Err(format!("“{}” can't be put in a service file: rename it", item.path));
        }
        let unread = |e: std::io::Error| format!("could not read {}: {e}", item.from.display());
        let mut from = File::open(&item.from).map_err(unread)?;
        let meta = from.metadata().map_err(unread)?;
        let how = if is_text(&item.path) { CompressionMethod::Deflated } else { CompressionMethod::Stored };
        // Room for a video of any length.
        let opts = SimpleFileOptions::default().compression_method(how).large_file(meta.len() > 0xF000_0000);
        zip.start_file(item.path.as_str(), opts).map_err(|e| failed(&e))?;
        let (size, sha256) = copy_hashed(&mut from, &mut zip)
            .map_err(|e| format!("could not put {} in the service file: {e}", item.from.display()))?;
        let modified = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        about.files.push(PackedFile { path: item.path.clone(), size, sha256, modified });
    }
    zip.start_file(LIST, SimpleFileOptions::default().compression_method(CompressionMethod::Deflated))
        .map_err(|e| failed(&e))?;
    zip.write_all(&serde_json::to_vec_pretty(about).map_err(|e| e.to_string())?).map_err(|e| failed(&e))?;
    let file = zip.finish().map_err(|e| failed(&e))?.into_inner().map_err(|e| failed(&e))?;
    // On the stick itself before anyone pulls it out.
    file.sync_all().map_err(|e| failed(&e))
}

type Archive = ZipArchive<BufReader<File>>;

const NOT_ONE: &str = "This is not an EpiscoPresenter service file, or not all of it was copied.";

/// Opens a package and reads its list.
fn open(file: &Path) -> Result<(Archive, Manifest), String> {
    let f = File::open(file).map_err(|e| format!("could not read {}: {e}", file.display()))?;
    let mut zip = ZipArchive::new(BufReader::new(f)).map_err(|_| NOT_ONE)?;
    let mut text = String::new();
    zip.by_name(LIST).map_err(|_| NOT_ONE)?.take(MOST_LIST).read_to_string(&mut text).map_err(|_| NOT_ONE)?;
    // The form first: a newer list may not read as this version's.
    #[derive(Deserialize)]
    struct Form {
        format: u32,
    }
    let form: Form = serde_json::from_str(&text).map_err(|_| NOT_ONE)?;
    if form.format > FORMAT {
        return Err("This service file was saved by a newer version of the app than this computer can read. \
                    Update this one: ⚙ Settings → Updates…"
            .into());
    }
    let list: Manifest = serde_json::from_str(&text).map_err(|_| NOT_ONE)?;
    let mut seen = HashSet::new();
    let safe = list.files.iter().all(|f| is_safe(&f.path) && seen.insert(f.path.to_lowercase()));
    let name = is_safe(&list.service) && !list.service.contains('/');
    if !safe || !name || list.files.len() > MOST_FILES {
        return Err("This service file names files in places they can't go, so it was not opened.".into());
    }
    Ok((zip, list))
}

/// Reads one listed file into `to`, and compares it with the list.
fn take_out(zip: &mut Archive, f: &PackedFile, to: &mut impl Write) -> Result<(), String> {
    let damaged = || format!("This service file is damaged or incomplete ({}). Save or copy it again.", f.path);
    let entry = zip.by_name(&f.path).map_err(|_| damaged())?;
    // Never more than the list says, whatever is in there.
    let mut entry = entry.take(f.size.saturating_add(1));
    let mut failed = None;
    let got = copy_hashed(&mut entry, &mut Noting { to, failed: &mut failed });
    if let Some(e) = failed {
        return Err(format!("could not save {}: {e}", f.path));
    }
    match got {
        Ok((size, sha256)) if size == f.size && sha256.eq_ignore_ascii_case(&f.sha256) => Ok(()),
        _ => Err(damaged()),
    }
}

/// Tells a failure to write (a full disk) from a damaged file.
struct Noting<'a, W> {
    to: &'a mut W,
    failed: &'a mut Option<String>,
}

impl<W: Write> Write for Noting<'_, W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.to.write(buf).inspect_err(|e| *self.failed = Some(e.to_string()))
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.to.flush()
    }
}

/// Reads the whole package and compares every file with the list.
pub fn check(file: &Path) -> Result<Manifest, String> {
    let (mut zip, list) = open(file)?;
    for f in &list.files {
        take_out(&mut zip, f, &mut std::io::sink())?;
    }
    Ok(list)
}

/// Unpacks the listed files into the folder `to` (made here), each compared
/// with the list. On any error nothing in `to` should be used.
pub fn unpack(file: &Path, to: &Path) -> Result<Manifest, String> {
    let (mut zip, list) = open(file)?;
    for f in &list.files {
        let dest = to.join(&f.path);
        let failed = |e: std::io::Error| format!("could not save {}: {e}", dest.display());
        std::fs::create_dir_all(dest.parent().unwrap_or(to)).map_err(failed)?;
        let mut out = File::create(&dest).map_err(failed)?;
        take_out(&mut zip, f, &mut out)?;
        if f.modified > 0 {
            if let Some(t) = UNIX_EPOCH.checked_add(Duration::from_secs(f.modified)) {
                let _ = out.set_modified(t);
            }
        }
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("episco-packfile-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn item(dir: &Path, path: &str, bytes: &[u8]) -> Item {
        let from = dir.join(path.replace('/', "_"));
        std::fs::write(&from, bytes).unwrap();
        Item { path: path.into(), from }
    }

    fn about() -> Manifest {
        Manifest { service: "2026-11-15-1030-x".into(), title: "Proper 28".into(), ..Default::default() }
    }

    /// A zip made by hand, with any list.
    fn by_hand(out: &Path, list: &str, files: &[(&str, &[u8])]) {
        let mut zip = ZipWriter::new(File::create(out).unwrap());
        for (name, bytes) in files.iter().copied().chain([(LIST, list.as_bytes())]) {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn a_package_comes_back_as_it_was() {
        let d = tmp("round");
        let picture: Vec<u8> = (0..700_000u32).map(|n| (n * 7 % 251) as u8).collect();
        let items = [
            item(&d, "service/service.toml", b"title = \"T\"\n"),
            item(&d, "library/media/a b.png", &picture),
            item(&d, "service/liturgies/empty.ewm", b""),
        ];
        let old = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        File::options().write(true).open(&items[0].from).unwrap().set_modified(old).unwrap();
        let out = d.join("one.episcoservice");
        std::fs::write(&out, "an older one").unwrap();
        let made = write(&out, about(), &items).unwrap();
        assert_eq!((made.format, made.files.len(), made.files[1].size), (FORMAT, 3, 700_000));
        assert!(!d.join("one.episcoservice.part").exists());
        let to = d.join("out");
        assert_eq!(unpack(&out, &to).unwrap(), made);
        assert_eq!(std::fs::read(to.join("library/media/a b.png")).unwrap(), picture);
        assert_eq!(std::fs::metadata(to.join("service/service.toml")).unwrap().modified().unwrap(), old);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_failed_save_leaves_the_last_one() {
        let d = tmp("failed");
        let out = d.join("one.episcoservice");
        std::fs::write(&out, "the last one").unwrap();
        let gone = Item { path: "library/media/gone.png".into(), from: d.join("gone.png") };
        assert!(write(&out, about(), &[gone]).unwrap_err().contains("gone.png"));
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "the last one");
        assert!(!d.join("one.episcoservice.part").exists());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_damaged_or_half_copied_package_is_refused() {
        let d = tmp("damaged");
        let out = d.join("one.episcoservice");
        let bytes = vec![b'x'; 50_000];
        write(&out, about(), &[item(&d, "library/media/a.png", &bytes)]).unwrap();
        let whole = std::fs::read(&out).unwrap();
        // One byte of the picture changed.
        let mut bad = whole.clone();
        bad[30_000] ^= 1;
        std::fs::write(&out, &bad).unwrap();
        assert!(unpack(&out, &d.join("a")).unwrap_err().contains("damaged"));
        // The copy to the stick was cut short.
        std::fs::write(&out, &whole[..40_000]).unwrap();
        assert_eq!(unpack(&out, &d.join("b")).unwrap_err(), NOT_ONE);
        std::fs::write(&out, "not a zip").unwrap();
        assert_eq!(check(&out).unwrap_err(), NOT_ONE);
        // A listed file that isn't there, and one longer than the list says.
        let list = |size: u64| {
            let sha256 = hex(Sha256::digest(b"abc"));
            format!(
                r#"{{"format":1,"service":"s","files":[{{"path":"service/a","size":{size},"sha256":"{sha256}"}}]}}"#
            )
        };
        by_hand(&out, &list(3), &[]);
        assert!(check(&out).unwrap_err().contains("damaged"));
        by_hand(&out, &list(3), &[("service/a", b"abcabc")]);
        assert!(check(&out).unwrap_err().contains("damaged"));
        by_hand(&out, &list(3), &[("service/a", b"abc")]);
        assert!(check(&out).is_ok());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn unsafe_places_are_refused_and_nothing_is_written() {
        let d = tmp("unsafe");
        let out = d.join("one.episcoservice");
        let sha256 = hex(Sha256::digest(b"abc"));
        for path in
            ["../evil", "service/../../evil", "/evil", "C:/evil", "service\\\\..\\\\evil", "service/.git/x", "a//b", ""]
        {
            let list =
                format!(r#"{{"format":1,"service":"s","files":[{{"path":"{path}","size":3,"sha256":"{sha256}"}}]}}"#);
            by_hand(&out, &list, &[]);
            assert!(unpack(&out, &d.join("in/side")).unwrap_err().contains("can't go"), "{path}");
        }
        for name in ["..", "a/b", "", ".hidden"] {
            by_hand(&out, &format!(r#"{{"format":1,"service":"{name}","files":[]}}"#), &[]);
            assert!(check(&out).unwrap_err().contains("can't go"), "{name}");
        }
        assert!(!d.join("in").exists());
        // The same place twice, as Macs and Windows see it.
        let twice = [item(&d, "library/a.png", b"1"), item(&d, "library/A.png", b"2")];
        assert!(write(&out, about(), &twice).is_err());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_newer_form_says_to_update_and_new_folders_are_left_alone() {
        let d = tmp("newer");
        let out = d.join("one.episcoservice");
        by_hand(&out, r#"{"format":2,"files":"in some new way"}"#, &[]);
        assert!(check(&out).unwrap_err().contains("Update"));
        by_hand(&out, r#"{"format":1,"service":"s","looks":{"x":1},"files":[]}"#, &[("looks/a.json", b"{}")]);
        assert!(check(&out).is_ok());
        let _ = std::fs::remove_dir_all(d);
    }
}
