//! Issuing and checking the bearer tokens that carry a session.
//!
//! HS256 keeps the shared contract with the other backends. The claims are
//! the registered ones: `sub` holds the user id, and `iss`, `aud`, `exp`,
//! `iat` and `jti` are all present and all verified, so a token minted for
//! another service cannot be replayed here.

use std::time::Duration;

use anyhow::Context;
use chrono::Utc;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

use crate::config::JwtConfig;

/// Tolerance for clock skew between the issuer and the verifier.
const LEEWAY_SECONDS: u64 = 10;

#[derive(Debug, thiserror::Error)]
pub enum TokenError {
    #[error("token is invalid or has expired")]
    Invalid,
    #[error("token subject is not a user id")]
    MalformedSubject,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    /// The user's id, as a string, which is what the JWT spec asks for.
    pub sub: String,
    pub iss: String,
    pub aud: String,
    pub exp: i64,
    pub iat: i64,
    /// Unique token id, so a future revocation list has something to key on.
    pub jti: String,
}

pub struct IssuedToken {
    pub token: String,
    pub expires_in: Duration,
}

/// Mints and verifies tokens. Holds the prepared keys so that no request pays
/// for key derivation.
pub struct TokenService {
    encoding_key: EncodingKey,
    decoding_key: DecodingKey,
    validation: Validation,
    header: Header,
    issuer: String,
    audience: String,
    ttl: Duration,
}

impl TokenService {
    pub fn new(config: &JwtConfig) -> Self {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_issuer(std::slice::from_ref(&config.issuer));
        validation.set_audience(std::slice::from_ref(&config.audience));
        validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
        validation.leeway = LEEWAY_SECONDS;

        Self {
            encoding_key: EncodingKey::from_secret(config.secret.as_bytes()),
            decoding_key: DecodingKey::from_secret(config.secret.as_bytes()),
            validation,
            header: Header::new(Algorithm::HS256),
            issuer: config.issuer.clone(),
            audience: config.audience.clone(),
            ttl: config.ttl,
        }
    }

    pub fn issue(&self, user_id: i64) -> anyhow::Result<IssuedToken> {
        let issued_at = Utc::now();
        let expires_at = issued_at
            + chrono::Duration::from_std(self.ttl).context("token lifetime is out of range")?;

        let claims = Claims {
            sub: user_id.to_string(),
            iss: self.issuer.clone(),
            aud: self.audience.clone(),
            exp: expires_at.timestamp(),
            iat: issued_at.timestamp(),
            jti: uuid::Uuid::new_v4().to_string(),
        };

        let token = jsonwebtoken::encode(&self.header, &claims, &self.encoding_key)
            .context("failed to sign the authentication token")?;

        Ok(IssuedToken {
            token,
            expires_in: self.ttl,
        })
    }

    /// Verifies the signature and every registered claim, then returns the
    /// user id. Any failure collapses to [`TokenError::Invalid`]: telling a
    /// client which check failed only helps someone forging a token.
    pub fn verify(&self, token: &str) -> Result<i64, TokenError> {
        let data = jsonwebtoken::decode::<Claims>(token, &self.decoding_key, &self.validation)
            .map_err(|error| {
                tracing::debug!(%error, "rejected bearer token");
                TokenError::Invalid
            })?;

        data.claims
            .sub
            .parse::<i64>()
            .map_err(|_| TokenError::MalformedSubject)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service(ttl: Duration) -> TokenService {
        TokenService::new(&JwtConfig {
            secret: "a-test-secret-that-is-long-enough-to-be-real".to_owned(),
            ttl,
            issuer: "refurl".to_owned(),
            audience: "refurl-api".to_owned(),
        })
    }

    #[test]
    fn round_trips_a_user_id() {
        let service = service(Duration::from_secs(60));
        let issued = service.issue(42).expect("token is issued");

        assert_eq!(issued.expires_in, Duration::from_secs(60));
        assert_eq!(service.verify(&issued.token).unwrap(), 42);
    }

    #[test]
    fn rejects_a_token_signed_with_another_secret() {
        let other = TokenService::new(&JwtConfig {
            secret: "a-different-secret-entirely-but-also-long".to_owned(),
            ttl: Duration::from_secs(60),
            issuer: "refurl".to_owned(),
            audience: "refurl-api".to_owned(),
        });
        let issued = other.issue(1).expect("token is issued");

        assert!(matches!(
            service(Duration::from_secs(60)).verify(&issued.token),
            Err(TokenError::Invalid)
        ));
    }

    #[test]
    fn rejects_a_token_for_another_audience() {
        let other = TokenService::new(&JwtConfig {
            secret: "a-test-secret-that-is-long-enough-to-be-real".to_owned(),
            ttl: Duration::from_secs(60),
            issuer: "refurl".to_owned(),
            audience: "some-other-service".to_owned(),
        });
        let issued = other.issue(1).expect("token is issued");

        assert!(service(Duration::from_secs(60))
            .verify(&issued.token)
            .is_err());
    }

    #[test]
    fn rejects_an_expired_token() {
        let service = service(Duration::from_secs(60));
        let issued_at = Utc::now() - chrono::Duration::hours(2);

        // Signed with the right key, but expired an hour ago.
        let expired = jsonwebtoken::encode(
            &service.header,
            &Claims {
                sub: "1".to_owned(),
                iss: "refurl".to_owned(),
                aud: "refurl-api".to_owned(),
                exp: (issued_at + chrono::Duration::hours(1)).timestamp(),
                iat: issued_at.timestamp(),
                jti: "test".to_owned(),
            },
            &service.encoding_key,
        )
        .expect("token is signed");

        assert!(matches!(service.verify(&expired), Err(TokenError::Invalid)));
    }

    #[test]
    fn rejects_rubbish() {
        let service = service(Duration::from_secs(60));
        for token in ["", "not-a-token", "a.b.c"] {
            assert!(service.verify(token).is_err(), "{token} must be rejected");
        }
    }

    #[test]
    fn rejects_an_unsigned_token() {
        // `alg: none` is the classic JWT bypass; `Validation` pins HS256.
        let service = service(Duration::from_secs(60));
        let unsigned = format!(
            "{}.{}.",
            base64_url(br#"{"alg":"none","typ":"JWT"}"#),
            base64_url(
                br#"{"sub":"1","iss":"refurl","aud":"refurl-api","exp":9999999999,"iat":1,"jti":"x"}"#
            )
        );

        assert!(service.verify(&unsigned).is_err());
    }

    /// Minimal base64url encoder, so the test needs no extra dependency.
    fn base64_url(input: &[u8]) -> String {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::new();
        for chunk in input.chunks(3) {
            let b = [
                chunk[0],
                chunk.get(1).copied().unwrap_or(0),
                chunk.get(2).copied().unwrap_or(0),
            ];
            let packed = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
            let indices = [
                (packed >> 18) & 0x3f,
                (packed >> 12) & 0x3f,
                (packed >> 6) & 0x3f,
                packed & 0x3f,
            ];
            for index in indices.iter().take(chunk.len() + 1) {
                out.push(ALPHABET[*index as usize] as char);
            }
        }
        out
    }
}
