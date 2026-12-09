//! `GET /health` and `GET /health/detailed`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;

use crate::domain::health::{HealthSnapshot, Status};
use crate::state::AppState;

pub async fn status(State(state): State<AppState>) -> Response {
    into_response(state.health.snapshot().await)
}

pub async fn detailed_status(State(state): State<AppState>) -> Response {
    into_response(state.health.detailed_snapshot().await)
}

/// The snapshot is returned unwrapped, as the other backends do, because
/// orchestrators and uptime checks read these fields directly. An unhealthy
/// dependency answers `503`, which is what makes the endpoint usable as a
/// readiness probe.
fn into_response(snapshot: HealthSnapshot) -> Response {
    let status = match snapshot.status {
        Status::Healthy => StatusCode::OK,
        Status::Unhealthy => StatusCode::SERVICE_UNAVAILABLE,
    };

    (status, Json(snapshot)).into_response()
}
