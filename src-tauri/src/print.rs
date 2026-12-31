//! "Print pages" (a trial): a window with the bulletin on its real pages
//! (ui/print.html), and a PDF of those same pages, made by the web view that
//! draws them. Neither Word nor LibreOffice is needed, and what is on the
//! screen is what is printed.
//!
//! While the PDF is made the window shows the pages alone, one under another
//! from its top left corner (print.css, `.saving`).

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use episco_core::booklet;
use episco_core::bulletin::{BulletinFit, DocKind};
use episco_core::docx::Fitted;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::engine::Engine;

type CmdResult<T> = Result<T, String>;

const LABEL: &str = "print";

/// How long the web view may take (for a page, on a Mac).
const TIMEOUT: Duration = Duration::from_secs(60);

/// What the window is opened for: to save the pages at once, or to choose how
/// many there are.
#[derive(Clone, Copy, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenFor {
    Word,
    Pdf,
    Fit,
}

/// Opens the window of the bulletin's pages (or brings it to the front).
#[tauri::command]
pub async fn print_open(app: AppHandle, open_for: Option<OpenFor>) -> CmdResult<()> {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.unminimize();
        if let Some(f) = open_for {
            let _ = w.emit("episco://print-for", f);
        }
        return w.set_focus().map_err(|e| e.to_string());
    }
    let page = match open_for {
        None => "print.html",
        Some(OpenFor::Word) => "print.html?for=word",
        Some(OpenFor::Pdf) => "print.html?for=pdf",
        Some(OpenFor::Fit) => "print.html?for=fit",
    };
    let window = WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App(page.into()))
        .title("Print pages (trial)")
        .inner_size(1450.0, 950.0)
        .min_inner_size(600.0, 400.0)
        .build()
        .map_err(|e| e.to_string())?;
    // It belongs to the main window: closed with it, so the app can quit.
    if let Some(control) = app.get_webview_window("control") {
        control.on_window_event(move |e| {
            if matches!(e, tauri::WindowEvent::Destroyed) {
                let _ = window.close();
            }
        });
    }
    Ok(())
}

/// Asks where to save the PDF. `None` if cancelled.
#[tauri::command]
pub async fn print_pick(app: AppHandle, engine: State<'_, Engine>) -> CmdResult<Option<PathBuf>> {
    let service = engine.service().ok_or("no service is open")?;
    let dir = crate::storage::data_dir(&app, "bulletins")?;
    let _ = std::fs::create_dir_all(&dir);
    let name = format!("{} (booklet, trial).pdf", crate::bulletin::file_stem(&service, DocKind::Bulletin));
    Ok(crate::commands::pick_save_path(&app, "PDF", "pdf", &name, Some(&dir)))
}

/// Asks for a picture for a blank page, and keeps it in the parish library.
/// `None` if cancelled.
#[tauri::command]
pub async fn print_pick_art(app: AppHandle) -> CmdResult<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app
        .dialog()
        .file()
        .set_title("Choose a picture for a blank page")
        .add_filter("Picture", &["png", "jpg", "jpeg", "PNG", "JPG", "JPEG"])
        .blocking_pick_file();
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else { return Ok(None) };
    let root = crate::storage::local_root(&app)?;
    let path = crate::bulletin::into_library(&root, &path)?.to_string_lossy().into_owned();
    crate::sync::soon();
    Ok(Some(episco_core::portable::to_portable(&path, &root).unwrap_or(path)))
}

/// Keeps with the service how its bulletin is made to fit its pages.
#[tauri::command]
pub fn print_set_fit(engine: State<'_, Engine>, fit: BulletinFit) -> CmdResult<()> {
    engine.edit_service(|s| {
        s.bulletin_fit = (fit != BulletinFit::default()).then_some(fit);
        s.modified = true;
        Ok(())
    })
}

/// Saves the bulletin as a Word file with the window's pages (asking where),
/// and opens it. Returns the path, or `None` if cancelled.
#[tauri::command]
pub async fn print_word(app: AppHandle, engine: State<'_, Engine>, mut fitted: Fitted) -> CmdResult<Option<PathBuf>> {
    let service = engine.service().ok_or("no service is open")?;
    let doc = crate::bulletin::build(&app, &engine, DocKind::Bulletin)?;
    for art in &mut fitted.art {
        if let Some(p) = episco_core::portable::resolve(&art.to_string_lossy(), service.library_root.as_deref()) {
            *art = p;
        }
    }
    let bytes = episco_core::docx::to_docx_fitted(&doc, &fitted, &crate::bulletin::font_files(&app))?;
    let dir = crate::storage::data_dir(&app, "bulletins")?;
    let _ = std::fs::create_dir_all(&dir);
    let name = format!("{}.docx", crate::bulletin::file_stem(&service, DocKind::Bulletin));
    let Some(path) = crate::commands::pick_save_path(&app, "Word document", "docx", &name, Some(&dir)) else {
        return Ok(None);
    };
    std::fs::write(&path, bytes).map_err(|e| format!("could not save {}: {e}", path.display()))?;
    crate::bulletin::open_file(&path);
    Ok(Some(path))
}

/// Saves the window's pages, each `width` × `height` CSS pixels, as a
/// booklet, and opens it.
#[tauri::command]
pub async fn print_save(
    window: WebviewWindow,
    path: PathBuf,
    pages: u32,
    width: u32,
    height: u32,
    back_last: bool,
) -> CmdResult<()> {
    if window.label() != LABEL || pages == 0 || !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
        return Err("there are no pages to save".into());
    }
    let (tx, rx) = mpsc::channel();
    // Waits for the web view, which works on the main thread.
    std::thread::spawn(move || {
        let made = (|| {
            let pdf = pages_pdf(&window, pages, width, height)?;
            let made = booklet::page_count(&pdf)?;
            if made != pages as usize {
                return Err(format!("the PDF came out with {made} pages, not the {pages} shown"));
            }
            let sheets = booklet::impose(&pdf, back_last)?;
            std::fs::write(&path, sheets).map_err(|e| format!("could not save {}: {e}", path.display()))?;
            crate::bulletin::open_file(&path);
            Ok(())
        })();
        let _ = tx.send(made);
    });
    tauri::async_runtime::spawn_blocking(move || rx.recv().map_err(|e| e.to_string())?)
        .await
        .map_err(|e| e.to_string())?
}

/// Runs `start` with the web view on the main thread and waits for what it
/// sends back.
fn with_view<T: Send + 'static>(
    window: &WebviewWindow,
    start: impl FnOnce(tauri::webview::PlatformWebview, mpsc::Sender<CmdResult<T>>) + Send + 'static,
) -> CmdResult<T> {
    let (tx, rx) = mpsc::channel();
    window.with_webview(move |view| start(view, tx)).map_err(|e| e.to_string())?;
    rx.recv_timeout(TIMEOUT).map_err(|_| "making the PDF took too long".to_string())?
}

/// The Mac: a PDF of each page's part of the window, put together. WebKit
/// makes a CSS pixel a point; a printed one is ¾ of a point.
#[cfg(target_os = "macos")]
fn pages_pdf(window: &WebviewWindow, pages: u32, width: u32, height: u32) -> CmdResult<Vec<u8>> {
    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_foundation::{NSData, NSError};
    use objc2_web_kit::{WKPDFConfiguration, WKWebView};

    let mut parts = Vec::new();
    for i in 0..pages {
        let rect =
            CGRect::new(CGPoint::new(0.0, f64::from(i * height)), CGSize::new(f64::from(width), f64::from(height)));
        parts.push(with_view(window, move |view, tx| {
            let Some(main) = MainThreadMarker::new() else {
                let _ = tx.send(Err("not on the main thread".into()));
                return;
            };
            let done = RcBlock::new(move |data: *mut NSData, error: *mut NSError| {
                // SAFETY: WebKit passes the data or the error, or null.
                let made = unsafe {
                    match (data.as_ref(), error.as_ref()) {
                        (Some(d), _) => Ok(d.to_vec()),
                        (None, Some(e)) => Err(e.localizedDescription().to_string()),
                        (None, None) => Err("the Mac made no PDF".into()),
                    }
                };
                let _ = tx.send(made);
            });
            // SAFETY: Tauri's web view is a WKWebView, alive during this call,
            // on the main thread.
            unsafe {
                let config = WKPDFConfiguration::new(main);
                config.setRect(rect);
                let web: &WKWebView = &*view.inner().cast();
                web.createPDFWithConfiguration_completionHandler(Some(&config), &done);
            }
        })?);
    }
    booklet::join(&parts, 0.75)
}

/// Windows: printed to a PDF by WebView2 (print.css gives each page its own).
#[cfg(windows)]
fn pages_pdf(window: &WebviewWindow, _pages: u32, width: u32, height: u32) -> CmdResult<Vec<u8>> {
    use base64::Engine as _;
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use windows_core::HSTRING;

    let options = serde_json::json!({
        "printBackground": true, "displayHeaderFooter": false, "scale": 1,
        "paperWidth": f64::from(width) / 96.0, "paperHeight": f64::from(height) / 96.0,
        "marginTop": 0, "marginBottom": 0, "marginLeft": 0, "marginRight": 0,
    });
    let answer: String = with_view(window, move |view, tx| {
        let failed = tx.clone();
        let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, json| {
            let _ = tx.send(result.map(|_| json).map_err(|e| e.to_string()));
            Ok(())
        }));
        // SAFETY: the web view is alive during this call, on its own thread.
        let started = unsafe {
            view.controller().CoreWebView2().and_then(|web| {
                web.CallDevToolsProtocolMethod(
                    &HSTRING::from("Page.printToPDF"),
                    &HSTRING::from(options.to_string()),
                    &done,
                )
            })
        };
        if let Err(e) = started {
            let _ = failed.send(Err(e.to_string()));
        }
    })?;
    let answer: serde_json::Value = serde_json::from_str(&answer).map_err(|e| e.to_string())?;
    let data = answer["data"].as_str().ok_or("Windows made no PDF")?;
    base64::engine::general_purpose::STANDARD.decode(data).map_err(|e| e.to_string())
}

/// Linux: WebKitGTK's own printing, to a file.
#[cfg(target_os = "linux")]
fn pages_pdf(window: &WebviewWindow, _pages: u32, width: u32, height: u32) -> CmdResult<Vec<u8>> {
    use webkit2gtk::PrintOperationExt;

    let file = std::env::temp_dir().join(format!("episco-print-{}.pdf", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let uri = format!("file://{}", file.display());
    with_view(window, move |view, tx| {
        let (w, h) = (f64::from(width) * 0.75, f64::from(height) * 0.75);
        let setup = gtk::PageSetup::new();
        setup.set_paper_size(&gtk::PaperSize::new_custom("bulletin", "Bulletin", w, h, gtk::Unit::Points));
        for set in [
            gtk::PageSetup::set_top_margin,
            gtk::PageSetup::set_bottom_margin,
            gtk::PageSetup::set_left_margin,
            gtk::PageSetup::set_right_margin,
        ] {
            set(&setup, 0.0, gtk::Unit::Points);
        }
        let settings = gtk::PrintSettings::new();
        settings.set_printer("Print to File");
        settings.set("output-file-format", Some("pdf"));
        settings.set("output-uri", Some(&uri));
        let print = webkit2gtk::PrintOperation::new(&view.inner());
        print.set_page_setup(&setup);
        print.set_print_settings(&settings);
        let failed = tx.clone();
        print.connect_failed(move |_, e| {
            let _ = failed.send(Err(e.to_string()));
        });
        // (Kept until it is done.)
        let keep = std::cell::RefCell::new(Some(print.clone()));
        print.connect_finished(move |_| {
            let _ = tx.send(Ok(()));
            keep.borrow_mut().take();
        });
        print.print();
    })?;
    let pdf = std::fs::read(&file).map_err(|e| format!("could not read the PDF: {e}"));
    let _ = std::fs::remove_file(&file);
    pdf
}
