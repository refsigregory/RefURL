//! Helpers shared by the unit tests and the integration tests.
//!
//! Compiled only under `cfg(test)` or the `test-utils` feature.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::time::Duration;

use crate::config::{Config, DatabaseConfig, Environment, JwtConfig, RateLimitConfig};
use crate::repository::memory::{
    InMemoryConfigRepository, InMemoryUrlRepository, InMemoryUserRepository,
};
use crate::state::AppState;

/// A configuration with the production-shaped defaults, except that rate
/// limiting is off: a test that shares a process-wide quota with every other
/// test is a flaky test. The limiter has its own tests.
pub fn test_config() -> Config {
    Config {
        environment: Environment::Test,
        host: IpAddr::V4(Ipv4Addr::LOCALHOST),
        port: 0,
        log_level: "debug".to_owned(),
        log_format_json: false,
        api_prefix: "/api".to_owned(),
        public_base_url: "http://localhost:8080".to_owned(),
        database: DatabaseConfig {
            url: "postgres://refurl:s3cret@localhost:5432/refurl".to_owned(),
            max_connections: 1,
            min_connections: 1,
            acquire_timeout: Duration::from_secs(1),
            statement_timeout: Duration::from_secs(5),
        },
        jwt: JwtConfig {
            secret: "a-test-secret-that-is-long-enough-to-be-real".to_owned(),
            ttl: Duration::from_secs(900),
            issuer: "refurl".to_owned(),
            audience: "refurl-api".to_owned(),
        },
        cors_allowed_origins: vec!["http://localhost:5173".to_owned()],
        rate_limit: RateLimitConfig {
            enabled: false,
            per_minute: 120,
            auth_per_minute: 10,
            burst: 20,
        },
        trust_proxy: false,
        request_timeout: Duration::from_secs(5),
        max_body_bytes: 64 * 1024,
        short_code_length: 6,
        max_url_length: 2048,
    }
}

/// The whole application over the in-memory store: real router, real
/// middleware, real services, no database.
pub fn test_state() -> AppState {
    test_state_with(test_config())
}

pub fn test_state_with(config: Config) -> AppState {
    AppState::new(
        Arc::new(config),
        Arc::new(InMemoryUserRepository::new()),
        Arc::new(InMemoryUrlRepository::new()),
        Arc::new(InMemoryConfigRepository::new()),
    )
    .expect("the application state builds")
}
