//! The tablet remote: a small web app the sync server hands to any browser
//! on the network (`http://<sanctuary computer>:7878/`).
//!
//! It is plain HTML, CSS and JavaScript compiled into the app, so the
//! tablet needs nothing installed. The page connects back to the same
//! server's `/ws` as a [`ClientRole::Remote`](crate::ClientRole::Remote)
//! client (or a [`ClientRole::Monitor`](crate::ClientRole::Monitor) when set
//! to view only) and speaks the ordinary [`protocol`](crate::protocol).
//!
//! The announcements deck is shown as pictures: the page fetches the loaded
//! service's deck as a PDF from [`DECK_PATH`] (see
//! [`SyncHub::set_deck_source`](crate::SyncHub::set_deck_source)) and draws
//! its pages with pdf.js, the same copy the desktop app uses.

use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;

/// Where the remote's files are served.
pub const REMOTE_PATH: &str = "/";
/// The loaded service's announcements deck, as a PDF.
pub const DECK_PATH: &str = "/deck.pdf";

const INDEX: &str = include_str!("../remote/index.html");
const SCRIPT: &str = include_str!("../remote/remote.js");
const STYLE: &str = include_str!("../remote/remote.css");
const MANIFEST: &str = include_str!("../remote/manifest.webmanifest");
const ICON: &str = include_str!("../remote/icon.svg");
// pdf.js, from the desktop app's own copy.
const PDFJS: &str = include_str!("../../../ui/vendor/pdfjs/pdf.min.mjs");
const PDFJS_WORKER: &str = include_str!("../../../ui/vendor/pdfjs/pdf.worker.min.mjs");

/// The remote's files, by path: `(path, content type, body)`.
const FILES: [(&str, &str, &str); 8] = [
    ("/", "text/html; charset=utf-8", INDEX),
    ("/remote", "text/html; charset=utf-8", INDEX),
    ("/remote.js", "text/javascript; charset=utf-8", SCRIPT),
    ("/remote.css", "text/css; charset=utf-8", STYLE),
    ("/manifest.webmanifest", "application/manifest+json", MANIFEST),
    ("/icon.svg", "image/svg+xml", ICON),
    ("/pdf.min.mjs", "text/javascript; charset=utf-8", PDFJS),
    ("/pdf.worker.min.mjs", "text/javascript; charset=utf-8", PDFJS_WORKER),
];

/// The routes serving the remote's files. Merged into
/// [`SyncHub::router`](crate::SyncHub::router).
pub fn router<S: Clone + Send + Sync + 'static>() -> Router<S> {
    FILES.iter().fold(Router::new(), |r, &(path, kind, body)| {
        let tag = etag(body);
        r.route(path, get(move |headers: HeaderMap| file(headers, kind, body, tag.clone())))
    })
}

/// A file's version: a hash of what it holds.
pub(crate) fn etag(body: impl AsRef<[u8]>) -> String {
    // FNV-1a.
    let hash = body
        .as_ref()
        .iter()
        .copied()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("\"{hash:016x}\"")
}

async fn file(headers: HeaderMap, kind: &'static str, body: &'static str, tag: String) -> Response {
    // The tablet asks each time whether a file changed (a new version of
    // the app brings a new remote) and downloads it only if it did.
    let cache = [(header::CACHE_CONTROL, "no-cache".to_string()), (header::ETAG, tag.clone())];
    if headers.get(header::IF_NONE_MATCH).is_some_and(|v| v.as_bytes() == tag.as_bytes()) {
        return (StatusCode::NOT_MODIFIED, cache).into_response();
    }
    (StatusCode::OK, cache, [(header::CONTENT_TYPE, kind)], body).into_response()
}

/// The address a tablet opens for the sync server at `host:port`, with the
/// access token when the server needs one (so a QR code or a link carries
/// everything).
pub fn remote_url(host: &str, port: u16, token: Option<&str>) -> String {
    let host = if host.contains(':') && !host.starts_with('[') { format!("[{host}]") } else { host.to_string() };
    let port = if port == 80 { String::new() } else { format!(":{port}") };
    match token {
        Some(t) if !t.is_empty() => format!("http://{host}{port}/?token={}", encode(t)),
        _ => format!("http://{host}{port}/"),
    }
}

/// Percent-encodes everything but unreserved characters.
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        assert_eq!(remote_url("192.168.1.20", 7878, None), "http://192.168.1.20:7878/");
        assert_eq!(remote_url("192.168.1.20", 7878, Some("")), "http://192.168.1.20:7878/");
        assert_eq!(remote_url("mac.local", 80, Some("a b&c")), "http://mac.local/?token=a%20b%26c");
        assert_eq!(remote_url("fe80::1", 7878, None), "http://[fe80::1]:7878/");
    }

    #[test]
    fn the_page_loads_its_own_files() {
        for f in ["/remote.js", "/remote.css", "/manifest.webmanifest", "/icon.svg"] {
            assert!(INDEX.contains(&f[1..]), "index.html does not load {f}");
        }
    }
}
