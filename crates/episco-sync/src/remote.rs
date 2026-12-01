//! The tablet remote: a small web app the sync server hands to any browser
//! on the network (`http://<sanctuary computer>:7878/`).
//!
//! It is plain HTML, CSS and JavaScript compiled into the app, so the
//! tablet needs nothing installed. The page connects back to the same
//! server's `/ws` as a [`ClientRole::Remote`](crate::ClientRole::Remote)
//! client (or a [`ClientRole::Monitor`](crate::ClientRole::Monitor) when set
//! to view only) and speaks the ordinary [`protocol`](crate::protocol).

use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;

/// Where the remote's files are served.
pub const REMOTE_PATH: &str = "/";

const INDEX: &str = include_str!("../remote/index.html");
const SCRIPT: &str = include_str!("../remote/remote.js");
const STYLE: &str = include_str!("../remote/remote.css");
const MANIFEST: &str = include_str!("../remote/manifest.webmanifest");
const ICON: &str = include_str!("../remote/icon.svg");

/// The remote's files, by path: `(path, content type, body)`.
const FILES: [(&str, &str, &str); 6] = [
    ("/", "text/html; charset=utf-8", INDEX),
    ("/remote", "text/html; charset=utf-8", INDEX),
    ("/remote.js", "text/javascript; charset=utf-8", SCRIPT),
    ("/remote.css", "text/css; charset=utf-8", STYLE),
    ("/manifest.webmanifest", "application/manifest+json", MANIFEST),
    ("/icon.svg", "image/svg+xml", ICON),
];

/// The routes serving the remote's files. Merged into
/// [`SyncHub::router`](crate::SyncHub::router).
pub fn router<S: Clone + Send + Sync + 'static>() -> Router<S> {
    FILES.iter().fold(Router::new(), |r, &(path, kind, body)| r.route(path, get(move || file(kind, body))))
}

async fn file(kind: &'static str, body: &'static str) -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, kind),
            // A new version of the app brings a new remote: the tablet asks
            // each time (the files are small and on the local network).
            (header::CACHE_CONTROL, "no-cache"),
        ],
        body,
    )
        .into_response()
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
