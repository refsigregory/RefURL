//! Password hashing with Argon2id.
//!
//! Argon2id is the current recommendation for password storage: it is memory
//! hard, so a GPU or an ASIC buys an attacker far less than it does against
//! bcrypt. The parameters below are the OWASP baseline (19 MiB, two passes,
//! one lane), which costs roughly 50 ms of a core per hash. That is why both
//! hashing and verification run on the blocking pool: at a few hundred
//! sign-ins a minute, doing this on the async runtime would starve every
//! other request.
//!
//! The Go, Express and Java backends write bcrypt into the same users table.
//! Those hashes are verified too, so an account works on every backend; new
//! passwords are always stored as Argon2id.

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

/// Bounds on the Argon2 parameters read from a stored hash. They are far above
/// what any RefURL backend writes, and stop a tampered row from making one
/// login use gigabytes of memory or minutes of CPU.
const MAX_MEMORY_KIB: u32 = 256 * 1024;
const MAX_ITERATIONS: u32 = 10;
const MAX_LANES: u32 = 16;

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

    /// Verifies `password` against `hash`, an Argon2id PHC string or a bcrypt
    /// hash written by another backend. A stored hash in any other format
    /// fails rather than erroring, and is logged so the account can be fixed.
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
    if is_bcrypt(hash) {
        return bcrypt::verify(password, hash).unwrap_or_else(|error| {
            tracing::warn!(%error, "stored bcrypt hash could not be read");
            false
        });
    }
    match PasswordHash::new(hash) {
        Ok(parsed) if !within_bounds(&parsed) => {
            tracing::warn!(
                "stored Argon2 hash has parameters out of bounds; refusing to verify it"
            );
            false
        }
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

/// `$2a$`, `$2b$` and `$2y$` are the bcrypt variants the other backends write.
fn is_bcrypt(hash: &str) -> bool {
    ["$2a$", "$2b$", "$2y$"]
        .iter()
        .any(|prefix| hash.starts_with(prefix))
}

fn within_bounds(hash: &PasswordHash<'_>) -> bool {
    match Params::try_from(hash) {
        Ok(params) => {
            params.m_cost() <= MAX_MEMORY_KIB
                && params.t_cost() <= MAX_ITERATIONS
                && params.p_cost() <= MAX_LANES
        }
        Err(_) => false,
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

        // Plain text from seed data, a truncated bcrypt hash, nothing at all.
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
    async fn verifies_bcrypt_written_by_other_backends() {
        let hasher = PasswordHasher::new().expect("hasher builds");
        // Written by the Python bcrypt library at cost 4.
        let stored = "$2b$04$5JRePI4Cydj9sS4Lr4ZfWOdJU7/JXak7KDSUFoHs.APYDJwNQsgIm";

        assert!(
            hasher
                .verify("Corr3ct-Horse-Battery!".to_owned(), stored.to_owned())
                .await
        );
        assert!(
            !hasher
                .verify("wrong-password-123".to_owned(), stored.to_owned())
                .await
        );
    }

    #[tokio::test]
    async fn verifies_argon2id_written_by_other_backends_and_bounds_its_cost() {
        let hasher = PasswordHasher::new().expect("hasher builds");
        // Written by argon2-cffi (the Flask backend).
        let stored = "$argon2id$v=19$m=19456,t=2,p=1$ex1ORx/HRDr2Yt1mD9VhxA$lko0unEQFcYn4s8ZE9Ood2taUP5wapDFg2BjMG6wexc";

        assert!(
            hasher
                .verify("Corr3ct-Horse-Battery!".to_owned(), stored.to_owned())
                .await
        );
        assert!(
            !hasher
                .verify(
                    "Corr3ct-Horse-Battery!".to_owned(),
                    stored.replace("m=19456", "m=9999999"),
                )
                .await
        );
    }

    #[tokio::test]
    async fn the_decoy_verification_does_not_panic() {
        let hasher = PasswordHasher::new().expect("hasher builds");
        hasher.verify_decoy("anything".to_owned()).await;
    }
}
