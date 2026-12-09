//! Process configuration, read once at start-up from the environment.
//!
//! Every value has a safe default for local development, and the loader
//! refuses to start a production process that still relies on a development
//! secret. Configuration is immutable afterwards: it is shared as
//! `Arc<Config>` and never re-read.

use std::env::{self, VarError};
use std::net::{IpAddr, Ipv4Addr};
use std::str::FromStr;
use std::time::Duration;

/// The development fallback for `JWT_SECRET`. Rejected outside development.
const DEV_JWT_SECRET: &str = "development-only-insecure-secret";

/// Shortest secret accepted in production: HS256 keys below 32 bytes weaken
/// the MAC well before brute force becomes interesting elsewhere.
const MIN_PRODUCTION_SECRET_LEN: usize = 32;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("environment variable {name} is not valid UTF-8")]
    NotUnicode { name: &'static str },
    #[error("environment variable {name} has an invalid value: {reason}")]
    Invalid { name: &'static str, reason: String },
    #[error("environment variable {name} is required when APP_ENV=production")]
    MissingInProduction { name: &'static str },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    Development,
    Test,
    Production,
}

impl Environment {
    pub fn is_production(self) -> bool {
        matches!(self, Environment::Production)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Environment::Development => "development",
            Environment::Test => "test",
            Environment::Production => "production",
        }
    }
}

impl FromStr for Environment {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "development" | "dev" | "local" => Ok(Environment::Development),
            "test" | "testing" => Ok(Environment::Test),
            "production" | "prod" => Ok(Environment::Production),
            other => Err(format!(
                "expected development, test or production, got {other:?}"
            )),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DatabaseConfig {
    /// Connection string. Built from the `DB_*` parts when `DATABASE_URL` is
    /// unset, so the repository's shared `.env` works unchanged.
    pub url: String,
    pub max_connections: u32,
    pub min_connections: u32,
    pub acquire_timeout: Duration,
    /// Applied to every connection as Postgres' `statement_timeout`, so one
    /// slow query cannot hold a pool connection indefinitely.
    pub statement_timeout: Duration,
}

#[derive(Debug, Clone)]
pub struct JwtConfig {
    pub secret: String,
    pub ttl: Duration,
    pub issuer: String,
    pub audience: String,
}

#[derive(Debug, Clone)]
pub struct RateLimitConfig {
    pub enabled: bool,
    /// Requests per minute allowed per client for the whole API.
    pub per_minute: u32,
    /// Requests per minute allowed per client for `/auth/*`, which is the
    /// surface worth guessing against.
    pub auth_per_minute: u32,
    pub burst: u32,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub environment: Environment,
    pub host: IpAddr,
    pub port: u16,
    pub log_level: String,
    pub log_format_json: bool,
    pub api_prefix: String,
    /// Public origin used to build the absolute short link in responses.
    pub public_base_url: String,
    pub database: DatabaseConfig,
    pub jwt: JwtConfig,
    pub cors_allowed_origins: Vec<String>,
    pub rate_limit: RateLimitConfig,
    /// Honour `X-Forwarded-For` when picking the client IP. Only turn this on
    /// behind a proxy that overwrites the header, otherwise clients can spoof
    /// their way around the rate limiter.
    pub trust_proxy: bool,
    pub request_timeout: Duration,
    pub max_body_bytes: usize,
    pub short_code_length: usize,
    pub max_url_length: usize,
}

impl Config {
    /// Reads the configuration from the process environment.
    pub fn from_env() -> Result<Self, ConfigError> {
        let environment = parse_env::<Environment>("APP_ENV")
            .transpose()
            .or_else(|| parse_env::<Environment>("NODE_ENV").transpose())
            .transpose()?
            .unwrap_or(Environment::Development);

        let port = parse_env::<u16>("PORT")?
            .or(parse_env::<u16>("APP_PORT")?)
            .unwrap_or(8080);

        let jwt_secret = match var("JWT_SECRET")? {
            Some(secret) if !secret.trim().is_empty() => secret,
            _ if environment.is_production() => {
                return Err(ConfigError::MissingInProduction { name: "JWT_SECRET" })
            }
            _ => DEV_JWT_SECRET.to_owned(),
        };

        if environment.is_production() && jwt_secret.len() < MIN_PRODUCTION_SECRET_LEN {
            return Err(ConfigError::Invalid {
                name: "JWT_SECRET",
                reason: format!("must be at least {MIN_PRODUCTION_SECRET_LEN} bytes long"),
            });
        }

        let cors_allowed_origins = var("CORS_ALLOWED_ORIGINS")?
            .map(|raw| {
                raw.split(',')
                    .map(str::trim)
                    .filter(|origin| !origin.is_empty())
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_else(|| {
                if environment.is_production() {
                    vec!["https://url.ref.si".to_owned()]
                } else {
                    vec![
                        "http://localhost:3000".to_owned(),
                        "http://localhost:3001".to_owned(),
                        "http://localhost:5173".to_owned(),
                    ]
                }
            });

        if environment.is_production() && cors_allowed_origins.iter().any(|o| o == "*") {
            return Err(ConfigError::Invalid {
                name: "CORS_ALLOWED_ORIGINS",
                reason: "a wildcard origin is not allowed in production".to_owned(),
            });
        }

        let short_code_length = parse_env::<usize>("SHORT_CODE_LENGTH")?.unwrap_or(6);
        if !(4..=10).contains(&short_code_length) {
            return Err(ConfigError::Invalid {
                name: "SHORT_CODE_LENGTH",
                reason: "must be between 4 and 10 to fit urls.short_code".to_owned(),
            });
        }

        Ok(Self {
            environment,
            host: parse_env::<IpAddr>("HOST")?.unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED)),
            port,
            log_level: var("LOG_LEVEL")?.unwrap_or_else(|| "info".to_owned()),
            log_format_json: parse_env::<bool>("LOG_FORMAT_JSON")?
                .unwrap_or(environment.is_production()),
            api_prefix: normalise_prefix(var("API_PREFIX")?.unwrap_or_else(|| "/api".to_owned())),
            public_base_url: var("PUBLIC_BASE_URL")?
                .unwrap_or_else(|| format!("http://localhost:{port}"))
                .trim_end_matches('/')
                .to_owned(),
            database: DatabaseConfig {
                url: database_url()?,
                max_connections: parse_env::<u32>("DB_MAX_CONNECTIONS")?.unwrap_or(10),
                min_connections: parse_env::<u32>("DB_MIN_CONNECTIONS")?.unwrap_or(1),
                acquire_timeout: secs("DB_ACQUIRE_TIMEOUT_SECONDS", 5)?,
                statement_timeout: secs("DB_STATEMENT_TIMEOUT_SECONDS", 10)?,
            },
            jwt: JwtConfig {
                secret: jwt_secret,
                ttl: duration_env("JWT_EXPIRES_IN", Duration::from_secs(24 * 60 * 60))?,
                issuer: var("JWT_ISSUER")?.unwrap_or_else(|| "refurl".to_owned()),
                audience: var("JWT_AUDIENCE")?.unwrap_or_else(|| "refurl-api".to_owned()),
            },
            cors_allowed_origins,
            rate_limit: RateLimitConfig {
                enabled: parse_env::<bool>("RATE_LIMIT_ENABLED")?.unwrap_or(true),
                per_minute: parse_env::<u32>("RATE_LIMIT_PER_MINUTE")?.unwrap_or(120),
                auth_per_minute: parse_env::<u32>("RATE_LIMIT_AUTH_PER_MINUTE")?.unwrap_or(10),
                burst: parse_env::<u32>("RATE_LIMIT_BURST")?.unwrap_or(20),
            },
            trust_proxy: parse_env::<bool>("TRUST_PROXY")?.unwrap_or(false),
            request_timeout: secs("REQUEST_TIMEOUT_SECONDS", 15)?,
            max_body_bytes: parse_env::<usize>("MAX_BODY_BYTES")?.unwrap_or(64 * 1024),
            short_code_length,
            max_url_length: parse_env::<usize>("MAX_URL_LENGTH")?.unwrap_or(2048),
        })
    }

    /// Mirrors the Express backend: secrets never reach a response body.
    pub fn redacted_database_url(&self) -> String {
        match url::Url::parse(&self.database.url) {
            Ok(mut parsed) => {
                if parsed.password().is_some() {
                    let _ = parsed.set_password(Some("******"));
                }
                parsed.to_string()
            }
            Err(_) => "invalid-url".to_owned(),
        }
    }
}

fn var(name: &'static str) -> Result<Option<String>, ConfigError> {
    match env::var(name) {
        Ok(value) if value.trim().is_empty() => Ok(None),
        Ok(value) => Ok(Some(value)),
        Err(VarError::NotPresent) => Ok(None),
        Err(VarError::NotUnicode(_)) => Err(ConfigError::NotUnicode { name }),
    }
}

fn parse_env<T>(name: &'static str) -> Result<Option<T>, ConfigError>
where
    T: FromStr,
    T::Err: std::fmt::Display,
{
    match var(name)? {
        None => Ok(None),
        Some(raw) => raw
            .trim()
            .parse::<T>()
            .map(Some)
            .map_err(|reason| ConfigError::Invalid {
                name,
                reason: reason.to_string(),
            }),
    }
}

fn secs(name: &'static str, default: u64) -> Result<Duration, ConfigError> {
    Ok(Duration::from_secs(
        parse_env::<u64>(name)?.unwrap_or(default),
    ))
}

/// Accepts both plain seconds and the `24h` / `30m` / `45s` / `7d` shorthand
/// the other backends use for `JWT_EXPIRES_IN`.
fn duration_env(name: &'static str, default: Duration) -> Result<Duration, ConfigError> {
    let Some(raw) = var(name)? else {
        return Ok(default);
    };
    parse_duration(raw.trim()).map_err(|reason| ConfigError::Invalid { name, reason })
}

pub(crate) fn parse_duration(raw: &str) -> Result<Duration, String> {
    if raw.is_empty() {
        return Err("must not be empty".to_owned());
    }

    let (digits, multiplier) = match raw.as_bytes()[raw.len() - 1] {
        b's' => (&raw[..raw.len() - 1], 1),
        b'm' => (&raw[..raw.len() - 1], 60),
        b'h' => (&raw[..raw.len() - 1], 60 * 60),
        b'd' => (&raw[..raw.len() - 1], 24 * 60 * 60),
        _ => (raw, 1),
    };

    let amount: u64 = digits
        .trim()
        .parse()
        .map_err(|_| format!("{raw:?} is not a duration such as 3600, 45s, 30m, 24h or 7d"))?;

    amount
        .checked_mul(multiplier)
        .map(Duration::from_secs)
        .ok_or_else(|| format!("{raw:?} overflows a duration"))
}

/// Builds the connection string, preferring an explicit `DATABASE_URL` and
/// otherwise assembling the `DB_*` parts shared with the other backends.
fn database_url() -> Result<String, ConfigError> {
    if let Some(url) = var("DATABASE_URL")? {
        return Ok(url);
    }

    let host = var("DB_HOST")?.unwrap_or_else(|| "localhost".to_owned());
    let port = parse_env::<u16>("DB_PORT")?.unwrap_or(5432);
    let name = var("DB_NAME")?.unwrap_or_else(|| "refurl".to_owned());
    let user = var("DB_USER")?.unwrap_or_else(|| "postgres".to_owned());
    let password = var("DB_PASSWORD")?.unwrap_or_else(|| "password".to_owned());
    let ssl_mode = var("DB_SSL_MODE")?.unwrap_or_else(|| "disable".to_owned());

    let mut url = url::Url::parse("postgres://placeholder").expect("static URL is valid");
    url.set_host(Some(&host))
        .map_err(|reason| ConfigError::Invalid {
            name: "DB_HOST",
            reason: reason.to_string(),
        })?;
    url.set_port(Some(port)).map_err(|_| ConfigError::Invalid {
        name: "DB_PORT",
        reason: "cannot be set on this URL".to_owned(),
    })?;
    url.set_username(&user).map_err(|_| ConfigError::Invalid {
        name: "DB_USER",
        reason: "cannot be set on this URL".to_owned(),
    })?;
    url.set_password(Some(&password))
        .map_err(|_| ConfigError::Invalid {
            name: "DB_PASSWORD",
            reason: "cannot be set on this URL".to_owned(),
        })?;
    url.set_path(&name);
    url.query_pairs_mut().append_pair("sslmode", &ssl_mode);

    Ok(url.to_string())
}

fn normalise_prefix(prefix: String) -> String {
    let trimmed = prefix.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with('/') {
        trimmed.to_owned()
    } else {
        format!("/{trimmed}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_duration_shorthand() {
        assert_eq!(parse_duration("45s").unwrap(), Duration::from_secs(45));
        assert_eq!(parse_duration("30m").unwrap(), Duration::from_secs(1_800));
        assert_eq!(parse_duration("24h").unwrap(), Duration::from_secs(86_400));
        assert_eq!(parse_duration("7d").unwrap(), Duration::from_secs(604_800));
        assert_eq!(parse_duration("3600").unwrap(), Duration::from_secs(3_600));
    }

    #[test]
    fn rejects_nonsense_durations() {
        assert!(parse_duration("").is_err());
        assert!(parse_duration("soon").is_err());
        assert!(parse_duration("-1h").is_err());
    }

    #[test]
    fn normalises_api_prefix() {
        assert_eq!(normalise_prefix("api".to_owned()), "/api");
        assert_eq!(normalise_prefix("/api/".to_owned()), "/api");
        assert_eq!(normalise_prefix("/".to_owned()), "");
    }

    #[test]
    fn parses_environment_aliases() {
        assert_eq!(
            "PROD".parse::<Environment>().unwrap(),
            Environment::Production
        );
        assert_eq!(
            "dev".parse::<Environment>().unwrap(),
            Environment::Development
        );
        assert!("staging".parse::<Environment>().is_err());
    }

    #[test]
    fn redacts_the_database_password() {
        let config = Config {
            environment: Environment::Test,
            host: IpAddr::V4(Ipv4Addr::LOCALHOST),
            port: 8080,
            log_level: "info".to_owned(),
            log_format_json: false,
            api_prefix: "/api".to_owned(),
            public_base_url: "http://localhost:8080".to_owned(),
            database: DatabaseConfig {
                url: "postgres://refurl:s3cret@db:5432/refurl?sslmode=disable".to_owned(),
                max_connections: 1,
                min_connections: 1,
                acquire_timeout: Duration::from_secs(1),
                statement_timeout: Duration::from_secs(1),
            },
            jwt: JwtConfig {
                secret: "x".repeat(32),
                ttl: Duration::from_secs(60),
                issuer: "refurl".to_owned(),
                audience: "refurl-api".to_owned(),
            },
            cors_allowed_origins: vec![],
            rate_limit: RateLimitConfig {
                enabled: false,
                per_minute: 1,
                auth_per_minute: 1,
                burst: 1,
            },
            trust_proxy: false,
            request_timeout: Duration::from_secs(1),
            max_body_bytes: 1,
            short_code_length: 6,
            max_url_length: 2048,
        };

        let redacted = config.redacted_database_url();
        assert!(redacted.contains("******"), "{redacted}");
        assert!(!redacted.contains("s3cret"), "{redacted}");
    }
}
