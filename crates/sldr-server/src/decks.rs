//! The deck list with what the library knows about each deck, and the
//! deck's own facts (`[about]`): `GET /decks`, `PUT /decks/{file}/about`.

use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};
use sldr_core::deck::{DeckAbout, DeckOverview};

use crate::routes::{to_api_error, ApiError, ApiResult};
use crate::state::SldrState;

#[derive(Serialize)]
pub(crate) struct DecksResponse {
    decks: Vec<DeckOverview>,
}

pub(crate) async fn list_decks(State(state): State<SldrState>) -> ApiResult<DecksResponse> {
    let config = state.config.clone();
    let decks = tokio::task::spawn_blocking(move || sldr_core::deck::library_overview(&config))
        .await
        .map_err(to_api_error("Deck overview failed"))?
        .map_err(to_api_error("Deck overview failed"))?;
    Ok(Json(DecksResponse { decks }))
}

/// `{"set": {"owner": "Ada", "date": null}}`: a string sets a field, `null`
/// removes it; fields not named stay as they are.
#[derive(Deserialize)]
pub(crate) struct AboutRequest {
    set: std::collections::BTreeMap<String, Option<String>>,
}

#[derive(Serialize)]
pub(crate) struct AboutResponse {
    about: DeckAbout,
    problems: Vec<String>,
}

pub(crate) async fn update_about(
    State(state): State<SldrState>,
    AxumPath(file): AxumPath<String>,
    Json(req): Json<AboutRequest>,
) -> ApiResult<AboutResponse> {
    let path = sldr_core::deck::playlist_path(&state.config.playlist_dir(), &file)
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, format!("Deck not found: {file}")))?;
    let changes: Vec<(&str, Option<&str>)> = req
        .set
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_deref().map(str::trim).filter(|v| !v.is_empty())))
        .collect();
    let about = sldr_core::deck::update_about(&path, &changes)
        .map_err(|e| ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, format!("{e:#}")))?;
    Ok(Json(AboutResponse { problems: about.problems(), about }))
}
