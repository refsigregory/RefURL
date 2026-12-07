//! What a handler can reach.
//!
//! The state holds services, never a connection pool: a handler that cannot
//! see the database cannot grow a query of its own, which is what keeps the
//! rules in one place.

use std::sync::Arc;

use crate::config::Config;
use crate::repository::{DynConfigRepository, DynUrlRepository, DynUserRepository};
use crate::security::password::PasswordHasher;
use crate::security::token::TokenService;
use crate::service::auth::AuthService;
use crate::service::health::HealthService;
use crate::service::url::UrlService;

/// Cheap to clone: every field is behind an `Arc`.
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub auth: Arc<AuthService>,
    pub urls: Arc<UrlService>,
    pub health: Arc<HealthService>,
}

impl AppState {
    /// Wires the services onto a set of repositories. Taking the ports as
    /// arguments is what lets the tests assemble the real stack over the
    /// in-memory store.
    pub fn new(
        config: Arc<Config>,
        users: DynUserRepository,
        urls: DynUrlRepository,
        configs: DynConfigRepository,
    ) -> anyhow::Result<Self> {
        let hasher = PasswordHasher::new()?;
        let tokens = TokenService::new(&config.jwt);

        Ok(Self {
            auth: Arc::new(AuthService::new(users, hasher, tokens)),
            urls: Arc::new(UrlService::new(Arc::clone(&urls), Arc::clone(&config))),
            health: Arc::new(HealthService::new(urls, configs, Arc::clone(&config))),
            config,
        })
    }
}
