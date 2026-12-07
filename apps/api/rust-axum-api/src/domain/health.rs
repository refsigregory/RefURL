//! The health snapshot served to orchestrators and to the dashboard.
//!
//! Two levels, as in the other backends: `/health` is cheap enough for a
//! liveness probe, `/health/detailed` adds the stored application settings.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Healthy,
    Unhealthy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DependencyStatus {
    Connected,
    Disconnected,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct DatabaseHealth {
    pub status: DependencyStatus,
    /// Round trip of the probe query, absent when it failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<u128>,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct UrlStats {
    pub total_urls: i64,
    pub total_clicks: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct HealthSnapshot {
    pub status: Status,
    pub timestamp: String,
    pub uptime_seconds: u64,
    pub version: &'static str,
    pub environment: &'static str,
    pub database: DatabaseHealth,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stats: Option<UrlStats>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<ConfigSnapshot>,
}

/// The parts of the configuration that are safe to publish. The database URL
/// is redacted before it gets here; no secret has a field at all.
#[derive(Debug, Clone, Serialize)]
pub struct ConfigSnapshot {
    pub api_prefix: String,
    pub log_level: String,
    pub database_url: String,
    pub app: AppSettings,
}

/// Application settings read from the shared `configs` table.
#[derive(Debug, Clone, Default, Serialize)]
pub struct AppSettings {
    pub name: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
    pub maintenance_mode: bool,
    pub registration_enabled: bool,
    pub analytics_enabled: bool,
}

impl AppSettings {
    /// Reads the `CONFIG_NAME`/`CONFIG_VALUE` rows, defaulting a missing flag
    /// to the safe value: registration stays open, maintenance stays off.
    pub fn from_rows<'a, I>(rows: I) -> Self
    where
        I: IntoIterator<Item = (&'a str, &'a str)>,
    {
        let mut settings = Self {
            registration_enabled: true,
            ..Self::default()
        };

        for (name, value) in rows {
            match name {
                "APP_NAME" => settings.name = Some(value.to_owned()),
                "APP_VERSION" => settings.version = Some(value.to_owned()),
                "APP_DESCRIPTION" => settings.description = Some(value.to_owned()),
                "MAINTENANCE_MODE" => settings.maintenance_mode = is_truthy(value),
                "REGISTRATION_ENABLED" => settings.registration_enabled = is_truthy(value),
                "ANALYTICS_ENABLED" => settings.analytics_enabled = is_truthy(value),
                _ => {}
            }
        }

        settings
    }
}

fn is_truthy(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "true" | "1" | "yes" | "on"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_configs_table() {
        let settings = AppSettings::from_rows([
            ("APP_NAME", "RefURL"),
            ("APP_VERSION", "1.0.0"),
            ("MAINTENANCE_MODE", "false"),
            ("ANALYTICS_ENABLED", "true"),
            ("RATE_LIMIT_PER_HOUR", "100"),
        ]);

        assert_eq!(settings.name.as_deref(), Some("RefURL"));
        assert_eq!(settings.version.as_deref(), Some("1.0.0"));
        assert!(!settings.maintenance_mode);
        assert!(settings.analytics_enabled);
        assert!(settings.registration_enabled, "defaults to open");
    }

    #[test]
    fn accepts_the_usual_spellings_of_true() {
        for value in ["true", "TRUE", " yes ", "1", "on"] {
            assert!(is_truthy(value), "{value} should be true");
        }
        for value in ["false", "0", "no", "", "maybe"] {
            assert!(!is_truthy(value), "{value} should be false");
        }
    }
}
