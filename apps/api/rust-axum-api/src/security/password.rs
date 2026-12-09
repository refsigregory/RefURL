//! Password hashing with Argon2id.
//!
//! Argon2id is the current recommendation for password storage: it is memory
//! hard, so a GPU or an ASIC buys an attacker far less than it does against
//! bcrypt. The parameters below are the OWASP baseline (19 MiB, two passes,
//! one lane), which costs roughly 50 ms of a core per hash. That is why both
//! hashing and verification run on the blocking pool: at a few hundred
//! sign-ins a minute, doing this on the async runtime would starve every
//! other request.

use std::sync::Arc;

use anyhow::Context;
use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher as _, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};

/// Memory cost in KiB.
const MEMORY_KIB: u32 = 19 * 1024;
/// Number of passes over memory.
const ITERATIONS: u32 = 2;
/// Degree of parallelism.
const LANES: u32 = 1;

/// Hashes and verifies passwords. Cheap to clone and safe to share.
#[derive(Clone)]
pub struct PasswordHasher {
    argon2: Arc<Argon2<'static>>,
    /// A real hash of a throw-away password, verified when no account matches
    /// so that a wrong email and a wrong password take the same time. Without
    /// it, response latency tells an attacker which emails are registered.
    decoy_hash: Arc<String>,
}

impl PasswordHasher {
    pub fn new() -> anyhow::Result<Self> {
        let params = Params::new(MEMORY_KIB, ITERATIONS, LANES, None)
            .map_err(|error| anyhow::anyhow!("invalid Argon2 parameters: {error}"))?;
        let argon2 = Arc::new(Argon2::new(Algorithm::Argon2id, Version::V0x13, params));

        let decoy_hash = hash_with(&argon2, "a password nobody uses, only timed against")
            .context("failed to build the timing decoy hash")?;

        Ok(Self {
            argon2,
            decoy_hash: Arc::new(decoy_hash),
        })
    }

    /// Hashes `password`, returning a PHC string that carries its own salt and
    /// parameters, so raising the cost later does not invalidate old hashes.
    pub async fn hash(&self, password: String) -> anyhow::Result<String> {
        let argon2 = Arc::clone(&self.argon2);
        tokio::task::spawn_blocking(move || hash_with(&argon2, &password))
            .await
            .context("password hashing task failed")?
    }

    /// Verifies `password` against `hash`. A stored hash in an unsupported
    /// format (such as a bcrypt hash written by another backend) fails rather
    /// than erroring, and is logged so the account can be migrated.
    pub async fn verify(&self, password: String, hash: String) -> bool {
        let argon2 = Arc::clone(&self.argon2);
        tokio::task::spawn_blocking(move || verify_with(&argon2, &password, &hash))
            .await
            .unwrap_or_else(|error| {
                tracing::error!(%error, "password verification task failed");
                false
            })
    }

    /// Burns the same work as a real verification, for a sign-in attempt with
    /// an email nobody has registered.
    pub async fn verify_decoy(&self, password: String) {
        let hash = Arc::clone(&self.decoy_hash);
        let _ = self.verify(password, hash.as_str().to_owned()).await;
    }
}

fn hash_with(argon2: &Argon2<'static>, password: &str) -> anyhow::Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|error| anyhow::anyhow!("failed to hash password: {error}"))
}

fn verify_with(argon2: &Argon2<'static>, password: &str, hash: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(parsed) => argon2.verify_password(password.as_bytes(), &parsed).is_ok(),
        Err(error) => {
            tracing::warn!(
                %error,
                "stored password hash is not in a supported format; the account needs a password reset"
            );
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn verifies_a_password_it_hashed() {
        let hasher = PasswordHasher::new().expect("hasher builds");
        let hash = hasher
            .hash("correct horse battery staple".to_owned())
            .await
            .expect("hashing succeeds");

        assert!(hash.starts_with("$argon2id$"), "{hash}");
        assert!(
            hasher
                .verify("correct horse battery staple".to_owned(), hash.clone())
                .await
        );
        assert!(!hasher.verify("not the password".to_owned(), hash).await);
    }

    #[tokio::test]
    async fn salts_every_hash() {
        let hasher = PasswordHasher::new().expect("hasher builds");
        let first = hasher.hash("same password".to_owned()).await.unwrap();
        let second = hasher.hash("same password".to_owned()).await.unwrap();

        assert_ne!(first, second, "equal hashes mean the salt is not random");
    }

    #[tokio::test]
    async fn rejects_a_hash_in_an_unsupported_format() {
        let hasher = PasswordHasher::new().expect("hasher builds");

        // What the shared seed data and the Express backend leave behind.
        for stored in ["dummypassword", "$2a$10$abcdefghijklmnopqrstuv", ""] {
            assert!(
                !hasher
                    .verify("dummypassword".to_owned(), stored.to_owned())
                    .await,
                "{stored} must not authenticate anyone"
            );
        }
    }

    #[tokio::test]
    async fn the_decoy_verification_does_not_panic() {
        let hasher = PasswordHasher::new().expect("hasher builds");
        hasher.verify_decoy("anything".to_owned()).await;
    }
}
