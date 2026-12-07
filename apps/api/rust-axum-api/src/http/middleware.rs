//! Middleware written for this service: per-client rate limiting.
//!
//! Everything generic (tracing, CORS, compression, timeouts, body limits,
//! request ids, security headers) comes from `tower-http` and is assembled in
//! [`crate::http::router`].

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{ConnectInfo, Request, State};
use axum::http::HeaderMap;
use axum::middleware::Next;
use axum::response::Response;
use governor::clock::{Clock, DefaultClock};
use governor::state::keyed::DefaultKeyedStateStore;
use governor::{Quota, RateLimiter};

use crate::error::ApiError;

type KeyedLimiter = RateLimiter<IpAddr, DefaultKeyedStateStore<IpAddr>, DefaultClock>;

/// A rate limiter keyed by client IP.
///
/// The limiter lives in the process, which is the right trade for a starter:
/// no shared store to run, and a horizontally scaled deployment multiplies
/// the limit by the number of instances rather than failing open. A shared
/// Redis store is the upgrade path when that matters.
pub struct IpRateLimiter {
    limiter: Arc<KeyedLimiter>,
    trust_proxy: bool,
}

impl IpRateLimiter {
    /// `per_minute` requests sustained, absorbing bursts of up to `burst`.
    pub fn new(per_minute: u32, burst: u32, trust_proxy: bool) -> anyhow::Result<Arc<Self>> {
        let per_minute = NonZeroU32::new(per_minute)
            .ok_or_else(|| anyhow::anyhow!("a rate limit of zero would reject every request"))?;
        let burst = NonZeroU32::new(burst.max(per_minute.get()))
            .ok_or_else(|| anyhow::anyhow!("burst must be greater than zero"))?;

        let limiter = Arc::new(RateLimiter::keyed(
            Quota::per_minute(per_minute).allow_burst(burst),
        ));

        // Keyed state grows with the number of distinct clients, so prune the
        // entries that no longer hold any state. Without this, a long run
        // against many addresses is an unbounded map.
        let for_cleanup = Arc::clone(&limiter);
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(60));
            loop {
                ticker.tick().await;
                for_cleanup.retain_recent();
            }
        });

        Ok(Arc::new(Self {
            limiter,
            trust_proxy,
        }))
    }

    fn check(&self, key: IpAddr) -> Result<(), Duration> {
        self.limiter
            .check_key(&key)
            .map_err(|not_until| not_until.wait_time_from(DefaultClock::default().now()))
    }
}

/// Rejects a client that is over its quota with `429` and a `Retry-After`.
pub async fn rate_limit(
    State(limiter): State<Arc<IpRateLimiter>>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    // Read the peer address from the extensions rather than through the
    // `ConnectInfo` extractor: a request that did not arrive over TCP, as in
    // a test, has none, and that must not be a rejection.
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(address)| *address);

    let client_ip = client_ip(request.headers(), peer, limiter.trust_proxy);

    if let Err(wait) = limiter.check(client_ip) {
        tracing::warn!(%client_ip, "rate limited a client");
        return Err(ApiError::TooManyRequests {
            // Round up: a `Retry-After: 0` invites an immediate retry.
            retry_after_seconds: wait.as_secs().max(1),
        });
    }

    Ok(next.run(request).await)
}

/// Works out who to charge for a request.
///
/// `X-Forwarded-For` is only consulted when the deployment says it sits
/// behind a proxy that overwrites the header. Trusting it unconditionally
/// would let any client send an address of its own and get a fresh quota
/// with every request.
fn client_ip(headers: &HeaderMap, peer: Option<SocketAddr>, trust_proxy: bool) -> IpAddr {
    if trust_proxy {
        if let Some(forwarded) = headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok())
        {
            if let Some(address) = forwarded
                .split(',')
                .next()
                .map(str::trim)
                .and_then(|candidate| candidate.parse::<IpAddr>().ok())
            {
                return address;
            }
        }
    }

    peer.map(|address| address.ip())
        // No peer address means the request did not arrive over TCP, which in
        // practice is a test harness. One shared bucket is the safe answer.
        .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(forwarded: Option<&str>) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if let Some(value) = forwarded {
            headers.insert("x-forwarded-for", value.parse().unwrap());
        }
        headers
    }

    fn peer() -> Option<SocketAddr> {
        Some("203.0.113.9:4444".parse().unwrap())
    }

    #[test]
    fn prefers_the_peer_address_by_default() {
        let ip = client_ip(&headers(Some("198.51.100.7")), peer(), false);
        assert_eq!(ip.to_string(), "203.0.113.9");
    }

    #[test]
    fn uses_the_leftmost_forwarded_address_behind_a_proxy() {
        let ip = client_ip(&headers(Some("198.51.100.7, 203.0.113.1")), peer(), true);
        assert_eq!(ip.to_string(), "198.51.100.7");
    }

    #[test]
    fn falls_back_to_the_peer_when_the_header_is_rubbish() {
        let ip = client_ip(&headers(Some("not-an-ip")), peer(), true);
        assert_eq!(ip.to_string(), "203.0.113.9");
    }

    #[test]
    fn has_an_answer_without_a_peer_address() {
        let ip = client_ip(&headers(None), None, false);
        assert_eq!(ip.to_string(), "0.0.0.0");
    }

    #[tokio::test]
    async fn allows_up_to_the_burst_then_rejects() {
        let limiter = IpRateLimiter::new(2, 2, false).expect("limiter builds");
        let client: IpAddr = "203.0.113.9".parse().unwrap();

        assert!(limiter.check(client).is_ok());
        assert!(limiter.check(client).is_ok());

        let wait = limiter.check(client).expect_err("third request is over");
        assert!(wait > Duration::ZERO);

        // A different client has its own quota.
        assert!(limiter.check("198.51.100.7".parse().unwrap()).is_ok());
    }
}
