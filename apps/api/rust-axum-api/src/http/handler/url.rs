//! The short-link endpoints.

use axum::extract::{Path, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};

use crate::domain::url::{CreateUrlRequest, UpdateUrlRequest};
use crate::error::ApiResult;
use crate::http::extract::{AuthUser, Json, OptionalAuthUser};
use crate::http::response;
use crate::state::AppState;

/// `POST /urls` — creates a link owned by the caller.
pub async fn create(
    State(state): State<AppState>,
    AuthUser(owner): AuthUser,
    Json(request): Json<CreateUrlRequest>,
) -> ApiResult<Response> {
    let url = state.urls.create(Some(owner), request).await?;
    Ok(response::created(url, "URL created successfully"))
}

/// `POST /urls/shorten` — the public endpoint the landing page uses. Works
/// without a token, and attributes the link to the caller when one is sent.
pub async fn shorten(
    State(state): State<AppState>,
    OptionalAuthUser(owner): OptionalAuthUser,
    Json(request): Json<CreateUrlRequest>,
) -> ApiResult<Response> {
    let url = state.urls.create(owner, request).await?;
    Ok(response::created(url, "URL created successfully"))
}

/// `GET /urls` — the caller's links.
pub async fn list(State(state): State<AppState>, AuthUser(owner): AuthUser) -> ApiResult<Response> {
    let urls = state.urls.list_for_owner(owner).await?;
    Ok(response::ok(urls))
}

/// `GET /urls/{id}`
pub async fn get(
    State(state): State<AppState>,
    AuthUser(owner): AuthUser,
    Path(id): Path<i64>,
) -> ApiResult<Response> {
    let url = state.urls.get_for_owner(owner, id).await?;
    Ok(response::ok(url))
}

/// `PUT /urls/{id}`
pub async fn update(
    State(state): State<AppState>,
    AuthUser(owner): AuthUser,
    Path(id): Path<i64>,
    Json(request): Json<UpdateUrlRequest>,
) -> ApiResult<Response> {
    let patch = request.into_patch(state.config.max_url_length)?;
    let url = state.urls.update_for_owner(owner, id, patch).await?;
    Ok(response::ok(url))
}

/// `DELETE /urls/{id}`
pub async fn delete(
    State(state): State<AppState>,
    AuthUser(owner): AuthUser,
    Path(id): Path<i64>,
) -> ApiResult<Response> {
    state.urls.delete_for_owner(owner, id).await?;
    Ok(response::acknowledged("URL deleted successfully"))
}

/// `GET /urls/go/{short_code}` — public. Records the click and redirects.
///
/// `302 Found` rather than `301`: a permanent redirect is cached by the
/// browser, after which the click is never counted again and the link can no
/// longer be edited for anyone who has followed it once.
pub async fn resolve(
    State(state): State<AppState>,
    Path(short_code): Path<String>,
) -> ApiResult<Response> {
    let url = state.urls.resolve(&short_code).await?;

    let location = HeaderValue::from_str(&url.original_url)
        .map_err(|_| crate::error::ApiError::bad_request("This link cannot be followed"))?;

    let mut response = (StatusCode::FOUND, response::ok(url)).into_response();
    response.headers_mut().insert(header::LOCATION, location);
    // Keep intermediaries from caching a redirect whose click has to be
    // counted, and whose target the owner may change.
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, max-age=0"),
    );
    // The destination has no business learning which link was followed.
    response.headers_mut().insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );

    Ok(response)
}
