//! `POST /auth/register` and `POST /auth/login`.

use axum::extract::State;
use axum::response::Response;

use crate::domain::user::{LoginRequest, RegisterRequest};
use crate::error::ApiResult;
use crate::http::extract::Json;
use crate::http::response;
use crate::state::AppState;

pub async fn register(
    State(state): State<AppState>,
    Json(request): Json<RegisterRequest>,
) -> ApiResult<Response> {
    let result = state.auth.register(request).await?;
    Ok(response::created(result, "User registered successfully"))
}

pub async fn login(
    State(state): State<AppState>,
    Json(request): Json<LoginRequest>,
) -> ApiResult<Response> {
    let result = state.auth.login(request).await?;
    Ok(response::ok(result))
}
