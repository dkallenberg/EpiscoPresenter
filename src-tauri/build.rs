use std::path::Path;

fn main() {
    tauri_build::build();
    pack_pages();
}

/// Packs the app's pages (`ui/`) and icons into this package's `OUT_DIR`
/// once, here, before any program is built.
///
/// Both programs (`episco-presenter` and `EpiscoBulletin`) embed the pages
/// with `tauri::generate_context!`, which compresses each file into the
/// package's one `OUT_DIR` unless a copy is already there. Cargo builds the
/// two programs at the same time, so one could find a copy the other had
/// only just created and embed it empty: the Mac release of 0.2.7 had no
/// PDF reader (`vendor/pdfjs/pdf.worker.min.mjs`, the largest file) in its
/// Apple-silicon half, so the app served its start page in its place and
/// the announcements deck couldn't be shown. With every copy made here,
/// the programs only read them.
fn pack_pages() {
    // Again whenever a page or icon changes, so a changed file is packed
    // here too, not by the two programs at once.
    println!("cargo:rerun-if-changed=../ui");
    println!("cargo:rerun-if-changed=icons");
    for config in ["tauri.conf.json", "bulletin/tauri.conf.json"] {
        if let Err(e) = pack(Path::new(config)) {
            // The programs still pack anything missing themselves.
            println!("cargo:warning=couldn't pack the pages for {config} ahead of the build: {e}");
        }
    }
}

fn pack(config: &Path) -> Result<(), String> {
    // As `generate_context!` reads it (with the CLI's `--config` merged in).
    let (config, config_parent) = tauri_codegen::get_config(config).map_err(|e| e.to_string())?;
    tauri_codegen::context_codegen(tauri_codegen::ContextData {
        dev: std::env::var_os("DEP_TAURI_DEV").is_some_and(|v| v == "true"),
        config,
        config_parent,
        root: quote::quote!(::tauri),
        capabilities: None,
        assets: None,
        test: false,
    })
    .map(drop)
    .map_err(|e| e.to_string())
}
