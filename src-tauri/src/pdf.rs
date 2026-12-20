//! A Word file made into a PDF by a program on the computer that reads Word
//! files: Microsoft Word itself (on a Mac or Windows), else LibreOffice
//! (free, on any computer). The bulletin's PDF for printing is laid out as a
//! booklet from this (episco_core::booklet).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long a program may take to make the PDF.
const TIMEOUT: Duration = Duration::from_secs(180);

/// What to tell the parish when nothing can make a PDF.
pub const NO_CONVERTER: &str =
    "Making a PDF needs Microsoft Word or LibreOffice (free, from libreoffice.org) on this computer.";

/// Runs `cmd`, waiting at most [`TIMEOUT`]. Returns whether it succeeded,
/// with what it said if not.
fn run(mut cmd: Command) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    let mut child =
        cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            if status.success() {
                return Ok(());
            }
            let mut err = String::new();
            if let Some(mut e) = child.stderr.take() {
                use std::io::Read;
                let _ = e.read_to_string(&mut err);
            }
            return Err(if err.trim().is_empty() { format!("it stopped ({status})") } else { err.trim().to_string() });
        }
        if start.elapsed() > TIMEOUT {
            let _ = child.kill();
            return Err("it took too long".into());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Where LibreOffice is, if it is installed.
fn libreoffice() -> Option<PathBuf> {
    let mut places: Vec<PathBuf> = Vec::new();
    if cfg!(target_os = "macos") {
        places.push("/Applications/LibreOffice.app/Contents/MacOS/soffice".into());
    }
    if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
            if let Some(dir) = std::env::var_os(var) {
                places.push(Path::new(&dir).join("LibreOffice").join("program").join("soffice.exe"));
            }
        }
    }
    let names: &[&str] = if cfg!(windows) { &["soffice.exe"] } else { &["soffice", "libreoffice"] };
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            for n in names {
                places.push(dir.join(n));
            }
        }
    }
    places.into_iter().find(|p| p.is_file())
}

/// `file:///…` for a folder (LibreOffice's own settings, apart from those
/// of a LibreOffice the parish has open).
fn file_url(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let s: String = s
        .chars()
        .map(|c| match c {
            ' ' => "%20".to_string(),
            c => c.to_string(),
        })
        .collect();
    format!("file:///{}", s.trim_start_matches('/'))
}

fn with_libreoffice(soffice: &Path, docx: &Path, dir: &Path) -> Result<PathBuf, String> {
    let profile = dir.join("lo-profile");
    let mut cmd = Command::new(soffice);
    cmd.arg(format!("-env:UserInstallation={}", file_url(&profile)))
        .args(["--headless", "--norestore", "--convert-to", "pdf", "--outdir"])
        .arg(dir)
        .arg(docx);
    run(cmd)?;
    let pdf = docx.with_extension("pdf");
    pdf.is_file().then_some(pdf).ok_or_else(|| "LibreOffice made no PDF".into())
}

/// Microsoft Word on a Mac, by AppleScript. Word may only read and write
/// files in its own folder, so they go there.
#[cfg(target_os = "macos")]
fn has_word() -> bool {
    Path::new("/Applications/Microsoft Word.app").exists()
}

#[cfg(target_os = "macos")]
fn with_word(docx: &Path) -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").ok_or("no home folder")?;
    let box_dir = Path::new(&home).join("Library/Containers/com.microsoft.Word/Data/Documents/EpiscoPresenter");
    std::fs::create_dir_all(&box_dir).map_err(|e| e.to_string())?;
    let input = box_dir.join("bulletin.docx");
    let output = box_dir.join("bulletin.pdf");
    let _ = std::fs::remove_file(&output);
    std::fs::copy(docx, &input).map_err(|e| e.to_string())?;
    let q = |p: &Path| p.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!(
        "tell application \"Microsoft Word\"\n\
           set d to open file name (POSIX file \"{}\" as string)\n\
           save as d file name (POSIX file \"{}\" as string) file format format PDF\n\
           close d saving no\n\
         end tell",
        q(&input),
        q(&output)
    );
    let mut cmd = Command::new("osascript");
    cmd.arg("-e").arg(script);
    run(cmd)?;
    let pdf = docx.with_extension("pdf");
    std::fs::rename(&output, &pdf).or_else(|_| std::fs::copy(&output, &pdf).map(|_| ())).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&input);
    Ok(pdf)
}

/// Microsoft Word on Windows, through PowerShell.
#[cfg(windows)]
fn has_word() -> bool {
    let mut cmd = Command::new("reg");
    cmd.args(["query", "HKCR\\Word.Application"]);
    run(cmd).is_ok()
}

#[cfg(windows)]
fn with_word(docx: &Path) -> Result<PathBuf, String> {
    let pdf = docx.with_extension("pdf");
    let q = |p: &Path| p.to_string_lossy().replace('\'', "''");
    let script = format!(
        "$ErrorActionPreference='Stop'; $w = New-Object -ComObject Word.Application; $w.Visible = $false; $w.DisplayAlerts = 0; \
         try {{ $d = $w.Documents.Open('{}', $false, $true); $d.ExportAsFixedFormat('{}', 17); $d.Close(0) }} finally {{ $w.Quit() }}",
        q(docx),
        q(&pdf)
    );
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script]);
    run(cmd)?;
    pdf.is_file().then_some(pdf).ok_or_else(|| "Word made no PDF".into())
}

#[cfg(not(any(target_os = "macos", windows)))]
fn has_word() -> bool {
    false
}

#[cfg(not(any(target_os = "macos", windows)))]
fn with_word(_docx: &Path) -> Result<PathBuf, String> {
    Err("Word is not on this computer".into())
}

/// Makes a PDF of the Word file `docx` (in the folder `dir`, which it may
/// write in), with Word if it can, else LibreOffice. Returns the PDF's path.
pub fn docx_to_pdf(docx: &Path, dir: &Path) -> Result<PathBuf, String> {
    let word = if has_word() { Some(with_word(docx)) } else { None };
    if let Some(Ok(p)) = word {
        return Ok(p);
    }
    match (libreoffice(), word) {
        (Some(lo), _) => {
            with_libreoffice(&lo, docx, dir).map_err(|e| format!("LibreOffice could not make the PDF: {e}"))
        }
        // Word is there but could not: say why.
        (None, Some(Err(e))) => Err(format!("Word could not make the PDF: {e}")),
        (None, _) => Err(NO_CONVERTER.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_urls() {
        assert_eq!(file_url(Path::new("/tmp/a b")), "file:///tmp/a%20b");
        assert_eq!(file_url(Path::new("C:\\Users\\x")), "file:///C:/Users/x");
    }

    /// With LibreOffice here, a Word file becomes a PDF.
    #[test]
    fn libreoffice_makes_a_pdf() {
        let Some(lo) = libreoffice() else { return };
        let dir = std::env::temp_dir().join(format!("episco-pdf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let doc = episco_core::bulletin::Doc {
            kind: episco_core::bulletin::DocKind::Script,
            cover: episco_core::bulletin::Cover::plain("A Test"),
            entries: vec![],
            back: None,
        };
        let docx = dir.join("t.docx");
        std::fs::write(&docx, episco_core::docx::to_docx_for_pdf(&doc).unwrap()).unwrap();
        let pdf = with_libreoffice(&lo, &docx, &dir).unwrap();
        assert!(std::fs::read(pdf).unwrap().starts_with(b"%PDF"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
