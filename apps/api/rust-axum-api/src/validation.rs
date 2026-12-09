//! Input validation.
//!
//! Validation lives in the domain layer rather than in the HTTP layer, so a
//! request cannot reach a repository without having been checked, whatever
//! calls the service. Every rule returns a field-scoped error, and the
//! collection serialises into the `error.details` array of the error body.

use std::fmt;

use serde::Serialize;

/// Characters allowed in a short code. Restricted to URL-safe characters that
/// survive copy-paste, and deliberately excludes `.` and `/` so a code can
/// never change the shape of the path it is substituted into.
const SHORT_CODE_ALPHABET: &str =
    "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_";

/// `urls.short_code` is `varchar(10)` in the shared schema.
pub const SHORT_CODE_MAX_LEN: usize = 10;
pub const SHORT_CODE_MIN_LEN: usize = 4;

/// `users.email`, `users.name` and `urls.title` are all `varchar(255)`.
pub const VARCHAR_MAX_LEN: usize = 255;

/// Minimum password length. Length is the only requirement worth enforcing:
/// composition rules push people towards predictable substitutions.
pub const PASSWORD_MIN_LEN: usize = 12;

/// Argon2 reads the whole password, so an unbounded one is a cheap way to burn
/// CPU on a public endpoint.
pub const PASSWORD_MAX_LEN: usize = 256;

/// Short codes that must not be handed out, because the frontend and the API
/// route them to something else.
const RESERVED_SHORT_CODES: &[&str] = &[
    "api",
    "auth",
    "docs",
    "go",
    "health",
    "login",
    "logout",
    "register",
    "urls",
    "admin",
    "static",
    "assets",
    "dashboard",
];

#[derive(Debug, Clone, Serialize)]
pub struct FieldError {
    pub field: &'static str,
    pub message: String,
}

/// One or more failed rules. Always non-empty when returned as an error.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(transparent)]
pub struct ValidationErrors(Vec<FieldError>);

impl ValidationErrors {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn fields(&self) -> &[FieldError] {
        &self.0
    }

    pub fn into_result(self) -> Result<(), Self> {
        if self.is_empty() {
            Ok(())
        } else {
            Err(self)
        }
    }

    pub fn push(&mut self, field: &'static str, message: impl Into<String>) {
        self.0.push(FieldError {
            field,
            message: message.into(),
        });
    }

    /// Records the error of `result`, if any, and keeps collecting. Letting a
    /// client fix every field in one round trip beats failing on the first.
    pub fn check(&mut self, field: &'static str, result: Result<(), String>) {
        if let Err(message) = result {
            self.push(field, message);
        }
    }

    pub fn single(field: &'static str, message: impl Into<String>) -> Self {
        let mut errors = Self::default();
        errors.push(field, message);
        errors
    }
}

impl fmt::Display for ValidationErrors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let joined = self
            .0
            .iter()
            .map(|error| format!("{}: {}", error.field, error.message))
            .collect::<Vec<_>>()
            .join(", ");
        f.write_str(&joined)
    }
}

impl std::error::Error for ValidationErrors {}

/// Validates a required, human-entered string of at most `varchar(255)`.
pub fn required_text(value: &str, max_len: usize) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err("must not be empty".to_owned());
    }
    bounded_text(value, max_len)
}

pub fn bounded_text(value: &str, max_len: usize) -> Result<(), String> {
    if value.chars().count() > max_len {
        return Err(format!("must be at most {max_len} characters long"));
    }
    if value.chars().any(|c| c.is_control()) {
        return Err("must not contain control characters".to_owned());
    }
    Ok(())
}

/// A deliberately boring email check: one `@`, something either side, a dot in
/// the domain, no whitespace. Stricter grammars reject addresses that work,
/// and the only real proof of an address is a delivered message.
pub fn email(value: &str) -> Result<(), String> {
    let value = value.trim();
    if value.is_empty() {
        return Err("must not be empty".to_owned());
    }
    if value.chars().count() > VARCHAR_MAX_LEN {
        return Err(format!("must be at most {VARCHAR_MAX_LEN} characters long"));
    }
    if value.chars().any(char::is_whitespace) {
        return Err("must not contain whitespace".to_owned());
    }

    let mut parts = value.split('@');
    let (Some(local), Some(domain), None) = (parts.next(), parts.next(), parts.next()) else {
        return Err("must contain exactly one @".to_owned());
    };

    if local.is_empty() {
        return Err("must have a local part before the @".to_owned());
    }
    if domain.len() < 3 || !domain.contains('.') || domain.starts_with('.') || domain.ends_with('.')
    {
        return Err("must have a valid domain after the @".to_owned());
    }

    Ok(())
}

pub fn password(value: &str) -> Result<(), String> {
    let length = value.chars().count();
    if length < PASSWORD_MIN_LEN {
        return Err(format!(
            "must be at least {PASSWORD_MIN_LEN} characters long"
        ));
    }
    if length > PASSWORD_MAX_LEN {
        return Err(format!(
            "must be at most {PASSWORD_MAX_LEN} characters long"
        ));
    }
    Ok(())
}

/// Validates a URL that the service will later redirect a browser to.
///
/// Only `http` and `https` are accepted: a stored `javascript:` or `data:`
/// URL turns every short link into a cross-site scripting vector, and
/// `file:` turns one into a local file probe. Embedded credentials are
/// rejected because they would be handed to whoever follows the link.
pub fn redirect_url(value: &str, max_len: usize) -> Result<(), String> {
    let value = value.trim();
    if value.is_empty() {
        return Err("must not be empty".to_owned());
    }
    if value.len() > max_len {
        return Err(format!("must be at most {max_len} characters long"));
    }
    if value.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("must not contain whitespace or control characters".to_owned());
    }

    let parsed = url::Url::parse(value).map_err(|_| "must be an absolute URL".to_owned())?;

    match parsed.scheme() {
        "http" | "https" => {}
        other => {
            return Err(format!(
                "scheme {other:?} is not allowed, use http or https"
            ))
        }
    }

    if parsed.host_str().is_none_or(str::is_empty) {
        return Err("must include a host".to_owned());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("must not embed credentials".to_owned());
    }

    Ok(())
}

/// Validates a client-supplied short code.
pub fn short_code(value: &str) -> Result<(), String> {
    let length = value.chars().count();
    if !(SHORT_CODE_MIN_LEN..=SHORT_CODE_MAX_LEN).contains(&length) {
        return Err(format!(
            "must be between {SHORT_CODE_MIN_LEN} and {SHORT_CODE_MAX_LEN} characters long"
        ));
    }
    if !value.chars().all(|c| SHORT_CODE_ALPHABET.contains(c)) {
        return Err("may only contain letters, digits, - and _".to_owned());
    }
    if RESERVED_SHORT_CODES.contains(&value.to_ascii_lowercase().as_str()) {
        return Err("is reserved".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_ordinary_emails() {
        for value in [
            "refsi@refsi.si",
            "admin@url.ref.si",
            "first.last+tag@example.co.uk",
        ] {
            assert!(email(value).is_ok(), "{value} should be accepted");
        }
    }

    #[test]
    fn rejects_malformed_emails() {
        for value in [
            "",
            "   ",
            "no-at-sign",
            "@example.com",
            "user@",
            "user@localhost",
            "two@at@example.com",
            "user name@example.com",
        ] {
            assert!(email(value).is_err(), "{value} should be rejected");
        }
    }

    #[test]
    fn rejects_dangerous_redirect_schemes() {
        for value in [
            "javascript:alert(document.domain)",
            "data:text/html;base64,PHNjcmlwdD4=",
            "file:///etc/passwd",
            "ftp://example.com/x",
            "//example.com",
            "/relative",
            "https://user:secret@example.com",
        ] {
            assert!(
                redirect_url(value, 2048).is_err(),
                "{value} should be rejected"
            );
        }
    }

    #[test]
    fn accepts_http_and_https_urls() {
        for value in [
            "https://ref.si",
            "http://localhost:5173/dashboard",
            "https://example.com/a/b?c=d#e",
        ] {
            assert!(
                redirect_url(value, 2048).is_ok(),
                "{value} should be accepted"
            );
        }
    }

    #[test]
    fn enforces_the_url_length_limit() {
        let long = format!("https://example.com/{}", "a".repeat(2048));
        assert!(redirect_url(&long, 2048).is_err());
    }

    #[test]
    fn short_codes_follow_the_schema_and_routes() {
        assert!(short_code("abc1").is_ok());
        assert!(short_code("My_Code-1").is_ok());
        assert!(short_code("abc").is_err(), "too short");
        assert!(short_code("abcdefghijk").is_err(), "too long");
        assert!(short_code("abc/../x").is_err(), "path traversal");
        assert!(short_code("abc.de").is_err(), "dot is not allowed");
        assert!(short_code("héllo").is_err(), "non-ascii");
        assert!(short_code("health").is_err(), "reserved");
        assert!(short_code("HEALTH").is_err(), "reserved, case-insensitive");
    }

    #[test]
    fn passwords_have_a_floor_and_a_ceiling() {
        assert!(password("short").is_err());
        assert!(password(&"a".repeat(PASSWORD_MIN_LEN)).is_ok());
        assert!(password(&"a".repeat(PASSWORD_MAX_LEN + 1)).is_err());
    }

    #[test]
    fn collects_every_failed_field() {
        let mut errors = ValidationErrors::default();
        errors.check("email", email("nope"));
        errors.check("password", password("tiny"));
        errors.check("name", required_text("ok", VARCHAR_MAX_LEN));

        assert_eq!(errors.fields().len(), 2);
        assert!(errors.clone().into_result().is_err());
        assert_eq!(
            errors
                .fields()
                .iter()
                .map(|field| field.field)
                .collect::<Vec<_>>(),
            vec!["email", "password"]
        );
    }

    #[test]
    fn rejects_control_characters_in_text() {
        assert!(required_text("line\nbreak", VARCHAR_MAX_LEN).is_err());
        assert!(required_text("tab\there", VARCHAR_MAX_LEN).is_err());
        assert!(required_text("fine", VARCHAR_MAX_LEN).is_ok());
    }
}
