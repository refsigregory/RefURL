//! Logging.
//!
//! JSON in production, where a log aggregator reads it, and a readable
//! single-line format in development. `RUST_LOG` wins over `LOG_LEVEL` so an
//! operator can raise the level for one module without redeploying.

use anyhow::Context;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

use crate::config::Config;

pub fn init(config: &Config) -> anyhow::Result<()> {
    let filter = EnvFilter::try_from_default_env().or_else(|_| {
        // The dependencies' own logs are noisy at anything below `warn`, so
        // only this crate follows the configured level.
        EnvFilter::try_new(format!(
            "warn,refurl_api={level},tower_http={level}",
            level = config.log_level
        ))
    })?;

    let registry = tracing_subscriber::registry().with(filter);

    if config.log_format_json {
        registry
            .with(tracing_subscriber::fmt::layer().json().flatten_event(true))
            .try_init()
            .context("failed to install the JSON log subscriber")?;
    } else {
        registry
            .with(tracing_subscriber::fmt::layer().compact())
            .try_init()
            .context("failed to install the log subscriber")?;
    }

    Ok(())
}
