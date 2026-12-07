//! The health snapshot.
//!
//! A probe must stay cheap and must not fail the process: an unreachable
//! database makes the response say so, with a 503, rather than raising an
//! internal error.

use std::sync::Arc;
use std::time::Instant;

use chrono::Utc;

use crate::config::Config;
use crate::domain::health::{
    AppSettings, ConfigSnapshot, DatabaseHealth, DependencyStatus, HealthSnapshot, Status,
};
use crate::repository::{DynConfigRepository, DynUrlRepository};

pub struct HealthService {
    urls: DynUrlRepository,
    configs: DynConfigRepository,
    config: Arc<Config>,
    started_at: Instant,
}

impl HealthService {
    pub fn new(urls: DynUrlRepository, configs: DynConfigRepository, config: Arc<Config>) -> Self {
        Self {
            urls,
            configs,
            config,
            started_at: Instant::now(),
        }
    }

    /// Liveness and readiness: one trivial query, nothing else.
    pub async fn snapshot(&self) -> HealthSnapshot {
        let started = Instant::now();
        let database = match self.configs.ping().await {
            Ok(()) => DatabaseHealth {
                status: DependencyStatus::Connected,
                latency_ms: Some(started.elapsed().as_millis()),
            },
            Err(error) => {
                tracing::warn!(%error, "database health probe failed");
                DatabaseHealth {
                    status: DependencyStatus::Disconnected,
                    latency_ms: None,
                }
            }
        };

        HealthSnapshot {
            status: if matches!(database.status, DependencyStatus::Connected) {
                Status::Healthy
            } else {
                Status::Unhealthy
            },
            timestamp: Utc::now().to_rfc3339(),
            uptime_seconds: self.started_at.elapsed().as_secs(),
            version: env!("CARGO_PKG_VERSION"),
            environment: self.config.environment.as_str(),
            database,
            stats: None,
            config: None,
        }
    }

    /// Adds the link counters and the stored application settings. Not for a
    /// probe: it aggregates over `urls`.
    pub async fn detailed_snapshot(&self) -> HealthSnapshot {
        let mut snapshot = self.snapshot().await;

        snapshot.stats = match self.urls.stats().await {
            Ok(stats) => Some(stats),
            Err(error) => {
                tracing::warn!(%error, "failed to read link statistics");
                None
            }
        };

        let settings = match self.configs.all().await {
            Ok(rows) => AppSettings::from_rows(
                rows.iter()
                    .map(|(name, value)| (name.as_str(), value.as_str())),
            ),
            Err(error) => {
                tracing::warn!(%error, "failed to read the configs table");
                AppSettings::default()
            }
        };

        snapshot.config = Some(ConfigSnapshot {
            api_prefix: self.config.api_prefix.clone(),
            log_level: self.config.log_level.clone(),
            database_url: self.config.redacted_database_url(),
            app: settings,
        });

        snapshot
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::repository::memory::{InMemoryConfigRepository, InMemoryUrlRepository};
    use crate::test_support;

    fn service(healthy: bool) -> HealthService {
        HealthService::new(
            Arc::new(InMemoryUrlRepository::new()),
            if healthy {
                Arc::new(InMemoryConfigRepository::new())
            } else {
                Arc::new(InMemoryConfigRepository::unhealthy())
            },
            Arc::new(test_support::test_config()),
        )
    }

    #[tokio::test]
    async fn reports_healthy_when_the_database_answers() {
        let snapshot = service(true).snapshot().await;

        assert_eq!(snapshot.status, Status::Healthy);
        assert_eq!(snapshot.database.status, DependencyStatus::Connected);
        assert!(snapshot.database.latency_ms.is_some());
        assert!(
            snapshot.stats.is_none(),
            "the cheap probe aggregates nothing"
        );
    }

    #[tokio::test]
    async fn reports_unhealthy_when_the_database_does_not() {
        let snapshot = service(false).snapshot().await;

        assert_eq!(snapshot.status, Status::Unhealthy);
        assert_eq!(snapshot.database.status, DependencyStatus::Disconnected);
        assert!(snapshot.database.latency_ms.is_none());
    }

    #[tokio::test]
    async fn the_detailed_snapshot_adds_stats_and_settings() {
        let snapshot = service(true).detailed_snapshot().await;

        let stats = snapshot.stats.expect("stats are present");
        assert_eq!(stats.total_urls, 0);
        assert_eq!(stats.total_clicks, 0);

        let config = snapshot.config.expect("config is present");
        assert_eq!(config.app.name.as_deref(), Some("RefURL"));
        assert!(!config.app.maintenance_mode);
    }

    #[tokio::test]
    async fn the_detailed_snapshot_never_publishes_the_database_password() {
        let snapshot = service(true).detailed_snapshot().await;
        let config = snapshot.config.expect("config is present");

        assert!(!config.database_url.contains("password"), "{config:?}");
    }
}
