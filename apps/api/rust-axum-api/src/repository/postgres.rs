//! Postgres implementations of the storage ports.
//!
//! Every statement is a parameterised query, so no value a client sends is
//! ever concatenated into SQL. The queries are checked at runtime rather than
//! at compile time on purpose: the schema is owned by the shared Atlas
//! migrations, and a build of this crate must not need a live database.

use std::time::Duration;

use anyhow::Context;
use async_trait::async_trait;
use sqlx::postgres::{PgPool, PgPoolOptions};
use sqlx::Row;

use crate::config::DatabaseConfig;
use crate::domain::health::UrlStats;
use crate::domain::url::{NewUrl, Url, UrlPatch};
use crate::domain::user::{NewUser, User};
use crate::repository::{
    ConfigRepository, RepositoryError, RepositoryResult, UrlRepository, UserRepository,
};

/// Columns of `urls`, listed explicitly so that a schema change adds a column
/// without silently changing what this code reads.
const URL_COLUMNS: &str =
    "id, owner, original_url, short_code, title, clicks, created_at, clicks_at";

const USER_COLUMNS: &str = "id, name, email, password, created_at, updated_at";

/// Opens the connection pool and proves the database is reachable.
pub async fn connect(config: &DatabaseConfig) -> anyhow::Result<PgPool> {
    // A statement that hangs holds a pool connection, which is how one slow
    // query becomes an outage. Setting this on every new connection bounds
    // every statement the pool will ever run.
    let statement_timeout_ms = config.statement_timeout.as_millis();

    PgPoolOptions::new()
        .max_connections(config.max_connections)
        .min_connections(config.min_connections)
        .acquire_timeout(config.acquire_timeout)
        // Recycle idle connections so a restarted database or a proxy's idle
        // timeout does not leave stale handles in the pool.
        .idle_timeout(Some(Duration::from_secs(10 * 60)))
        .max_lifetime(Some(Duration::from_secs(30 * 60)))
        .test_before_acquire(true)
        .after_connect(move |conn, _meta| {
            Box::pin(async move {
                sqlx::query(&format!("SET statement_timeout = {statement_timeout_ms}"))
                    .execute(&mut *conn)
                    .await?;
                Ok(())
            })
        })
        .connect(&config.url)
        .await
        .context("failed to connect to Postgres")
}

fn map_error(error: sqlx::Error) -> RepositoryError {
    if let sqlx::Error::Database(db_error) = &error {
        let constraint = db_error.constraint().map(str::to_owned);
        match db_error.code().as_deref() {
            // 23505 unique_violation, 23503 foreign_key_violation
            Some("23505") => return RepositoryError::UniqueViolation { constraint },
            Some("23503") => return RepositoryError::ForeignKeyViolation { constraint },
            _ => {}
        }
    }
    RepositoryError::Other(anyhow::Error::new(error).context("database query failed"))
}

pub struct PostgresUserRepository {
    pool: PgPool,
}

impl PostgresUserRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl UserRepository for PostgresUserRepository {
    async fn find_by_email(&self, email: &str) -> RepositoryResult<Option<User>> {
        sqlx::query_as::<_, User>(&format!(
            "SELECT {USER_COLUMNS} FROM users WHERE lower(email) = lower($1)"
        ))
        .bind(email)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_error)
    }

    async fn find_by_id(&self, id: i64) -> RepositoryResult<Option<User>> {
        sqlx::query_as::<_, User>(&format!("SELECT {USER_COLUMNS} FROM users WHERE id = $1"))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(map_error)
    }

    async fn insert(&self, user: NewUser) -> RepositoryResult<User> {
        sqlx::query_as::<_, User>(&format!(
            "INSERT INTO users (name, email, password) \
             VALUES ($1, $2, $3) \
             RETURNING {USER_COLUMNS}"
        ))
        .bind(&user.name)
        .bind(&user.email)
        .bind(&user.password_hash)
        .fetch_one(&self.pool)
        .await
        .map_err(map_error)
    }
}

pub struct PostgresUrlRepository {
    pool: PgPool,
}

impl PostgresUrlRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl UrlRepository for PostgresUrlRepository {
    async fn insert(&self, url: NewUrl) -> RepositoryResult<Url> {
        sqlx::query_as::<_, Url>(&format!(
            "INSERT INTO urls (owner, original_url, short_code, title, clicks, clicks_at) \
             VALUES ($1, $2, $3, $4, 0, CURRENT_TIMESTAMP) \
             RETURNING {URL_COLUMNS}"
        ))
        .bind(url.owner)
        .bind(&url.original_url)
        .bind(&url.short_code)
        .bind(url.title.as_deref())
        .fetch_one(&self.pool)
        .await
        .map_err(map_error)
    }

    async fn find_for_owner(&self, id: i64, owner: i64) -> RepositoryResult<Option<Url>> {
        sqlx::query_as::<_, Url>(&format!(
            "SELECT {URL_COLUMNS} FROM urls WHERE id = $1 AND owner = $2"
        ))
        .bind(id)
        .bind(owner)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_error)
    }

    async fn list_for_owner(&self, owner: i64) -> RepositoryResult<Vec<Url>> {
        sqlx::query_as::<_, Url>(&format!(
            "SELECT {URL_COLUMNS} FROM urls WHERE owner = $1 ORDER BY created_at DESC, id DESC"
        ))
        .bind(owner)
        .fetch_all(&self.pool)
        .await
        .map_err(map_error)
    }

    async fn update_for_owner(
        &self,
        id: i64,
        owner: i64,
        patch: UrlPatch,
    ) -> RepositoryResult<Option<Url>> {
        // COALESCE keeps the update to one statement and one round trip; a
        // null parameter means "leave this column alone".
        sqlx::query_as::<_, Url>(&format!(
            "UPDATE urls SET \
                original_url = COALESCE($3, original_url), \
                short_code = COALESCE($4, short_code), \
                title = COALESCE($5, title) \
             WHERE id = $1 AND owner = $2 \
             RETURNING {URL_COLUMNS}"
        ))
        .bind(id)
        .bind(owner)
        .bind(patch.original_url.as_deref())
        .bind(patch.short_code.as_deref())
        .bind(patch.title.as_deref())
        .fetch_optional(&self.pool)
        .await
        .map_err(map_error)
    }

    async fn delete_for_owner(&self, id: i64, owner: i64) -> RepositoryResult<bool> {
        let result = sqlx::query("DELETE FROM urls WHERE id = $1 AND owner = $2")
            .bind(id)
            .bind(owner)
            .execute(&self.pool)
            .await
            .map_err(map_error)?;

        Ok(result.rows_affected() > 0)
    }

    async fn resolve_and_record_click(&self, short_code: &str) -> RepositoryResult<Option<Url>> {
        sqlx::query_as::<_, Url>(&format!(
            "UPDATE urls SET clicks = clicks + 1, clicks_at = CURRENT_TIMESTAMP \
             WHERE short_code = $1 \
             RETURNING {URL_COLUMNS}"
        ))
        .bind(short_code)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_error)
    }

    async fn short_code_exists(&self, short_code: &str) -> RepositoryResult<bool> {
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM urls WHERE short_code = $1)")
                .bind(short_code)
                .fetch_one(&self.pool)
                .await
                .map_err(map_error)?;

        Ok(exists)
    }

    async fn stats(&self) -> RepositoryResult<UrlStats> {
        let row = sqlx::query(
            "SELECT COUNT(*)::bigint AS total_urls, \
                    COALESCE(SUM(clicks), 0)::bigint AS total_clicks \
             FROM urls",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(map_error)?;

        Ok(UrlStats {
            total_urls: row.try_get("total_urls").map_err(map_error)?,
            total_clicks: row.try_get("total_clicks").map_err(map_error)?,
        })
    }
}

pub struct PostgresConfigRepository {
    pool: PgPool,
}

impl PostgresConfigRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ConfigRepository for PostgresConfigRepository {
    async fn all(&self) -> RepositoryResult<Vec<(String, String)>> {
        // The shared schema uses quoted upper-case column names here.
        let rows = sqlx::query(r#"SELECT "CONFIG_NAME", "CONFIG_VALUE" FROM configs"#)
            .fetch_all(&self.pool)
            .await
            .map_err(map_error)?;

        rows.into_iter()
            .map(|row| {
                Ok((
                    row.try_get("CONFIG_NAME").map_err(map_error)?,
                    row.try_get("CONFIG_VALUE").map_err(map_error)?,
                ))
            })
            .collect()
    }

    async fn ping(&self) -> RepositoryResult<()> {
        sqlx::query("SELECT 1")
            .fetch_one(&self.pool)
            .await
            .map_err(map_error)?;
        Ok(())
    }
}
