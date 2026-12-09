//! End-to-end tests over the real router, middleware and services, with the
//! in-memory store behind them.
//!
//! These are the tests that pin down the API contract the React client and
//! the other backends share: the response envelope, the status codes, and
//! who is allowed to see what.
//!
//! Run with `cargo test --features test-utils`.

use axum::body::Body;
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE, LOCATION};
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use refurl_api::http::router;
use refurl_api::test_support;
use serde_json::{json, Value};
use tower::ServiceExt;

const PASSWORD: &str = "correct horse battery staple";

struct TestApi {
    router: Router,
}

impl TestApi {
    fn new() -> Self {
        Self {
            router: router::build(test_support::test_state()).expect("the router builds"),
        }
    }

    async fn send(&self, request: Request<Body>) -> (StatusCode, Value) {
        let response = self
            .router
            .clone()
            .oneshot(request)
            .await
            .expect("the router answers");

        let status = response.status();
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("the body is readable")
            .to_bytes();

        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or_else(|error| {
                panic!(
                    "response body is not JSON ({error}): {}",
                    String::from_utf8_lossy(&bytes)
                )
            })
        };

        (status, body)
    }

    async fn send_raw(&self, request: Request<Body>) -> axum::response::Response {
        self.router
            .clone()
            .oneshot(request)
            .await
            .expect("the router answers")
    }

    async fn post(&self, path: &str, body: Value, token: Option<&str>) -> (StatusCode, Value) {
        self.send(build(method("POST", path, token), body)).await
    }

    async fn put(&self, path: &str, body: Value, token: Option<&str>) -> (StatusCode, Value) {
        self.send(build(method("PUT", path, token), body)).await
    }

    async fn get(&self, path: &str, token: Option<&str>) -> (StatusCode, Value) {
        self.send(
            method("GET", path, token)
                .body(Body::empty())
                .expect("the request builds"),
        )
        .await
    }

    async fn delete(&self, path: &str, token: Option<&str>) -> (StatusCode, Value) {
        self.send(
            method("DELETE", path, token)
                .body(Body::empty())
                .expect("the request builds"),
        )
        .await
    }

    /// Registers a user and returns its bearer token.
    async fn register(&self, email: &str) -> String {
        let (status, body) = self
            .post(
                "/api/auth/register",
                json!({ "name": "Ada Lovelace", "email": email, "password": PASSWORD }),
                None,
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{body}");
        body["data"]["token"]
            .as_str()
            .expect("the response carries a token")
            .to_owned()
    }

    /// Creates a link owned by `token`'s user and returns it.
    async fn create_url(&self, token: &str, body: Value) -> Value {
        let (status, response) = self.post("/api/urls", body, Some(token)).await;
        assert_eq!(status, StatusCode::CREATED, "{response}");
        response["data"].clone()
    }
}

fn method(method: &str, path: &str, token: Option<&str>) -> axum::http::request::Builder {
    let mut builder = Request::builder().method(method).uri(path);
    if let Some(token) = token {
        builder = builder.header(AUTHORIZATION, format!("Bearer {token}"));
    }
    builder
}

fn build(builder: axum::http::request::Builder, body: Value) -> Request<Body> {
    builder
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .expect("the request builds")
}

#[tokio::test]
async fn health_reports_the_dependency_and_the_version() {
    let api = TestApi::new();
    let (status, body) = api.get("/api/health", None).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "healthy");
    assert_eq!(body["database"]["status"], "connected");
    assert_eq!(body["environment"], "test");
    assert!(body["version"].is_string());
}

#[tokio::test]
async fn detailed_health_adds_stats_and_redacts_the_database_password() {
    let api = TestApi::new();
    let (status, body) = api.get("/api/health/detailed", None).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["stats"]["total_urls"], 0);
    assert_eq!(body["config"]["app"]["name"], "RefURL");

    let database_url = body["config"]["database_url"]
        .as_str()
        .expect("the database URL is reported");
    assert!(database_url.contains("******"), "{database_url}");
    assert!(!database_url.contains("s3cret"), "{database_url}");
}

#[tokio::test]
async fn registration_returns_a_token_and_no_password_field() {
    let api = TestApi::new();
    let (status, body) = api
        .post(
            "/api/auth/register",
            json!({ "name": "Ada Lovelace", "email": "ada@example.com", "password": PASSWORD }),
            None,
        )
        .await;

    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["success"], true);
    assert_eq!(body["data"]["user"]["email"], "ada@example.com");
    assert!(body["data"]["token"].is_string());

    let serialised = body.to_string();
    assert!(!serialised.contains(PASSWORD), "the password came back");
    assert!(
        !serialised.contains("argon2"),
        "the password hash came back: {serialised}"
    );
}

#[tokio::test]
async fn registration_rejects_a_weak_password_with_field_details() {
    let api = TestApi::new();
    let (status, body) = api
        .post(
            "/api/auth/register",
            json!({ "name": "Ada", "email": "not-an-email", "password": "short" }),
            None,
        )
        .await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["success"], false);
    assert_eq!(body["error"]["code"], "validation_error");

    let fields: Vec<&str> = body["error"]["details"]
        .as_array()
        .expect("details are an array")
        .iter()
        .map(|detail| detail["field"].as_str().unwrap())
        .collect();
    assert!(fields.contains(&"email"), "{body}");
    assert!(fields.contains(&"password"), "{body}");
}

#[tokio::test]
async fn registering_the_same_email_twice_is_a_conflict() {
    let api = TestApi::new();
    api.register("ada@example.com").await;

    let (status, body) = api
        .post(
            "/api/auth/register",
            json!({ "name": "Someone Else", "email": "ada@example.com", "password": PASSWORD }),
            None,
        )
        .await;

    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "conflict");
}

#[tokio::test]
async fn sign_in_succeeds_and_a_wrong_password_is_rejected() {
    let api = TestApi::new();
    api.register("ada@example.com").await;

    let (status, body) = api
        .post(
            "/api/auth/login",
            json!({ "email": "ada@example.com", "password": PASSWORD }),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["data"]["token"].is_string());
    assert_eq!(body["data"]["expires_in"], 900);

    let (status, body) = api
        .post(
            "/api/auth/login",
            json!({ "email": "ada@example.com", "password": "wrong password here" }),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["message"], "Invalid email or password");
}

#[tokio::test]
async fn an_unknown_email_and_a_wrong_password_give_the_same_answer() {
    let api = TestApi::new();
    api.register("ada@example.com").await;

    let (unknown_status, unknown_body) = api
        .post(
            "/api/auth/login",
            json!({ "email": "nobody@example.com", "password": PASSWORD }),
            None,
        )
        .await;
    let (wrong_status, wrong_body) = api
        .post(
            "/api/auth/login",
            json!({ "email": "ada@example.com", "password": "wrong password here" }),
            None,
        )
        .await;

    assert_eq!(unknown_status, wrong_status);
    assert_eq!(unknown_body, wrong_body);
}

#[tokio::test]
async fn owned_url_routes_require_a_token() {
    let api = TestApi::new();

    for (status, body) in [
        api.get("/api/urls", None).await,
        api.get("/api/urls/1", None).await,
        api.post(
            "/api/urls",
            json!({ "original_url": "https://ref.si" }),
            None,
        )
        .await,
        api.put("/api/urls/1", json!({ "title": "x" }), None).await,
        api.delete("/api/urls/1", None).await,
    ] {
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
        assert_eq!(body["error"]["code"], "unauthorized");
    }
}

#[tokio::test]
async fn a_forged_token_is_rejected() {
    let api = TestApi::new();

    for token in ["not-a-token", "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxIn0.", ""] {
        let (status, _) = api.get("/api/urls", Some(token)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{token} was accepted");
    }
}

#[tokio::test]
async fn creates_lists_updates_and_deletes_a_link() {
    let api = TestApi::new();
    let token = api.register("ada@example.com").await;

    let created = api
        .create_url(
            &token,
            json!({ "original_url": "https://ref.si", "title": "Refsi" }),
        )
        .await;
    let id = created["id"].as_i64().expect("the link has an id");

    assert_eq!(created["clicks"], 0);
    assert_eq!(created["title"], "Refsi");
    let short_code = created["short_code"].as_str().unwrap().to_owned();
    assert_eq!(short_code.chars().count(), 6);
    assert_eq!(
        created["short_url"],
        format!("http://localhost:8080/api/urls/go/{short_code}")
    );

    let (status, body) = api.get("/api/urls", Some(&token)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"].as_array().unwrap().len(), 1);

    let (status, body) = api.get(&format!("/api/urls/{id}"), Some(&token)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["original_url"], "https://ref.si");

    let (status, body) = api
        .put(
            &format!("/api/urls/{id}"),
            json!({ "original_url": "https://ref.si/about" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["original_url"], "https://ref.si/about");
    assert_eq!(
        body["data"]["title"], "Refsi",
        "an absent field is left alone"
    );

    let (status, body) = api.delete(&format!("/api/urls/{id}"), Some(&token)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["message"], "URL deleted successfully");

    let (status, _) = api.get(&format!("/api/urls/{id}"), Some(&token)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_vanity_code_is_honoured_and_a_duplicate_is_a_conflict() {
    let api = TestApi::new();
    let token = api.register("ada@example.com").await;

    let created = api
        .create_url(
            &token,
            json!({ "original_url": "https://ref.si", "short_code": "refsi" }),
        )
        .await;
    assert_eq!(created["short_code"], "refsi");

    let (status, body) = api
        .post(
            "/api/urls",
            json!({ "original_url": "https://example.com", "short_code": "refsi" }),
            Some(&token),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
}

#[tokio::test]
async fn one_user_cannot_read_edit_or_delete_another_users_link() {
    let api = TestApi::new();
    let owner = api.register("ada@example.com").await;
    let stranger = api.register("eve@example.com").await;

    let created = api
        .create_url(&owner, json!({ "original_url": "https://ref.si" }))
        .await;
    let id = created["id"].as_i64().unwrap();

    for (status, body) in [
        api.get(&format!("/api/urls/{id}"), Some(&stranger)).await,
        api.put(
            &format!("/api/urls/{id}"),
            json!({ "title": "Mine now" }),
            Some(&stranger),
        )
        .await,
        api.delete(&format!("/api/urls/{id}"), Some(&stranger))
            .await,
    ] {
        // 404, not 403: whether the link exists is not the stranger's to know.
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
        assert_eq!(body["error"]["message"], "URL not found");
    }

    let (status, _) = api.get("/api/urls", Some(&stranger)).await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = api.get("/api/urls", Some(&stranger)).await;
    assert!(body["data"].as_array().unwrap().is_empty());

    // The owner still has it.
    let (status, _) = api.get(&format!("/api/urls/{id}"), Some(&owner)).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn the_public_shorten_endpoint_works_without_a_token() {
    let api = TestApi::new();
    let (status, body) = api
        .post(
            "/api/urls/shorten",
            json!({ "original_url": "https://ref.si" }),
            None,
        )
        .await;

    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert!(body["data"]["short_code"].is_string());
}

#[tokio::test]
async fn shortening_with_a_token_attributes_the_link_to_the_caller() {
    let api = TestApi::new();
    let token = api.register("ada@example.com").await;

    api.post(
        "/api/urls/shorten",
        json!({ "original_url": "https://ref.si" }),
        Some(&token),
    )
    .await;

    let (_, body) = api.get("/api/urls", Some(&token)).await;
    assert_eq!(body["data"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn resolving_redirects_counts_the_click_and_does_not_cache() {
    let api = TestApi::new();
    let token = api.register("ada@example.com").await;
    let created = api
        .create_url(
            &token,
            json!({ "original_url": "https://ref.si", "short_code": "refsi" }),
        )
        .await;

    let response = api
        .send_raw(
            Request::builder()
                .uri("/api/urls/go/refsi")
                .body(Body::empty())
                .unwrap(),
        )
        .await;

    assert_eq!(response.status(), StatusCode::FOUND);
    assert_eq!(
        response.headers().get(LOCATION).unwrap(),
        "https://ref.si",
        "the redirect target"
    );
    assert_eq!(
        response.headers().get("cache-control").unwrap(),
        "no-store, max-age=0"
    );
    assert_eq!(
        response.headers().get("referrer-policy").unwrap(),
        "no-referrer"
    );

    let id = created["id"].as_i64().unwrap();
    let (_, body) = api.get(&format!("/api/urls/{id}"), Some(&token)).await;
    assert_eq!(body["data"]["clicks"], 1);
}

#[tokio::test]
async fn an_unknown_or_malformed_short_code_is_not_found() {
    let api = TestApi::new();

    for code in ["missing", "x", "..%2fetc%2fpasswd", "'%20OR%201=1--"] {
        let (status, body) = api.get(&format!("/api/urls/go/{code}"), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{code}: {body}");
    }
}

#[tokio::test]
async fn a_javascript_url_cannot_be_stored() {
    let api = TestApi::new();
    let token = api.register("ada@example.com").await;

    for original_url in [
        "javascript:alert(document.domain)",
        "data:text/html,<script>alert(1)</script>",
        "file:///etc/passwd",
        "/relative/path",
    ] {
        let (status, body) = api
            .post(
                "/api/urls",
                json!({ "original_url": original_url }),
                Some(&token),
            )
            .await;

        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{original_url} was accepted: {body}"
        );
    }
}

#[tokio::test]
async fn an_empty_update_is_rejected() {
    let api = TestApi::new();
    let token = api.register("ada@example.com").await;
    let created = api
        .create_url(&token, json!({ "original_url": "https://ref.si" }))
        .await;

    let (status, body) = api
        .put(
            &format!("/api/urls/{}", created["id"].as_i64().unwrap()),
            json!({}),
            Some(&token),
        )
        .await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
}

#[tokio::test]
async fn a_malformed_body_is_a_json_error_not_a_server_error() {
    let api = TestApi::new();
    let (status, body) = api
        .send(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from("{not json"))
                .unwrap(),
        )
        .await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "bad_request");
    assert_eq!(body["success"], false);
}

#[tokio::test]
async fn a_body_without_a_json_content_type_is_rejected() {
    let api = TestApi::new();
    let (status, _) = api
        .send(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .body(Body::from(
                    json!({ "email": "ada@example.com", "password": PASSWORD }).to_string(),
                ))
                .unwrap(),
        )
        .await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn an_oversized_body_is_rejected() {
    let api = TestApi::new();
    let huge = "a".repeat(128 * 1024);

    let (status, _) = api
        .post(
            "/api/auth/login",
            json!({ "email": "ada@example.com", "password": huge }),
            None,
        )
        .await;

    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn an_unknown_route_answers_with_the_json_error_envelope() {
    let api = TestApi::new();
    let (status, body) = api.get("/api/nope", None).await;

    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["success"], false);
    assert_eq!(body["error"]["message"], "Route not found");
}

#[tokio::test]
async fn every_response_carries_the_security_headers_and_a_request_id() {
    let api = TestApi::new();
    let response = api
        .send_raw(
            Request::builder()
                .uri("/api/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await;

    let headers = response.headers();
    assert_eq!(headers.get("x-content-type-options").unwrap(), "nosniff");
    assert_eq!(headers.get("x-frame-options").unwrap(), "DENY");
    assert_eq!(
        headers.get("content-security-policy").unwrap(),
        "default-src 'none'; frame-ancestors 'none'"
    );
    assert!(headers.get("x-request-id").is_some());
}

#[tokio::test]
async fn the_root_route_names_the_implementation() {
    let api = TestApi::new();
    let (status, body) = api.get("/", None).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["implementation"], "rust-axum");
}

#[tokio::test]
async fn the_rate_limiter_rejects_a_flood_when_it_is_enabled() {
    let mut config = test_support::test_config();
    config.rate_limit.enabled = true;
    config.rate_limit.auth_per_minute = 2;
    config.rate_limit.per_minute = 2;
    config.rate_limit.burst = 2;

    let api = TestApi {
        router: router::build(test_support::test_state_with(config)).expect("the router builds"),
    };

    let mut statuses = Vec::new();
    for _ in 0..4 {
        let (status, _) = api.get("/api/health", None).await;
        statuses.push(status);
    }

    assert_eq!(statuses[0], StatusCode::OK);
    assert_eq!(
        statuses[3],
        StatusCode::TOO_MANY_REQUESTS,
        "the limiter let a flood through: {statuses:?}"
    );
}
