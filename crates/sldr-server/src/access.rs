//! Who may do what on a shared Studio (standalone serving only).
//!
//! Three optional bearer tokens, one per role, so the library can be shared
//! without handing everyone the right to change it:
//!
//! - `view` browses, previews and downloads (PDF/PPTX): read-only;
//! - `assemble` also creates and saves decks and builds them, but cannot
//!   change slides, media, flavors or layouts;
//! - `edit` may do everything (the existing `SLDR_API_TOKEN`).
//!
//! Tokens are shared secrets per role, not personal accounts: anyone holding
//! a token acts with its role, and nothing records who did what. That matches
//! the existing light, tailnet-only model (ADR-0009); it is not public auth.

use axum::extract::{Request, State};
use axum::http::{header::AUTHORIZATION, Method, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use axum::{Extension, Json};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    View,
    Assemble,
    Edit,
}

/// The configured tokens. Empty means the API is unauthenticated.
#[derive(Clone, Default)]
pub struct Tokens {
    pub edit: Option<String>,
    pub assemble: Option<String>,
    pub view: Option<String>,
}

impl Tokens {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.edit.is_none() && self.assemble.is_none() && self.view.is_none()
    }

    fn role_of(&self, presented: &str) -> Option<Role> {
        // Highest role first, so a token reused for two roles grants the higher.
        [(Role::Edit, &self.edit), (Role::Assemble, &self.assemble), (Role::View, &self.view)]
            .into_iter()
            .find(|(_, t)| t.as_deref() == Some(presented))
            .map(|(role, _)| role)
    }
}

/// Whether `role` may call `method path` (path relative to the API root).
#[must_use]
pub fn allows(role: Role, method: &Method, path: &str) -> bool {
    let path = path.strip_prefix("/api").unwrap_or(path);
    if role == Role::Edit || method == Method::GET || method == Method::HEAD {
        return true;
    }
    if role == Role::View {
        return false;
    }
    // Assemble: decks only. A deck is a list of references; saving one never
    // changes a slide another deck uses.
    (path == "/playlists" && method == Method::POST)
        || (path.starts_with("/playlists/") && !path[11..].contains('/') && method == Method::PUT)
        || (path == "/build" && method == Method::POST)
        || (path.starts_with("/decks/") && path.ends_with("/about") && method == Method::PUT)
        // Proposals only change deck facts so far; a kind that edits slides
        // must require the edit role when keeping it.
        || (path == "/proposals" && method == Method::POST)
        || (path.starts_with("/proposals/") && (path.ends_with("/keep") || path.ends_with("/revert")) && method == Method::POST)
}

fn presented(req: &Request) -> Option<String> {
    let header = req
        .headers()
        .get(AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .map(str::to_string);
    // Iframes and download links can't set headers, so also accept `?token=`.
    header.or_else(|| {
        req.uri()
            .query()
            .and_then(|q| q.split('&').find_map(|kv| kv.strip_prefix("token=")))
            .map(percent_decode)
    })
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match (bytes[i], bytes.get(i + 1..i + 3)) {
            (b'%', Some(hex)) => match std::str::from_utf8(hex).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                Some(b) => {
                    out.push(b);
                    i += 3;
                    continue;
                }
                None => out.push(b'%'),
            },
            (b'+', _) => out.push(b' '),
            (b, _) => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Authenticate, then authorize by role. 401 for an unknown token, 403 for a
/// known token whose role may not make this call.
pub async fn require_role(State(tokens): State<Tokens>, mut req: Request, next: Next) -> Result<Response, StatusCode> {
    let role = presented(&req).and_then(|t| tokens.role_of(&t)).ok_or(StatusCode::UNAUTHORIZED)?;
    if !allows(role, req.method(), req.uri().path()) {
        return Err(StatusCode::FORBIDDEN);
    }
    req.extensions_mut().insert(role);
    Ok(next.run(req).await)
}

#[derive(Serialize)]
pub struct Session {
    pub role: Role,
    /// Whether the server checks tokens at all.
    pub authenticated: bool,
    pub version: &'static str,
}

/// `GET /session`: the caller's role, so the Studio can hide what it may not do.
pub async fn session(role: Option<Extension<Role>>) -> Json<Session> {
    Json(Session {
        role: role.map_or(Role::Edit, |Extension(r)| r),
        authenticated: role.is_some(),
        version: env!("CARGO_PKG_VERSION"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::{ensure, Result};

    #[test]
    fn roles_allow_only_their_calls() -> Result<()> {
        let (get, post, put, delete) = (Method::GET, Method::POST, Method::PUT, Method::DELETE);
        for path in ["/slides", "/export/deck", "/preview/slide"] {
            ensure!(allows(Role::View, &get, path), "view reads {path}");
        }
        for (method, path) in [(&put, "/slides/a"), (&post, "/playlists"), (&put, "/slides/a/zones/content"), (&delete, "/media/x.png")] {
            ensure!(!allows(Role::View, method, path), "view must not {method} {path}");
        }
        for (method, path) in [(&post, "/playlists"), (&put, "/playlists/q3"), (&post, "/build"), (&put, "/api/playlists/q3"), (&put, "/decks/q3/about")] {
            ensure!(allows(Role::Assemble, method, path), "assemble may {method} {path}");
        }
        for (method, path) in [(&put, "/slides/a"), (&put, "/slides/a/zones/content"), (&put, "/flavors/x"), (&put, "/media"), (&put, "/playlists/q3/extra"), (&post, "/scaffolds/x/edit")] {
            ensure!(!allows(Role::Assemble, method, path), "assemble must not {method} {path}");
        }
        ensure!(allows(Role::Edit, &delete, "/media/x.png"));
        Ok(())
    }

    #[test]
    fn tokens_map_to_roles_and_decode() -> Result<()> {
        let t = Tokens { edit: Some("e".into()), assemble: Some("a b".into()), view: Some("v".into()) };
        ensure!(t.role_of("e") == Some(Role::Edit) && t.role_of("v") == Some(Role::View));
        ensure!(t.role_of(&percent_decode("a%20b")) == Some(Role::Assemble));
        ensure!(t.role_of("x").is_none() && t.role_of("").is_none());
        Ok(())
    }
}
