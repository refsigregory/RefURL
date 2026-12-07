//! The success envelope.
//!
//! `{ "success": true, "message": …, "data": … }` matches the Express
//! backend, so the React client reads every backend the same way.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Envelope<T> {
    pub success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
}

impl<T> Envelope<T> {
    pub fn new(data: T) -> Self {
        Self {
            success: true,
            message: None,
            data: Some(data),
        }
    }

    pub fn with_message(data: T, message: &'static str) -> Self {
        Self {
            success: true,
            message: Some(message),
            data: Some(data),
        }
    }
}

impl Envelope<()> {
    pub fn message(message: &'static str) -> Self {
        Self {
            success: true,
            message: Some(message),
            data: None,
        }
    }
}

/// `200 OK` with a body.
pub fn ok<T: Serialize>(data: T) -> Response {
    Json(Envelope::new(data)).into_response()
}

/// `201 Created` with a body.
pub fn created<T: Serialize>(data: T, message: &'static str) -> Response {
    (
        StatusCode::CREATED,
        Json(Envelope::with_message(data, message)),
    )
        .into_response()
}

/// `200 OK` with a message and no payload.
pub fn acknowledged(message: &'static str) -> Response {
    Json(Envelope::message(message)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omits_absent_fields() {
        let json = serde_json::to_value(Envelope::new(42)).unwrap();
        assert_eq!(json, serde_json::json!({ "success": true, "data": 42 }));

        let json = serde_json::to_value(Envelope::message("Deleted")).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "success": true, "message": "Deleted" })
        );
    }
}
