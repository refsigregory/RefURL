//! RefURL's Rust backend.
//!
//! The crate is split into four layers, each depending only on the one below:
//!
//! - [`http`] turns requests into service calls and results into responses.
//! - [`service`] holds the product's rules and is the only layer that
//!   decides anything.
//! - [`repository`] defines storage ports, with a Postgres implementation
//!   and an in-memory one for tests.
//! - [`domain`] holds the types, and the validation they enforce on
//!   themselves.
//!
//! A binary is a thin wrapper around [`run`]; the library exists so the
//! integration tests can build the same application over a different store.

pub mod config;
pub mod domain;
pub mod error;
pub mod http;
pub mod repository;
pub mod security;
pub mod service;
pub mod state;
pub mod telemetry;
pub mod validation;

#[cfg(any(test, feature = "test-utils"))]
pub mod test_support;

use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context;
use tokio::net::TcpListener;
use tokio::signal;

use crate::config::Config;
use crate::repository::postgres::{
    self, PostgresConfigRepository, PostgresUrlRepository, PostgresUserRepository,
};
use crate::state::AppState;

/// Starts the service: connects to Postgres, builds the application and
/// serves until a shutdown signal arrives.
pub async fn run(config: Config) -> anyhow::Result<()> {
    let config = Arc::new(config);

    let pool = postgres::connect(&config.database).await?;
    tracing::info!("connected to the database");

    let state = AppState::new(
        Arc::clone(&config),
        Arc::new(PostgresUserRepository::new(pool.clone())),
        Arc::new(PostgresUrlRepository::new(pool.clone())),
        Arc::new(PostgresConfigRepository::new(pool.clone())),
    )?;

    let app = http::router::build(state)?;

    let address = SocketAddr::new(config.host, config.port);
    let listener = TcpListener::bind(address)
        .await
        .with_context(|| format!("failed to bind {address}"))?;

    tracing::info!(
        address = %listener.local_addr().context("failed to read the bound address")?,
        environment = config.environment.as_str(),
        api_prefix = %config.api_prefix,
        "serving"
    );

    // `ConnectInfo` is what gives the rate limiter a client address.
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .context("server error")?;

    // In-flight requests have finished by here; close the pool so Postgres
    // is not left waiting on its side of the sockets.
    pool.close().await;
    tracing::info!("shut down cleanly");

    Ok(())
}

/// Resolves on SIGINT or SIGTERM, so a container stop drains in flight work
/// instead of cutting it off.
async fn shutdown_signal() {
    let interrupt = async {
        signal::ctrl_c()
            .await
            .expect("failed to listen for a interrupt signal");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to listen for a termination signal")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = interrupt => tracing::info!("received an interrupt signal, draining"),
        () = terminate => tracing::info!("received a termination signal, draining"),
    }
}
