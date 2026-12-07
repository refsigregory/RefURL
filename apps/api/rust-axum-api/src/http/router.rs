//! Routes and the middleware stack.
//!
//! Layer order matters: a layer added last runs first. Tracing goes on the
//! outside so even a rejected request is logged, and the body limit sits
//! inside the rate limiter so a flood of oversized bodies is turned away
//! before any of it is read.

use std::iter::once;
use std::time::Duration;

use axum::extract::DefaultBodyLimit;
use axum::http::{header, HeaderName, HeaderValue, Method, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::Router;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::sensitive_headers::SetSensitiveRequestHeadersLayer;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

use crate::config::Config;
use crate::error::ApiError;
use crate::http::handler;
use crate::http::middleware::{rate_limit, IpRateLimiter};
use crate::state::AppState;

const REQUEST_ID_HEADER: HeaderName = HeaderName::from_static("x-request-id");

/// Builds the application, including every middleware the service runs with.
/// The tests drive this same function, so what they exercise is what ships.
pub fn build(state: AppState) -> anyhow::Result<Router> {
    let config = state.config.clone();

    let mut auth_routes = Router::new()
        .route("/auth/register", post(handler::auth::register))
        .route("/auth/login", post(handler::auth::login));

    // Sign-in and registration get a tighter budget than the rest of the
    // API: they are the endpoints worth guessing against.
    if config.rate_limit.enabled {
        let limiter = IpRateLimiter::new(
            config.rate_limit.auth_per_minute,
            config.rate_limit.auth_per_minute,
            config.trust_proxy,
        )?;
        auth_routes = auth_routes.layer(axum::middleware::from_fn_with_state(limiter, rate_limit));
    }

    let mut api = Router::new()
        .route("/health", get(handler::health::status))
        .route("/health/detailed", get(handler::health::detailed_status))
        // Public: no token needed.
        .route("/urls/go/{short_code}", get(handler::url::resolve))
        .route("/urls/shorten", post(handler::url::shorten))
        // Owner-scoped: every handler takes `AuthUser`.
        .route("/urls", post(handler::url::create).get(handler::url::list))
        .route(
            "/urls/{id}",
            get(handler::url::get)
                .put(handler::url::update)
                .delete(handler::url::delete),
        )
        .merge(auth_routes)
        .with_state(state);

    if config.rate_limit.enabled {
        let limiter = IpRateLimiter::new(
            config.rate_limit.per_minute,
            config.rate_limit.burst,
            config.trust_proxy,
        )?;
        api = api.layer(axum::middleware::from_fn_with_state(limiter, rate_limit));
    }

    let mut router = Router::new().route("/", get(root));
    router = if config.api_prefix.is_empty() {
        router.merge(api)
    } else {
        router.nest(&config.api_prefix, api)
    };

    Ok(router
        .fallback(not_found)
        .layer(DefaultBodyLimit::max(config.max_body_bytes))
        .layer(CompressionLayer::new())
        .layer(cors(&config)?)
        // The API serves JSON, not documents, so the content policy is as
        // closed as it goes: nothing may load, nothing may frame it.
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::REFERRER_POLICY,
            HeaderValue::from_static("no-referrer"),
        ))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            config.request_timeout,
        ))
        // Never let a credential reach the logs.
        .layer(SetSensitiveRequestHeadersLayer::new(once(
            header::AUTHORIZATION,
        )))
        .layer(PropagateRequestIdLayer::new(REQUEST_ID_HEADER))
        .layer(TraceLayer::new_for_http().make_span_with(
            |request: &axum::http::Request<axum::body::Body>| {
                let request_id = request
                    .headers()
                    .get(REQUEST_ID_HEADER)
                    .and_then(|value| value.to_str().ok())
                    .unwrap_or("unknown");
                tracing::info_span!(
                    "http",
                    method = %request.method(),
                    path = %request.uri().path(),
                    request_id = %request_id,
                )
            },
        ))
        .layer(SetRequestIdLayer::new(REQUEST_ID_HEADER, MakeRequestUuid)))
}

/// CORS, restricted to the configured origins.
///
/// Credentials are not allowed: the client holds its token in local storage
/// and sends it in a header, so widening the policy would buy nothing. A
/// wildcard origin is refused in production by the config loader.
fn cors(config: &Config) -> anyhow::Result<CorsLayer> {
    let layer = CorsLayer::new()
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE])
        .expose_headers([REQUEST_ID_HEADER])
        .max_age(Duration::from_secs(600));

    if config
        .cors_allowed_origins
        .iter()
        .any(|origin| origin == "*")
    {
        return Ok(layer.allow_origin(AllowOrigin::any()));
    }

    let origins = config
        .cors_allowed_origins
        .iter()
        .map(|origin| {
            origin
                .parse::<HeaderValue>()
                .map_err(|_| anyhow::anyhow!("{origin:?} is not a valid origin"))
        })
        .collect::<anyhow::Result<Vec<_>>>()?;

    Ok(layer.allow_origin(origins))
}

async fn root() -> impl IntoResponse {
    axum::Json(serde_json::json!({
        "name": "RefURL API",
        "implementation": "rust-axum",
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

async fn not_found() -> impl IntoResponse {
    ApiError::not_found("Route not found")
}
