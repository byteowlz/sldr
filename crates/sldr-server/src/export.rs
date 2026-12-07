//! Downloading a deck as PDF or PowerPoint (`GET /export/{playlist}`).
//!
//! The server runs the same `sldr export` a user would run, so a download is
//! byte-for-byte what the CLI produces and inherits its fidelity rules: PDF
//! needs an installed Chrome, PowerPoint is the native editable export with
//! reported losses allowed (`--allow-lossy`). The loss summary travels back
//! in the `X-Sldr-Fidelity` header (counts per disposition) so the UI can say
//! what became a picture, instead of the download hiding it.
//!
//! Exports are heavy (a headless browser per deck), so at most two run at
//! once; the rest wait. Each one is killed after five minutes.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::extract::{Path as AxumPath, Query, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use serde::Deserialize;
use tokio::sync::Semaphore;

use crate::routes::ApiError;
use crate::state::SldrState;

/// How the server reaches the `sldr` CLI for exports.
#[derive(Clone)]
pub struct Exporter {
    /// The `sldr` binary. `SLDR_BIN`, else the `sldr` beside this server
    /// binary (release archives ship both), else `sldr` on `PATH`.
    pub bin: PathBuf,
    permits: Arc<Semaphore>,
    timeout: Duration,
}

impl Exporter {
    #[must_use]
    pub fn new(bin: PathBuf) -> Self {
        Self { bin, permits: Arc::new(Semaphore::new(2)), timeout: Duration::from_secs(300) }
    }

    #[must_use]
    pub fn discover() -> Self {
        if let Some(bin) = std::env::var_os("SLDR_BIN").filter(|b| !b.is_empty()) {
            return Self::new(PathBuf::from(bin));
        }
        let sibling = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join(format!("sldr{}", std::env::consts::EXE_SUFFIX))))
            .filter(|p| p.is_file());
        Self::new(sibling.unwrap_or_else(|| PathBuf::from("sldr")))
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct ExportQuery {
    format: String,
    #[serde(default)]
    flavor: Option<String>,
    #[serde(default)]
    lang: Option<String>,
}

/// A name that stays one path segment and one CLI argument.
fn plain_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 120
        && !s.starts_with(['.', '-'])
        && s.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' '))
}

fn bad(message: impl Into<String>) -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, message)
}

pub(crate) async fn export_deck(
    State(state): State<SldrState>,
    AxumPath(playlist): AxumPath<String>,
    Query(q): Query<ExportQuery>,
) -> Result<Response, ApiError> {
    let (ext, mime) = match q.format.as_str() {
        "pdf" => ("pdf", "application/pdf"),
        "pptx" => ("pptx", "application/vnd.openxmlformats-officedocument.presentationml.presentation"),
        other => return Err(bad(format!("format must be pdf or pptx, not {other:?}"))),
    };
    if !plain_name(&playlist) {
        return Err(bad("invalid deck name"));
    }
    if !state.config.playlist_dir().join(format!("{playlist}.toml")).is_file() {
        return Err(ApiError::new(StatusCode::NOT_FOUND, format!("Deck not found: {playlist}")));
    }
    let flavor = q.flavor.filter(|f| !f.is_empty());
    if flavor.as_deref().is_some_and(|f| !plain_name(f)) {
        return Err(bad("invalid flavor name"));
    }
    let lang = q.lang.filter(|l| !l.is_empty());
    if lang.as_deref().is_some_and(|l| l.len() > 12 || !l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) {
        return Err(bad("invalid language"));
    }

    let dir = tempfile::tempdir().map_err(|e| internal(format!("no temporary folder: {e}")))?;
    let out = dir.path().join(format!("deck.{ext}"));
    let report = dir.path().join("report.json");
    let mut cmd = tokio::process::Command::new(&state.exporter.bin);
    cmd.arg("export").arg(&playlist).arg("--format").arg(ext).arg("-o").arg(&out);
    if let Some(f) = &flavor {
        cmd.arg("--flavor").arg(f);
    }
    if let Some(l) = &lang {
        cmd.arg("--lang").arg(l);
    }
    if ext == "pptx" {
        cmd.arg("--allow-lossy").arg("--report-json").arg(&report);
    }
    cmd.stdin(std::process::Stdio::null()).kill_on_drop(true);

    let _permit = state.exporter.permits.acquire().await.map_err(|_| internal("export queue closed"))?;
    let output = tokio::time::timeout(state.exporter.timeout, cmd.output())
        .await
        .map_err(|_| internal("the export took longer than five minutes and was stopped"))?
        .map_err(|e| internal(format!("could not run {}: {e}", state.exporter.bin.display())))?;
    if !output.status.success() || !out.is_file() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail: Vec<&str> = stderr.lines().rev().filter(|l| !l.trim().is_empty()).take(6).collect();
        let reason = tail.into_iter().rev().collect::<Vec<_>>().join("\n");
        return Err(internal(format!("{ext} export failed: {reason}")));
    }
    let bytes = tokio::fs::read(&out).await.map_err(|e| internal(format!("export produced no file: {e}")))?;

    let file_name: String = playlist.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '_' }).collect();
    let suffix = lang.map(|l| format!(".{l}")).unwrap_or_default();
    let mut response = Response::new(Body::from(bytes));
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(mime));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Ok(v) = HeaderValue::from_str(&format!("attachment; filename=\"{file_name}{suffix}.{ext}\"")) {
        headers.insert(header::CONTENT_DISPOSITION, v);
    }
    if let Some(summary) = fidelity_summary(&report) {
        if let Ok(v) = HeaderValue::from_str(&summary) {
            headers.insert("x-sldr-fidelity", v);
        }
    }
    Ok(response)
}

fn internal(message: impl Into<String>) -> ApiError {
    ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, message)
}

/// Counts per reported disposition, e.g. `{"baked":2,"converted":14}`.
fn fidelity_summary(report: &std::path::Path) -> Option<String> {
    let json: serde_json::Value = serde_json::from_slice(&std::fs::read(report).ok()?).ok()?;
    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    for finding in json.get("findings")?.as_array()? {
        if let Some(d) = finding.get("disposition").and_then(|d| d.as_str()) {
            *counts.entry(d.to_string()).or_default() += 1;
        }
    }
    serde_json::to_string(&counts).ok()
}
