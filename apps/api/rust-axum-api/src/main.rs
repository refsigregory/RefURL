//! Entry point: read the configuration, start logging, hand over to the
//! library. Anything that can fail here fails loudly, before the port is
//! bound, so a misconfigured deployment never serves traffic.

use refurl_api::config::Config;
use refurl_api::{run, telemetry};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config = Config::from_env()?;
    telemetry::init(&config)?;

    if let Err(error) = run(config).await {
        // `{:#}` keeps the whole context chain on one line for the log.
        tracing::error!(error = format!("{error:#}"), "the service stopped");
        return Err(error);
    }

    Ok(())
}
