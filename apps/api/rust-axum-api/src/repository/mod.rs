//! Storage ports.
//!
//! The services depend on these traits, not on Postgres. That keeps SQL out
//! of the business rules, and it lets the integration tests drive the whole
//! HTTP stack against the in-memory implementation without a database.

use std::sync::Arc;

use async_trait::async_trait;

use crate::domain::health::UrlStats;
use crate::domain::url::{NewUrl, Url, UrlPatch};
use crate::domain::user::{NewUser, User};

#[cfg(any(test, feature = "test-utils"))]
pub mod memory;
pub mod postgres;

#[derive(Debug, thiserror::Error)]
pub enum RepositoryError {
    /// A unique index rejected the write. `constraint` is the index name when
    /// the driver reports one, which is what lets a service turn a race into
    /// the right message instead of a 500.
    #[error("unique constraint {constraint:?} violated")]
    UniqueViolation { constraint: Option<String> },

    /// A foreign key rejected the write, for instance a link whose owner no
    /// longer exists.
    #[error("foreign key constraint {constraint:?} violated")]
    ForeignKeyViolation { constraint: Option<String> },

    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

impl RepositoryError {
    pub fn violates(&self, constraint_name: &str) -> bool {
        match self {
            RepositoryError::UniqueViolation { constraint }
            | RepositoryError::ForeignKeyViolation { constraint } => {
                constraint.as_deref() == Some(constraint_name)
            }
            RepositoryError::Other(_) => false,
        }
    }
}

pub type RepositoryResult<T> = Result<T, RepositoryError>;

pub type DynUserRepository = Arc<dyn UserRepository>;
pub type DynUrlRepository = Arc<dyn UrlRepository>;
pub type DynConfigRepository = Arc<dyn ConfigRepository>;

#[async_trait]
pub trait UserRepository: Send + Sync + 'static {
    async fn find_by_email(&self, email: &str) -> RepositoryResult<Option<User>>;
    async fn find_by_id(&self, id: i64) -> RepositoryResult<Option<User>>;
    /// Inserts a user, failing with [`RepositoryError::UniqueViolation`] when
    /// the email is taken. The check belongs here, in the index, rather than
    /// in a read before the write, which two concurrent sign-ups would pass.
    async fn insert(&self, user: NewUser) -> RepositoryResult<User>;
}

#[async_trait]
pub trait UrlRepository: Send + Sync + 'static {
    async fn insert(&self, url: NewUrl) -> RepositoryResult<Url>;

    /// Reads one link, scoped to its owner. Every owner-scoped method takes
    /// the owner as an argument instead of filtering afterwards, so a handler
    /// cannot forget the check and read somebody else's link.
    async fn find_for_owner(&self, id: i64, owner: i64) -> RepositoryResult<Option<Url>>;

    async fn list_for_owner(&self, owner: i64) -> RepositoryResult<Vec<Url>>;

    async fn update_for_owner(
        &self,
        id: i64,
        owner: i64,
        patch: UrlPatch,
    ) -> RepositoryResult<Option<Url>>;

    async fn delete_for_owner(&self, id: i64, owner: i64) -> RepositoryResult<bool>;

    /// Resolves a short code and records the click in the same statement, so
    /// concurrent visitors cannot lose a count between a read and a write.
    async fn resolve_and_record_click(&self, short_code: &str) -> RepositoryResult<Option<Url>>;

    async fn short_code_exists(&self, short_code: &str) -> RepositoryResult<bool>;

    async fn stats(&self) -> RepositoryResult<UrlStats>;
}

#[async_trait]
pub trait ConfigRepository: Send + Sync + 'static {
    /// The shared `configs` table, as `(CONFIG_NAME, CONFIG_VALUE)` pairs.
    async fn all(&self) -> RepositoryResult<Vec<(String, String)>>;
    /// Round trip of a trivial query, used by the health endpoint.
    async fn ping(&self) -> RepositoryResult<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifies_the_violated_constraint() {
        let error = RepositoryError::UniqueViolation {
            constraint: Some("idx_short_code".to_owned()),
        };

        assert!(error.violates("idx_short_code"));
        assert!(!error.violates("idx_email"));
        assert!(!RepositoryError::Other(anyhow::anyhow!("x")).violates("idx_email"));
    }
}
