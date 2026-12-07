//! Proposals from assistants, kept or reverted by a person (sldr_core::proposal).
//! `GET /proposals`, `POST /proposals`, `POST /proposals/{id}/keep|revert`.

use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Serialize;
use sldr_core::proposal::{self, Kept, Proposal};

use crate::routes::{to_api_error, ApiError, ApiResult};
use crate::state::SldrState;

#[derive(Serialize)]
pub(crate) struct ProposalsResponse {
    proposals: Vec<Proposal>,
}

pub(crate) async fn list(State(state): State<SldrState>) -> ApiResult<ProposalsResponse> {
    let proposals = proposal::list(&state.proposals_dir).map_err(to_api_error("Reading proposals failed"))?;
    Ok(Json(ProposalsResponse { proposals }))
}

pub(crate) async fn add(State(state): State<SldrState>, Json(p): Json<Proposal>) -> ApiResult<Proposal> {
    proposal::add(&state.proposals_dir, p)
        .map(Json)
        .map_err(|e| ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, format!("{e:#}")))
}

pub(crate) async fn keep(State(state): State<SldrState>, AxumPath(id): AxumPath<String>) -> ApiResult<Kept> {
    proposal::keep(&state.proposals_dir, &id, &state.config.playlist_dir())
        .map(Json)
        .map_err(|e| ApiError::new(StatusCode::CONFLICT, format!("{e:#}")))
}

pub(crate) async fn revert(State(state): State<SldrState>, AxumPath(id): AxumPath<String>) -> ApiResult<serde_json::Value> {
    proposal::revert(&state.proposals_dir, &id).map_err(|e| ApiError::new(StatusCode::NOT_FOUND, format!("{e:#}")))?;
    Ok(Json(serde_json::json!({ "reverted": id })))
}
