//! Serves the example service with the tablet remote, without the desktop
//! app: for working on the remote in a browser.
//!
//! ```bash
//! cargo run -p episco-sync --example remote
//! ```
//!
//! then open <http://127.0.0.1:7878/> (or this computer's address from a
//! tablet). `EPISCO_TOKEN=…` makes it ask for an access code;
//! `EPISCO_DECK=slides.pdf` shows that PDF as the announcements deck.

use std::net::SocketAddr;

use episco_core::Service;
use episco_sync::{remote_url, HubConfig, SyncHub, DEFAULT_SYNC_PORT};

#[tokio::main]
async fn main() {
    let plan = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/service.toml");
    let loaded = Service::load_plan(plan).expect("the example service loads");
    let token = std::env::var("EPISCO_TOKEN").ok().filter(|t| !t.is_empty());
    let hub = SyncHub::new(HubConfig { server_name: "Example sanctuary computer".into(), access_token: token.clone() });
    hub.load_service(Some(loaded.service));
    if let Some(pdf) = std::env::var_os("EPISCO_DECK") {
        hub.set_deck_source(std::sync::Arc::new(move |_url: &str| std::fs::read(&pdf).ok()));
    }
    let port = std::env::var("EPISCO_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(DEFAULT_SYNC_PORT);
    let server = hub.serve(SocketAddr::from(([0, 0, 0, 0], port))).await.expect("the port is free");
    println!("Tablet remote: {}", remote_url("127.0.0.1", server.local_addr().port(), token.as_deref()));
    println!("Press Ctrl-C to stop.");
    let _ = tokio::signal::ctrl_c().await;
    server.shutdown().await;
}
