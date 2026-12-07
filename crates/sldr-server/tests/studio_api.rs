//! The shared-Studio routes: editing a region from the preview, downloading
//! a deck, and role-limited tokens. Synthetic library in a temp dir; exports
//! run a fake `sldr` script, never a browser.
use std::path::Path;

use anyhow::{ensure, Context, Result};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use axum::Router;
use sldr_server::{app, ServeOptions, SldrState};
use tower::ServiceExt;

const SLIDE: &str = "---\ntitle: Hello\nlayout: framed\nlang: en\ntranslations:\n  de:\n    title: Hallo\n---\n::lang:en::\nEnglish body text\n::lang:de::\nDeutscher Text\n";

fn library(root: &Path) -> Result<SldrState> {
    let lib = root.join("library");
    for dir in ["slides", "playlists", "flavors/probe", "layouts", "scaffolds", "out"] {
        std::fs::create_dir_all(lib.join(dir))?;
    }
    std::fs::write(lib.join("slides/intro.md"), SLIDE)?;
    std::fs::write(lib.join("playlists/deck.toml"), "name = \"deck\"\nslides = [\"intro\"]\n")?;
    std::fs::write(
        lib.join("flavors/probe/flavor.toml"),
        "name = \"probe\"\nfooter = \"Shared footer\"\n[colors]\nbackground = \"#ffffff\"\ntext = \"#17232b\"\n",
    )?;
    let at = |rel: &str| lib.join(rel).display().to_string();
    let config = root.join("config.toml");
    std::fs::write(
        &config,
        format!(
            "[config]\nlibrary = \"{}\"\nflavor_dir = \"{}\"\nlayout_dir = \"{}\"\nscaffold_dir = \"{}\"\ndefault_flavor = \"probe\"\n\
             [presentations]\nslide_dir = \"{}\"\nplaylist_dir = \"{}\"\noutput_dir = \"{}\"\n",
            lib.display(), at("flavors"), at("layouts"), at("scaffolds"), at("slides"), at("playlists"), at("out"),
        ),
    )?;
    Ok(SldrState::new(sldr_core::config::Config::load_from_path(&config)?))
}

fn shared(state: SldrState) -> Router {
    app(state, ServeOptions {
        token: Some("edit-token".into()),
        assemble_token: Some("assemble-token".into()),
        view_token: Some("view-token".into()),
        studio_dir: None,
    })
}

async fn call(app: &Router, method: Method, uri: &str, token: &str, body: Option<serde_json::Value>) -> Result<(StatusCode, axum::http::HeaderMap, Vec<u8>)> {
    let mut req = Request::builder().method(method).uri(uri).header("authorization", format!("Bearer {token}"));
    let body = match body {
        Some(json) => {
            req = req.header("content-type", "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let resp = app.clone().oneshot(req.body(body)?).await?;
    let (status, headers) = (resp.status(), resp.headers().clone());
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX).await?;
    Ok((status, headers, bytes.to_vec()))
}

#[tokio::test]
async fn editing_a_region_writes_its_language_and_refuses_unsafe_writes() -> Result<()> {
    let root = tempfile::tempdir()?;
    let app = shared(library(root.path())?);
    let file = root.path().join("library/slides/intro.md");
    let edit = |zone: &str, value: &str, base: &str, lang: &str| {
        let body = serde_json::json!({ "value": value, "base": base, "lang": lang });
        let uri = format!("/api/slides/intro/zones/{zone}");
        let app = app.clone();
        async move { call(&app, Method::PUT, &uri, "edit-token", Some(body)).await }
    };

    let (status, _, body) = edit("headline", "Servus", SLIDE, "de").await?;
    ensure!(status == StatusCode::OK, "{status}: {}", String::from_utf8_lossy(&body));
    let after = std::fs::read_to_string(&file)?;
    ensure!(after.contains("title: Hello\n") && after.contains("    title: Servus\n"), "{after}");
    let detail: serde_json::Value = serde_json::from_slice(&body)?;
    ensure!(detail["raw"] == after.as_str(), "the response is the file");

    let (status, _, _) = edit("headline", "Lost update", SLIDE, "de").await?;
    ensure!(status == StatusCode::CONFLICT, "a stale base must not overwrite: {status}");
    ensure!(std::fs::read_to_string(&file)? == after, "a refused edit writes nothing");

    let (status, _, body) = edit("content", "New English body", &after, "en").await?;
    ensure!(status == StatusCode::OK, "{status}: {}", String::from_utf8_lossy(&body));
    let after = std::fs::read_to_string(&file)?;
    ensure!(after.contains("::lang:en::\nNew English body\n::lang:de::\nDeutscher Text"), "{after}");

    let (status, _, body) = edit("footer", "Mine", &after, "en").await?;
    ensure!(status == StatusCode::CONFLICT, "flavor footer: {status} {}", String::from_utf8_lossy(&body));
    ensure!(String::from_utf8_lossy(&body).contains("flavor probe"), "names the owner");
    let (status, _, _) = edit("headline", "Salut", &after, "fr").await?;
    ensure!(status == StatusCode::UNPROCESSABLE_ENTITY, "no fr version: {status}");
    let (status, _, _) = edit("nonexistent", "x", &after, "en").await?;
    ensure!(status == StatusCode::NOT_FOUND, "unknown zone: {status}");
    let fuzzy = serde_json::json!({ "value": "x", "base": after, "lang": "en" });
    let (status, _, _) = call(&app, Method::PUT, "/api/slides/intr/zones/headline", "edit-token", Some(fuzzy)).await?;
    ensure!(status == StatusCode::NOT_FOUND, "writes never fuzzy-match: {status}");
    ensure!(std::fs::read_to_string(&file)? == after, "refusals write nothing");
    let leftovers = std::fs::read_dir(root.path().join("library/slides"))?.count();
    ensure!(leftovers == 1, "no temporary files left behind");
    Ok(())
}

#[tokio::test]
async fn the_editor_sees_the_slides_languages_and_previews_each() -> Result<()> {
    let root = tempfile::tempdir()?;
    let app = shared(library(root.path())?);
    let (status, _, body) = call(&app, Method::GET, "/api/slides/intro/zones?lang=de", "view-token", None).await?;
    ensure!(status == StatusCode::OK, "{status}");
    let doc: serde_json::Value = serde_json::from_slice(&body)?;
    ensure!(doc["languages"] == serde_json::json!(["en", "de"]), "{}", doc["languages"]);
    ensure!(doc["language"] == "de");
    for (lang, shown, hidden) in [("de", "Deutscher Text", "English body text"), ("en", "English body text", "Deutscher Text")] {
        let (status, _, html) = call(&app, Method::GET, &format!("/api/preview/slide?slide=intro&lang={lang}"), "view-token", None).await?;
        let html = String::from_utf8(html)?;
        ensure!(status == StatusCode::OK && html.contains(shown) && !html.contains(hidden), "{lang} preview");
    }
    Ok(())
}

#[tokio::test]
async fn tokens_grant_view_assemble_and_edit() -> Result<()> {
    let root = tempfile::tempdir()?;
    let app = shared(library(root.path())?);
    let role = |token: &'static str| {
        let app = app.clone();
        async move {
            let (status, _, body) = call(&app, Method::GET, "/api/session", token, None).await?;
            ensure!(status == StatusCode::OK, "{status}");
            let v: serde_json::Value = serde_json::from_slice(&body)?;
            Ok::<_, anyhow::Error>(v["role"].as_str().unwrap_or_default().to_string())
        }
    };
    ensure!(role("view-token").await? == "view" && role("assemble-token").await? == "assemble" && role("edit-token").await? == "edit");

    let deck = serde_json::json!({ "name": "q3", "slides": ["intro"] });
    let edit = serde_json::json!({ "value": "x", "base": SLIDE, "lang": "en" });
    for (token, method, uri, body, expected) in [
        ("view-token", Method::GET, "/api/slides", None, StatusCode::OK),
        ("view-token", Method::POST, "/api/playlists", Some(deck.clone()), StatusCode::FORBIDDEN),
        ("view-token", Method::PUT, "/api/slides/intro/zones/headline", Some(edit.clone()), StatusCode::FORBIDDEN),
        ("assemble-token", Method::PUT, "/api/slides/intro/zones/headline", Some(edit.clone()), StatusCode::FORBIDDEN),
        ("assemble-token", Method::POST, "/api/playlists", Some(deck.clone()), StatusCode::OK),
        ("not-a-token", Method::GET, "/api/slides", None, StatusCode::UNAUTHORIZED),
    ] {
        let (status, _, body) = call(&app, method.clone(), uri, token, body).await?;
        ensure!(status == expected, "{token} {method} {uri}: {status} {}", String::from_utf8_lossy(&body));
    }
    ensure!(root.path().join("library/playlists/q3.toml").is_file(), "assemble saved the deck");
    ensure!(std::fs::read_to_string(root.path().join("library/slides/intro.md"))? == SLIDE, "no slide changed");

    // Iframes and downloads authenticate with ?token=.
    let req = Request::builder().uri("/api/slides?token=view-token").body(Body::empty())?;
    ensure!(app.clone().oneshot(req).await?.status() == StatusCode::OK);
    let req = Request::builder().uri("/api/health").body(Body::empty())?;
    ensure!(app.clone().oneshot(req).await?.status() == StatusCode::OK, "health stays open");
    Ok(())
}

#[cfg(unix)]
fn fake_sldr(root: &Path, exit: i32) -> Result<std::path::PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let script = root.join(format!("fake-sldr-{exit}"));
    let args = root.join("args.txt");
    std::fs::write(&script, format!(r#"#!/usr/bin/env bash
printf '%s\n' "$@" > '{args}'
if [ {exit} -ne 0 ]; then echo "error: no Chrome found; set CHROME_BIN" >&2; exit {exit}; fi
out=""; report=""
while [ $# -gt 0 ]; do
  case "$1" in -o) out="$2"; shift;; --report-json) report="$2"; shift;; esac; shift
done
printf 'FAKE-DECK' > "$out"
if [ -n "$report" ]; then
  printf '{{"schema_version":1,"findings":[{{"disposition":"baked"}},{{"disposition":"converted"}},{{"disposition":"converted"}}]}}' > "$report"
fi
"#, args = args.display()))?;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))?;
    Ok(script)
}

#[tokio::test]
#[cfg(unix)]
async fn downloads_run_sldr_export_and_report_losses() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut state = library(root.path())?;
    state.exporter = sldr_server::export::Exporter::new(fake_sldr(root.path(), 0)?);
    let app = shared(state.clone());

    let (status, headers, body) = call(&app, Method::GET, "/api/export/deck?format=pptx&lang=de", "view-token", None).await?;
    ensure!(status == StatusCode::OK, "{status}: {}", String::from_utf8_lossy(&body));
    ensure!(body == b"FAKE-DECK", "the CLI's file is the download");
    let header = |name: &str| headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
    ensure!(header("content-type").contains("presentationml"), "{}", header("content-type"));
    ensure!(header("content-disposition") == "attachment; filename=\"deck.de.pptx\"", "{}", header("content-disposition"));
    ensure!(header("x-sldr-fidelity") == r#"{"baked":1,"converted":2}"#, "{}", header("x-sldr-fidelity"));
    let args = std::fs::read_to_string(root.path().join("args.txt"))?;
    let args: Vec<&str> = args.lines().collect();
    ensure!(args[..4] == ["export", "deck", "--format", "pptx"], "{args:?}");
    ensure!(args.windows(2).any(|w| w == ["--lang", "de"]) && args.contains(&"--allow-lossy"), "{args:?}");

    let (status, headers, _) = call(&app, Method::GET, "/api/export/deck?format=pdf", "view-token", None).await?;
    ensure!(status == StatusCode::OK && headers.get("x-sldr-fidelity").is_none());
    let args = std::fs::read_to_string(root.path().join("args.txt")).context("args")?;
    ensure!(!args.contains("--allow-lossy"), "PDF has no loss flag: {args}");

    for (uri, expected) in [
        ("/api/export/deck?format=docx", StatusCode::BAD_REQUEST),
        ("/api/export/..%2Fdeck?format=pdf", StatusCode::BAD_REQUEST),
        ("/api/export/-rf?format=pdf", StatusCode::BAD_REQUEST),
        ("/api/export/missing?format=pdf", StatusCode::NOT_FOUND),
        ("/api/export/deck?format=pdf&flavor=--evil", StatusCode::BAD_REQUEST),
    ] {
        let (status, _, _) = call(&app, Method::GET, uri, "view-token", None).await?;
        ensure!(status == expected, "{uri}: {status}");
    }

    let mut failing = state;
    failing.exporter = sldr_server::export::Exporter::new(fake_sldr(root.path(), 3)?);
    let (status, _, body) = call(&shared(failing), Method::GET, "/api/export/deck?format=pdf", "view-token", None).await?;
    ensure!(status == StatusCode::INTERNAL_SERVER_ERROR, "{status}");
    ensure!(String::from_utf8_lossy(&body).contains("no Chrome found"), "the CLI's reason reaches the user");
    Ok(())
}

#[tokio::test]
async fn decks_list_languages_and_take_about_facts_by_role() -> Result<()> {
    let root = tempfile::tempdir()?;
    let state = library(root.path())?;
    std::fs::write(root.path().join("library/slides/plain.md"), "---\ntitle: Plain\ntags: [ai]\n---\nEnglish only\n")?;
    std::fs::write(root.path().join("library/playlists/deck.toml"), "# keep me\nname = \"deck\"\nslides = [\"intro\", \"plain\", \"gone\"]\n")?;
    let app = shared(state);

    let (status, _, body) = call(&app, Method::GET, "/api/decks", "view-token", None).await?;
    ensure!(status == StatusCode::OK, "{status}");
    let v: serde_json::Value = serde_json::from_slice(&body)?;
    let deck = &v["decks"][0];
    ensure!(deck["file"] == "deck" && deck["slides"] == 2 && deck["entries"] == 3, "{deck}");
    ensure!(deck["languages"] == serde_json::json!([
        { "language": "en", "slides": 2, "complete": true },
        { "language": "de", "slides": 1, "complete": false },
    ]), "{}", deck["languages"]);
    ensure!(deck["missing"][0]["entry"] == "gone", "{}", deck["missing"]);

    let facts = serde_json::json!({ "set": { "date": "2026-11-20", "occasion": "Kickoff", "owner": "Ada" } });
    let (status, _, _) = call(&app, Method::PUT, "/api/decks/deck/about", "view-token", Some(facts.clone())).await?;
    ensure!(status == StatusCode::FORBIDDEN, "view may not write facts: {status}");
    let (status, _, body) = call(&app, Method::PUT, "/api/decks/deck/about", "assemble-token", Some(facts)).await?;
    ensure!(status == StatusCode::OK, "{status}: {}", String::from_utf8_lossy(&body));
    let file = std::fs::read_to_string(root.path().join("library/playlists/deck.toml"))?;
    ensure!(file.starts_with("# keep me\nname = \"deck\"") && file.contains("[about]\ndate = \"2026-11-20\""), "{file}");

    let bad = serde_json::json!({ "set": { "date": "next week" } });
    let (status, _, _) = call(&app, Method::PUT, "/api/decks/deck/about", "edit-token", Some(bad)).await?;
    ensure!(status == StatusCode::UNPROCESSABLE_ENTITY, "bad date: {status}");
    let clear = serde_json::json!({ "set": { "occasion": null } });
    let (status, _, _) = call(&app, Method::PUT, "/api/decks/deck/about", "edit-token", Some(clear)).await?;
    ensure!(status == StatusCode::OK);
    let (_, _, body) = call(&app, Method::GET, "/api/decks", "view-token", None).await?;
    let v: serde_json::Value = serde_json::from_slice(&body)?;
    ensure!(v["decks"][0]["about"] == serde_json::json!({ "date": "2026-11-20", "owner": "Ada" }), "{}", v["decks"][0]["about"]);
    let (status, _, _) = call(&app, Method::PUT, "/api/decks/..%2Fx/about", "edit-token", Some(serde_json::json!({ "set": {} }))).await?;
    ensure!(status == StatusCode::NOT_FOUND, "{status}");
    Ok(())
}

#[tokio::test]
async fn proposals_wait_for_a_person_to_keep_or_revert() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut state = library(root.path())?;
    state.proposals_dir = root.path().join("proposals");
    let app = shared(state);
    let deck = root.path().join("library/playlists/deck.toml");
    let before = std::fs::read_to_string(&deck)?;
    let suggestion = |field: &str, value: &str| serde_json::json!({
        "actor": "deck facts · test model", "reason": "test", "confidence": 0.8,
        "kind": "deck_about", "deck": "deck", "set": { field: value },
    });

    let (status, _, _) = call(&app, Method::POST, "/api/proposals", "view-token", Some(suggestion("category", "Research"))).await?;
    ensure!(status == StatusCode::FORBIDDEN, "view may not file: {status}");
    let (status, _, body) = call(&app, Method::POST, "/api/proposals", "assemble-token", Some(suggestion("category", "Research"))).await?;
    ensure!(status == StatusCode::OK, "{status}: {}", String::from_utf8_lossy(&body));
    let kept_id = serde_json::from_slice::<serde_json::Value>(&body)?["id"].as_str().unwrap_or_default().to_string();
    let (_, _, body) = call(&app, Method::POST, "/api/proposals", "assemble-token", Some(suggestion("audience", "Customers"))).await?;
    let reverted_id = serde_json::from_slice::<serde_json::Value>(&body)?["id"].as_str().unwrap_or_default().to_string();
    let (status, _, _) = call(&app, Method::POST, "/api/proposals", "edit-token", Some(suggestion("status", "final"))).await?;
    ensure!(status == StatusCode::UNPROCESSABLE_ENTITY, "invalid values are refused: {status}");
    ensure!(std::fs::read_to_string(&deck)? == before, "filing changes no library file");

    let (_, _, body) = call(&app, Method::GET, "/api/proposals", "view-token", None).await?;
    ensure!(serde_json::from_slice::<serde_json::Value>(&body)?["proposals"].as_array().map(Vec::len) == Some(2));
    let (status, _, _) = call(&app, Method::POST, &format!("/api/proposals/{kept_id}/keep"), "view-token", None).await?;
    ensure!(status == StatusCode::FORBIDDEN, "view may not keep: {status}");
    let (status, _, body) = call(&app, Method::POST, &format!("/api/proposals/{kept_id}/keep"), "assemble-token", None).await?;
    ensure!(status == StatusCode::OK, "{status}: {}", String::from_utf8_lossy(&body));
    ensure!(std::fs::read_to_string(&deck)?.contains("[about]\ncategory = \"Research\""));
    let (status, _, _) = call(&app, Method::POST, &format!("/api/proposals/{reverted_id}/revert"), "assemble-token", None).await?;
    ensure!(status == StatusCode::OK);
    ensure!(!std::fs::read_to_string(&deck)?.contains("audience"), "a reverted proposal writes nothing");
    let (_, _, body) = call(&app, Method::GET, "/api/proposals", "view-token", None).await?;
    ensure!(serde_json::from_slice::<serde_json::Value>(&body)?["proposals"] == serde_json::json!([]));
    Ok(())
}
