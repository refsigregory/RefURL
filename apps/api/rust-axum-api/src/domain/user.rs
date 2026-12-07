//! Users and the sign-in contract.

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

use crate::validation::{self, ValidationErrors, VARCHAR_MAX_LEN};

/// A user as stored. `password_hash` is private to the service layer: the type
/// derives no `Serialize`, so it cannot be returned by accident.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    /// Column is `users.password` in the shared schema; it holds a PHC string.
    #[sqlx(rename = "password")]
    pub password_hash: String,
    pub created_at: NaiveDateTime,
    pub updated_at: NaiveDateTime,
}

impl User {
    pub fn to_profile(&self) -> UserProfile {
        UserProfile {
            id: self.id,
            name: self.name.clone(),
            email: self.email.clone(),
        }
    }
}

/// A user about to be inserted. Holding the hash rather than the password
/// means the repository layer never sees a plaintext secret.
#[derive(Debug, Clone)]
pub struct NewUser {
    pub name: String,
    pub email: String,
    pub password_hash: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct UserProfile {
    pub id: i64,
    pub name: String,
    pub email: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RegisterRequest {
    pub name: String,
    pub email: String,
    pub password: String,
}

impl RegisterRequest {
    /// Trims the fields a person typed and lower-cases the email, so that
    /// `Ada@Example.com ` and `ada@example.com` are one account.
    pub fn normalised(self) -> Result<Self, ValidationErrors> {
        let mut errors = ValidationErrors::default();
        errors.check(
            "name",
            validation::required_text(&self.name, VARCHAR_MAX_LEN),
        );
        errors.check("email", validation::email(&self.email));
        errors.check("password", validation::password(&self.password));
        errors.into_result()?;

        Ok(Self {
            name: self.name.trim().to_owned(),
            email: self.email.trim().to_lowercase(),
            password: self.password,
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

impl LoginRequest {
    pub fn normalised(self) -> Result<Self, ValidationErrors> {
        let mut errors = ValidationErrors::default();
        errors.check("email", validation::email(&self.email));
        if self.password.is_empty() {
            errors.push("password", "must not be empty");
        }
        errors.into_result()?;

        Ok(Self {
            email: self.email.trim().to_lowercase(),
            password: self.password,
        })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AuthResponse {
    pub token: String,
    /// Seconds until `token` expires, so a client need not decode it.
    pub expires_in: u64,
    pub user: UserProfile,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn register(name: &str, email: &str, password: &str) -> RegisterRequest {
        RegisterRequest {
            name: name.to_owned(),
            email: email.to_owned(),
            password: password.to_owned(),
        }
    }

    #[test]
    fn normalises_name_and_email() {
        let request = register(
            "  Ada Lovelace ",
            " Ada@Example.COM ",
            "correct horse battery",
        )
        .normalised()
        .expect("request is valid");

        assert_eq!(request.name, "Ada Lovelace");
        assert_eq!(request.email, "ada@example.com");
        assert_eq!(request.password, "correct horse battery");
    }

    #[test]
    fn reports_every_invalid_field_at_once() {
        let errors = register("", "nope", "short")
            .normalised()
            .expect_err("request is invalid");

        let fields: Vec<_> = errors.fields().iter().map(|field| field.field).collect();
        assert_eq!(fields, vec!["name", "email", "password"]);
    }

    #[test]
    fn login_requires_a_password() {
        let errors = LoginRequest {
            email: "refsi@refsi.si".to_owned(),
            password: String::new(),
        }
        .normalised()
        .expect_err("request is invalid");

        assert_eq!(errors.fields().len(), 1);
        assert_eq!(errors.fields()[0].field, "password");
    }

    #[test]
    fn login_does_not_apply_the_registration_password_policy() {
        // Tightening the policy must not lock out accounts created earlier.
        let request = LoginRequest {
            email: "refsi@refsi.si".to_owned(),
            password: "old".to_owned(),
        }
        .normalised();

        assert!(request.is_ok());
    }
}
