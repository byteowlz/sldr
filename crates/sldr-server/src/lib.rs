//! sldr-server - HTTP API for sldr
//!
//! Two ways to serve, matching ADR-0009 (studio is an API-first satellite;
//! Oqto is a client):
//!
//! - [`router`] — the raw API routes, no auth. Mount this into a host that
//!   already authenticates (e.g. Oqto's backend behind its own middleware).
//! - [`app`] — the standalone application: `router` plus an unauthenticated
//!   `/health` probe and an optional Bearer-token guard. Used by the
//!   `sldr-server` binary on a Tailscale-only deployment.

pub mod access;
mod decks;
mod editing;
pub mod export;
pub mod models;
pub mod preview;
mod proposals;
pub mod routes;
pub mod tls;
pub mod state;

use std::path::PathBuf;

use axum::middleware;
use axum::routing::get;
use axum::{Json, Router};
use tower_http::services::{ServeDir, ServeFile};

pub use routes::router;
pub use state::SldrState;

/// Standalone serve configuration.
#[derive(Clone, Default)]
pub struct ServeOptions {
    /// Bearer token with full edit rights (`SLDR_API_TOKEN`). With no token
    /// of any role the API is unauthenticated: only for a trusted local box.
    /// Oqto's `authFetch` sends `Authorization: Bearer <token>`, so the studio
    /// plugs in with no adapter (ADR-0009; light token, Tailscale-only).
    pub token: Option<String>,
    /// Token for colleagues who assemble and download decks but must not
    /// change slides, media, flavors or layouts (`SLDR_ASSEMBLE_TOKEN`).
    pub assemble_token: Option<String>,
    /// Read-only token: browse, preview, download (`SLDR_VIEW_TOKEN`).
    pub view_token: Option<String>,
    /// Directory of the built studio frontend (`studio/dist`). When set, it is
    /// served at `/` with SPA fallback; the API lives under `/api`. When `None`,
    /// only the API is served (the Oqto-mount path provides its own UI).
    pub studio_dir: Option<PathBuf>,
}

/// Build the standalone application: the API under `/api` (with an open
/// `/api/health`, the caller's `/api/session` and role checks when tokens are
/// configured), and, when configured, the studio SPA at `/`.
pub fn app(state: SldrState, opts: ServeOptions) -> Router {
    // Uploads are raw bodies; allow phone photos and short clips.
    let mut api = router(state)
        .route("/session", get(access::session))
        .layer(axum::extract::DefaultBodyLimit::max(200 * 1024 * 1024));
    let tokens = access::Tokens { edit: opts.token, assemble: opts.assemble_token, view: opts.view_token };
    if !tokens.is_empty() {
        api = api.layer(middleware::from_fn_with_state(tokens, access::require_role));
    }
    // `/health` stays outside the auth layer so a monitor (or Oqto) can probe
    // liveness without the token.
    let api = Router::new().route("/health", get(health)).merge(api);

    let mut app = Router::new().nest("/api", api);
    if let Some(dir) = opts.studio_dir {
        // Serve the SPA, falling back to index.html so client-side routes work.
        let index = dir.join("index.html");
        app = app.fallback_service(ServeDir::new(dir).not_found_service(ServeFile::new(index)));
    }
    app
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "ok": true,
        "service": "sldr-server",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}
