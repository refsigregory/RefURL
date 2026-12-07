//! In-memory implementations of the storage ports, for tests.
//!
//! Compiled only with the `test-utils` feature, so a release build cannot
//! accidentally link storage that disappears on restart. The semantics match
//! the Postgres implementation where it matters: the unique indexes on
//! `users.email` and `urls.short_code` are enforced, and a click is recorded
//! while the lock is held, so the behaviour the tests pin down is the
//! behaviour the database gives.

use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use chrono::Utc;

use crate::domain::health::UrlStats;
use crate::domain::url::{NewUrl, Url, UrlPatch};
use crate::domain::user::{NewUser, User};
use crate::repository::{
    ConfigRepository, RepositoryError, RepositoryResult, UrlRepository, UserRepository,
};

#[derive(Default)]
pub struct InMemoryUserRepository {
    state: Mutex<Vec<User>>,
}

impl InMemoryUserRepository {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl UserRepository for InMemoryUserRepository {
    async fn find_by_email(&self, email: &str) -> RepositoryResult<Option<User>> {
        let users = self.state.lock().expect("lock is not poisoned");
        Ok(users
            .iter()
            .find(|user| user.email.eq_ignore_ascii_case(email))
            .cloned())
    }

    async fn find_by_id(&self, id: i64) -> RepositoryResult<Option<User>> {
        let users = self.state.lock().expect("lock is not poisoned");
        Ok(users.iter().find(|user| user.id == id).cloned())
    }

    async fn insert(&self, user: NewUser) -> RepositoryResult<User> {
        let mut users = self.state.lock().expect("lock is not poisoned");

        if users
            .iter()
            .any(|existing| existing.email.eq_ignore_ascii_case(&user.email))
        {
            return Err(RepositoryError::UniqueViolation {
                constraint: Some("idx_email".to_owned()),
            });
        }

        let now = Utc::now().naive_utc();
        let stored = User {
            id: users.len() as i64 + 1,
            name: user.name,
            email: user.email,
            password_hash: user.password_hash,
            created_at: now,
            updated_at: now,
        };
        users.push(stored.clone());
        Ok(stored)
    }
}

#[derive(Default)]
struct UrlState {
    urls: Vec<Url>,
    next_id: i64,
}

#[derive(Default)]
pub struct InMemoryUrlRepository {
    state: Mutex<UrlState>,
}

impl InMemoryUrlRepository {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl UrlRepository for InMemoryUrlRepository {
    async fn insert(&self, url: NewUrl) -> RepositoryResult<Url> {
        let mut state = self.state.lock().expect("lock is not poisoned");

        if state
            .urls
            .iter()
            .any(|existing| existing.short_code == url.short_code)
        {
            return Err(RepositoryError::UniqueViolation {
                constraint: Some("idx_short_code".to_owned()),
            });
        }

        state.next_id += 1;
        let now = Utc::now().naive_utc();
        let stored = Url {
            id: state.next_id,
            owner: url.owner,
            original_url: url.original_url,
            short_code: url.short_code,
            title: url.title,
            clicks: 0,
            created_at: now,
            clicks_at: now,
        };
        state.urls.push(stored.clone());
        Ok(stored)
    }

    async fn find_for_owner(&self, id: i64, owner: i64) -> RepositoryResult<Option<Url>> {
        let state = self.state.lock().expect("lock is not poisoned");
        Ok(state
            .urls
            .iter()
            .find(|url| url.id == id && url.owner == Some(owner))
            .cloned())
    }

    async fn list_for_owner(&self, owner: i64) -> RepositoryResult<Vec<Url>> {
        let state = self.state.lock().expect("lock is not poisoned");
        let mut urls: Vec<Url> = state
            .urls
            .iter()
            .filter(|url| url.owner == Some(owner))
            .cloned()
            .collect();
        urls.sort_by(|left, right| {
            right
                .created_at
                .cmp(&left.created_at)
                .then(right.id.cmp(&left.id))
        });
        Ok(urls)
    }

    async fn update_for_owner(
        &self,
        id: i64,
        owner: i64,
        patch: UrlPatch,
    ) -> RepositoryResult<Option<Url>> {
        let mut state = self.state.lock().expect("lock is not poisoned");

        if let Some(short_code) = &patch.short_code {
            if state
                .urls
                .iter()
                .any(|url| url.short_code == *short_code && url.id != id)
            {
                return Err(RepositoryError::UniqueViolation {
                    constraint: Some("idx_short_code".to_owned()),
                });
            }
        }

        let Some(url) = state
            .urls
            .iter_mut()
            .find(|url| url.id == id && url.owner == Some(owner))
        else {
            return Ok(None);
        };

        if let Some(original_url) = patch.original_url {
            url.original_url = original_url;
        }
        if let Some(short_code) = patch.short_code {
            url.short_code = short_code;
        }
        if let Some(title) = patch.title {
            url.title = Some(title);
        }

        Ok(Some(url.clone()))
    }

    async fn delete_for_owner(&self, id: i64, owner: i64) -> RepositoryResult<bool> {
        let mut state = self.state.lock().expect("lock is not poisoned");
        let before = state.urls.len();
        state
            .urls
            .retain(|url| !(url.id == id && url.owner == Some(owner)));
        Ok(state.urls.len() < before)
    }

    async fn resolve_and_record_click(&self, short_code: &str) -> RepositoryResult<Option<Url>> {
        let mut state = self.state.lock().expect("lock is not poisoned");

        let Some(url) = state
            .urls
            .iter_mut()
            .find(|url| url.short_code == short_code)
        else {
            return Ok(None);
        };

        url.clicks += 1;
        url.clicks_at = Utc::now().naive_utc();
        Ok(Some(url.clone()))
    }

    async fn short_code_exists(&self, short_code: &str) -> RepositoryResult<bool> {
        let state = self.state.lock().expect("lock is not poisoned");
        Ok(state.urls.iter().any(|url| url.short_code == short_code))
    }

    async fn stats(&self) -> RepositoryResult<UrlStats> {
        let state = self.state.lock().expect("lock is not poisoned");
        Ok(UrlStats {
            total_urls: state.urls.len() as i64,
            total_clicks: state.urls.iter().map(|url| url.clicks).sum(),
        })
    }
}

pub struct InMemoryConfigRepository {
    settings: HashMap<String, String>,
    healthy: bool,
}

impl Default for InMemoryConfigRepository {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryConfigRepository {
    /// The same rows the shared seed data writes.
    pub fn new() -> Self {
        Self {
            settings: [
                ("APP_NAME", "RefURL"),
                ("APP_VERSION", "1.0.0"),
                ("APP_DESCRIPTION", "REF URL Shortener Service"),
                ("MAINTENANCE_MODE", "false"),
                ("REGISTRATION_ENABLED", "true"),
                ("ANALYTICS_ENABLED", "true"),
            ]
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect(),
            healthy: true,
        }
    }

    /// Makes `ping` fail, so the health endpoint's unhappy path is testable.
    pub fn unhealthy() -> Self {
        Self {
            settings: HashMap::new(),
            healthy: false,
        }
    }
}

#[async_trait]
impl ConfigRepository for InMemoryConfigRepository {
    async fn all(&self) -> RepositoryResult<Vec<(String, String)>> {
        if !self.healthy {
            return Err(RepositoryError::Other(anyhow::anyhow!(
                "database is unreachable"
            )));
        }
        Ok(self
            .settings
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect())
    }

    async fn ping(&self) -> RepositoryResult<()> {
        if self.healthy {
            Ok(())
        } else {
            Err(RepositoryError::Other(anyhow::anyhow!(
                "database is unreachable"
            )))
        }
    }
}
