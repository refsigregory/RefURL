//! Request extractors.
//!
//! The authenticated user is an extractor rather than a context value set by
//! a middleware: a handler that needs an owner names [`AuthUser`] in its
//! signature, so the type system, not a convention, is what stops an
//! unauthenticated request from reaching owner-scoped code.

use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRequest, FromRequestParts, Request};
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use serde::de::DeserializeOwned;

use crate::error::ApiError;
use crate::state::AppState;

/// A verified bearer token's subject. Extraction fails with `401` when the
/// header is missing, malformed, or carries a token this service did not
/// issue.
#[derive(Debug, Clone, Copy)]
pub struct AuthUser(pub i64);

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = bearer_token(parts)
            .ok_or_else(|| ApiError::unauthorized("An access token is required"))?;

        state
            .auth
            .tokens()
            .verify(token)
            .map(AuthUser)
            .map_err(|_| ApiError::unauthorized("The access token is invalid or has expired"))
    }
}

/// The signed-in user when there is one. Used by the public shorten endpoint,
/// which attributes a link to its creator if it can and still works for a
/// visitor who is not signed in.
#[derive(Debug, Clone, Copy)]
pub struct OptionalAuthUser(pub Option<i64>);

impl FromRequestParts<AppState> for OptionalAuthUser {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user_id = bearer_token(parts).and_then(|token| state.auth.tokens().verify(token).ok());
        Ok(Self(user_id))
    }
}

fn bearer_token(parts: &Parts) -> Option<&str> {
    let value = parts.headers.get(AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("Bearer") {
        return None;
    }
    let token = token.trim();
    (!token.is_empty()).then_some(token)
}

/// `axum::Json` with the error shape of this API.
///
/// The stock rejection answers with `text/plain`, which a client parsing JSON
/// cannot read, so a typo in a request body would look like a server fault.
pub struct Json<T>(pub T);

impl<T, S> FromRequest<S> for Json<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        match axum::Json::<T>::from_request(request, state).await {
            Ok(axum::Json(value)) => Ok(Self(value)),
            Err(rejection) => Err(match rejection {
                JsonRejection::MissingJsonContentType(_) => {
                    ApiError::bad_request("Content-Type must be application/json")
                }
                JsonRejection::JsonDataError(error) => ApiError::bad_request(format!(
                    "Request body is not valid: {}",
                    error.body_text()
                )),
                JsonRejection::JsonSyntaxError(_) => {
                    ApiError::bad_request("Request body is not valid JSON")
                }
                JsonRejection::BytesRejection(rejection) => {
                    // The body limit surfaces here; keep its status rather
                    // than reporting a malformed request.
                    if rejection.status() == axum::http::StatusCode::PAYLOAD_TOO_LARGE {
                        ApiError::PayloadTooLarge("Request body is too large".to_owned())
                    } else {
                        ApiError::bad_request("Request body could not be read")
                    }
                }
                other => ApiError::bad_request(other.body_text()),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::http::Request;

    use super::*;

    fn parts_with(header: Option<&str>) -> Parts {
        let mut builder = Request::builder().uri("/");
        if let Some(value) = header {
            builder = builder.header(AUTHORIZATION, value);
        }
        builder.body(()).unwrap().into_parts().0
    }

    #[test]
    fn reads_a_bearer_token() {
        let parts = parts_with(Some("Bearer abc.def.ghi"));
        assert_eq!(bearer_token(&parts), Some("abc.def.ghi"));
    }

    #[test]
    fn accepts_any_capitalisation_of_the_scheme() {
        let parts = parts_with(Some("bearer abc"));
        assert_eq!(bearer_token(&parts), Some("abc"));
    }

    #[test]
    fn ignores_other_schemes_and_malformed_headers() {
        for header in [
            None,
            Some(""),
            Some("abc.def.ghi"),
            Some("Basic dXNlcjpwYXNz"),
            Some("Bearer "),
            Some("Bearer    "),
        ] {
            assert_eq!(
                bearer_token(&parts_with(header)),
                None,
                "{header:?} should not yield a token"
            );
        }
    }
}
