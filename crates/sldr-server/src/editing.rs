//! Editing one region of a slide from the rendered preview (trx-3f4w.23).
//!
//! `PUT /slides/{name}/zones/{zone}` writes the new text exactly where the
//! zone document says the region is read from, using the same rules as
//! `sldr import --apply` (`sldr_renderer::edit`). Three refusals keep a
//! shared library safe:
//!
//! - the request names the file content it was edited against (`base`); if
//!   the file changed since, nothing is written (409) and the editor reloads;
//! - only regions the slide owns are written: a flavor footer or a layout
//!   decoration is refused (409), never copied into the slide;
//! - a language the slide has no version of is refused (422) instead of
//!   overwriting the source language.

use std::fs;

use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use sldr_core::slide::{Slide, SlideCollection};
use sldr_renderer::{Binding, Writes};

use crate::models::SlideDetail;
use crate::routes::{to_api_error, zone_document_for, ApiError, ApiResult, DEFAULT_LANG};
use crate::state::SldrState;

#[derive(Debug, Deserialize)]
pub(crate) struct ZoneEditRequest {
    /// The region's new text (plain text for chrome fields, markdown for body).
    pub value: String,
    /// The full file the edit was made against (`SlideDetail.raw`).
    pub base: String,
    /// Language the region was shown in; `None` is the deck default.
    #[serde(default)]
    pub lang: Option<String>,
    /// Flavor the preview used: decides whether a footer is the flavor's.
    #[serde(default)]
    pub flavor: Option<String>,
}

pub(crate) async fn edit_zone(
    State(state): State<SldrState>,
    AxumPath((name, zone)): AxumPath<(String, String)>,
    Json(req): Json<ZoneEditRequest>,
) -> ApiResult<SlideDetail> {
    let slides = SlideCollection::load_from_dir(&state.config.slide_dir())
        .map_err(to_api_error("Failed to load slides"))?;
    // Writes never resolve fuzzily: the editor always holds the exact name.
    let slide = slides
        .find(&name)
        .cloned()
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, format!("Slide not found: {name}")))?;

    let current = fs::read_to_string(&slide.path).map_err(to_api_error("Failed to read slide file"))?;
    if current != req.base {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "The slide changed since you opened it. Reload it and make the edit again.",
        ));
    }

    let doc = zone_document_for(&state, &slides, &slide, None, req.flavor.clone(), req.lang.as_deref())?;
    let entry = doc
        .zones
        .iter()
        .find(|z| z.name == zone)
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, format!("The slide's layout has no zone {zone}")))?;
    if let Some(Writes::Flavor { name }) = &entry.writes {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            format!("{zone} comes from the flavor {name}, which other slides share; edit the flavor instead"),
        ));
    }
    // Text the slide owns: a frontmatter field, a body segment or block, or an
    // empty footer, which becomes a per-slide footer (never a flavor edit).
    let owned_text = matches!(entry.binding, Binding::Frontmatter { .. } | Binding::Markdown { .. })
        || (entry.name == "footer" && entry.binding == Binding::None);
    if !matches!(entry.writes, Some(Writes::Slide { .. })) || !owned_text {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("{zone} has no text the slide owns"),
        ));
    }

    let raw = sldr_renderer::edit::write_zone_text(&slide, &current, req.lang.as_deref(), DEFAULT_LANG, &zone, &req.value)
        .map_err(|why| ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, why))?;
    write_atomically(&slide, &raw)?;

    let parsed = Slide::from_str(slide.name.clone(), slide.path.clone(), &raw);
    Ok(Json(SlideDetail {
        name: slide.name,
        relative_path: slide.relative_path,
        metadata: parsed.metadata,
        content: parsed.content,
        raw,
    }))
}

/// Write beside the file and rename over it, so a reader (a build, another
/// colleague's preview) never sees half a slide.
fn write_atomically(slide: &Slide, raw: &str) -> Result<(), ApiError> {
    let dir = slide
        .path
        .parent()
        .ok_or_else(|| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "slide has no folder"))?;
    let tmp = dir.join(format!(".{}.sldr-edit", slide.name));
    fs::write(&tmp, raw).map_err(to_api_error("Failed to write slide"))?;
    fs::rename(&tmp, &slide.path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, format!("Failed to replace slide: {e}"))
    })
}
