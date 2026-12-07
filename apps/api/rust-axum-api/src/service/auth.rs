//! Registration and sign-in.

use anyhow::Context;

use crate::domain::user::{AuthResponse, LoginRequest, NewUser, RegisterRequest};
use crate::error::{ApiError, ApiResult};
use crate::repository::{DynUserRepository, RepositoryError};
use crate::security::password::PasswordHasher;
use crate::security::token::TokenService;

pub struct AuthService {
    users: DynUserRepository,
    hasher: PasswordHasher,
    tokens: TokenService,
}

impl AuthService {
    pub fn new(users: DynUserRepository, hasher: PasswordHasher, tokens: TokenService) -> Self {
        Self {
            users,
            hasher,
            tokens,
        }
    }

    pub async fn register(&self, request: RegisterRequest) -> ApiResult<AuthResponse> {
        let request = request.normalised()?;
        let password_hash = self.hasher.hash(request.password).await?;

        let user = match self
            .users
            .insert(NewUser {
                name: request.name,
                email: request.email.clone(),
                password_hash,
            })
            .await
        {
            Ok(user) => user,
            // The unique index is the only reliable check: a read first would
            // let two simultaneous sign-ups both decide the email is free.
            Err(RepositoryError::UniqueViolation { .. }) => {
                tracing::info!("rejected a registration for an email already in use");
                return Err(ApiError::conflict(
                    "An account with that email already exists",
                ));
            }
            Err(error) => return Err(ApiError::Internal(anyhow::Error::new(error))),
        };

        tracing::info!(user_id = user.id, "registered a user");
        self.issue(&user)
    }

    pub async fn login(&self, request: LoginRequest) -> ApiResult<AuthResponse> {
        let request = request.normalised()?;

        let user = self
            .users
            .find_by_email(&request.email)
            .await
            .map_err(|error| ApiError::Internal(anyhow::Error::new(error)))?;

        let Some(user) = user else {
            // Hash anyway, so an unknown email takes as long as a wrong
            // password and the response time reveals nothing.
            self.hasher.verify_decoy(request.password).await;
            return Err(invalid_credentials());
        };

        if !self
            .hasher
            .verify(request.password, user.password_hash.clone())
            .await
        {
            tracing::info!(
                user_id = user.id,
                "rejected a sign-in with a wrong password"
            );
            return Err(invalid_credentials());
        }

        tracing::info!(user_id = user.id, "signed a user in");
        self.issue(&user)
    }

    fn issue(&self, user: &crate::domain::user::User) -> ApiResult<AuthResponse> {
        let issued = self
            .tokens
            .issue(user.id)
            .context("failed to issue an authentication token")?;

        Ok(AuthResponse {
            token: issued.token,
            expires_in: issued.expires_in.as_secs(),
            user: user.to_profile(),
        })
    }

    pub fn tokens(&self) -> &TokenService {
        &self.tokens
    }
}

/// One message for both "no such account" and "wrong password": saying which
/// turns the sign-in form into a way to enumerate registered emails.
fn invalid_credentials() -> ApiError {
    ApiError::unauthorized("Invalid email or password")
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use super::*;
    use crate::config::JwtConfig;
    use crate::domain::user::LoginRequest;
    use crate::repository::memory::InMemoryUserRepository;

    fn service() -> AuthService {
        AuthService::new(
            Arc::new(InMemoryUserRepository::new()),
            PasswordHasher::new().expect("hasher builds"),
            TokenService::new(&JwtConfig {
                secret: "a-test-secret-that-is-long-enough-to-be-real".to_owned(),
                ttl: Duration::from_secs(900),
                issuer: "refurl".to_owned(),
                audience: "refurl-api".to_owned(),
            }),
        )
    }

    fn registration(email: &str) -> RegisterRequest {
        RegisterRequest {
            name: "Ada Lovelace".to_owned(),
            email: email.to_owned(),
            password: "correct horse battery staple".to_owned(),
        }
    }

    #[tokio::test]
    async fn registers_and_returns_a_usable_token() {
        let service = service();
        let response = service
            .register(registration("ada@example.com"))
            .await
            .expect("registration succeeds");

        assert_eq!(response.user.email, "ada@example.com");
        assert_eq!(response.expires_in, 900);
        assert_eq!(
            service.tokens().verify(&response.token).unwrap(),
            response.user.id
        );
    }

    #[tokio::test]
    async fn rejects_a_duplicate_email_whatever_its_case() {
        let service = service();
        service
            .register(registration("ada@example.com"))
            .await
            .expect("first registration succeeds");

        let error = service
            .register(registration("ADA@Example.com"))
            .await
            .expect_err("second registration fails");

        assert_eq!(error.status(), axum::http::StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn signs_in_with_the_right_password() {
        let service = service();
        service
            .register(registration("ada@example.com"))
            .await
            .expect("registration succeeds");

        let response = service
            .login(LoginRequest {
                email: " Ada@Example.com ".to_owned(),
                password: "correct horse battery staple".to_owned(),
            })
            .await
            .expect("sign-in succeeds");

        assert_eq!(response.user.email, "ada@example.com");
    }

    #[tokio::test]
    async fn a_wrong_password_and_an_unknown_email_are_indistinguishable() {
        let service = service();
        service
            .register(registration("ada@example.com"))
            .await
            .expect("registration succeeds");

        let wrong_password = service
            .login(LoginRequest {
                email: "ada@example.com".to_owned(),
                password: "not the password".to_owned(),
            })
            .await
            .expect_err("sign-in fails");

        let unknown_email = service
            .login(LoginRequest {
                email: "nobody@example.com".to_owned(),
                password: "not the password".to_owned(),
            })
            .await
            .expect_err("sign-in fails");

        assert_eq!(wrong_password.status(), unknown_email.status());
        assert_eq!(
            wrong_password.public_message(),
            unknown_email.public_message()
        );
    }

    #[tokio::test]
    async fn refuses_a_password_below_the_policy() {
        let service = service();
        let error = service
            .register(RegisterRequest {
                name: "Ada".to_owned(),
                email: "ada@example.com".to_owned(),
                password: "short".to_owned(),
            })
            .await
            .expect_err("registration fails");

        assert_eq!(error.status(), axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    }
}
