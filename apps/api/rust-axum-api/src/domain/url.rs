//! Short links: the stored record, the request shapes and the response shape.

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

use crate::validation::{self, ValidationErrors, VARCHAR_MAX_LEN};

/// A short link as stored. Maps onto `urls` in the shared Atlas schema.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Url {
    pub id: i64,
    /// `users.id` of the creator, or `None` for a link made without signing
    /// in. The column is nullable and set to null when an owner is deleted.
    pub owner: Option<i64>,
    pub original_url: String,
    pub short_code: String,
    pub title: Option<String>,
    pub clicks: i64,
    pub created_at: NaiveDateTime,
    /// When the link was last followed.
    pub clicks_at: NaiveDateTime,
}

impl Url {
    /// Builds the response, including the absolute short link so a client does
    /// not have to know how the redirect route is spelled.
    pub fn to_response(&self, public_base_url: &str, api_prefix: &str) -> UrlResponse {
        UrlResponse {
            id: self.id,
            original_url: self.original_url.clone(),
            short_code: self.short_code.clone(),
            short_url: format!(
                "{}{}/urls/go/{}",
                public_base_url.trim_end_matches('/'),
                api_prefix,
                self.short_code
            ),
            title: self.title.clone(),
            clicks: self.clicks,
            created_at: self.created_at,
            clicks_at: self.clicks_at,
        }
    }
}

/// A short link about to be inserted. The short code is already resolved, so
/// the repository has no policy left to apply.
#[derive(Debug, Clone)]
pub struct NewUrl {
    pub owner: Option<i64>,
    pub original_url: String,
    pub short_code: String,
    pub title: Option<String>,
}

/// The fields an update may change. `None` leaves the stored value alone.
#[derive(Debug, Clone, Default)]
pub struct UrlPatch {
    pub original_url: Option<String>,
    pub short_code: Option<String>,
    pub title: Option<String>,
}

impl UrlPatch {
    pub fn is_empty(&self) -> bool {
        self.original_url.is_none() && self.short_code.is_none() && self.title.is_none()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct UrlResponse {
    pub id: i64,
    pub original_url: String,
    pub short_code: String,
    pub short_url: String,
    pub title: Option<String>,
    pub clicks: i64,
    pub created_at: NaiveDateTime,
    pub clicks_at: NaiveDateTime,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateUrlRequest {
    pub original_url: String,
    #[serde(default)]
    pub title: Option<String>,
    /// Optional vanity code. Generated when absent.
    #[serde(default)]
    pub short_code: Option<String>,
}

impl CreateUrlRequest {
    pub fn normalised(self, max_url_length: usize) -> Result<Self, ValidationErrors> {
        let mut errors = ValidationErrors::default();
        errors.check(
            "original_url",
            validation::redirect_url(&self.original_url, max_url_length),
        );
        let title = normalise_title(self.title, &mut errors);
        let short_code = normalise_short_code(self.short_code, &mut errors);
        errors.into_result()?;

        Ok(Self {
            original_url: self.original_url.trim().to_owned(),
            title,
            short_code,
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateUrlRequest {
    #[serde(default)]
    pub original_url: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub short_code: Option<String>,
}

impl UpdateUrlRequest {
    pub fn into_patch(self, max_url_length: usize) -> Result<UrlPatch, ValidationErrors> {
        let mut errors = ValidationErrors::default();

        let original_url = self.original_url.map(|value| value.trim().to_owned());
        if let Some(value) = &original_url {
            errors.check(
                "original_url",
                validation::redirect_url(value, max_url_length),
            );
        }
        let title = normalise_title(self.title, &mut errors);
        let short_code = normalise_short_code(self.short_code, &mut errors);
        errors.into_result()?;

        let patch = UrlPatch {
            original_url,
            short_code,
            title,
        };
        if patch.is_empty() {
            return Err(ValidationErrors::single(
                "body",
                "must change at least one of original_url, short_code or title",
            ));
        }

        Ok(patch)
    }
}

/// Treats a blank title as "no title", which is what the web form sends for an
/// untouched field, and keeps `urls.title` free of empty strings.
fn normalise_title(title: Option<String>, errors: &mut ValidationErrors) -> Option<String> {
    let trimmed = title
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    if let Some(value) = &trimmed {
        errors.check("title", validation::bounded_text(value, VARCHAR_MAX_LEN));
    }
    trimmed
}

fn normalise_short_code(
    short_code: Option<String>,
    errors: &mut ValidationErrors,
) -> Option<String> {
    let trimmed = short_code
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    if let Some(value) = &trimmed {
        errors.check("short_code", validation::short_code(value));
    }
    trimmed
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX_URL: usize = 2048;

    fn create(original_url: &str) -> CreateUrlRequest {
        CreateUrlRequest {
            original_url: original_url.to_owned(),
            title: None,
            short_code: None,
        }
    }

    #[test]
    fn accepts_a_plain_create_request() {
        let request = create(" https://ref.si ")
            .normalised(MAX_URL)
            .expect("request is valid");
        assert_eq!(request.original_url, "https://ref.si");
        assert!(request.short_code.is_none());
    }

    #[test]
    fn rejects_a_javascript_url() {
        let errors = create("javascript:alert(1)")
            .normalised(MAX_URL)
            .expect_err("request is invalid");
        assert_eq!(errors.fields()[0].field, "original_url");
    }

    #[test]
    fn blank_title_and_code_become_none() {
        let request = CreateUrlRequest {
            original_url: "https://ref.si".to_owned(),
            title: Some("   ".to_owned()),
            short_code: Some("".to_owned()),
        }
        .normalised(MAX_URL)
        .expect("request is valid");

        assert!(request.title.is_none());
        assert!(request.short_code.is_none());
    }

    #[test]
    fn rejects_a_reserved_vanity_code() {
        let errors = CreateUrlRequest {
            original_url: "https://ref.si".to_owned(),
            title: None,
            short_code: Some("api".to_owned()),
        }
        .normalised(MAX_URL)
        .expect_err("request is invalid");

        assert_eq!(errors.fields()[0].field, "short_code");
    }

    #[test]
    fn an_empty_update_is_rejected() {
        let errors = UpdateUrlRequest {
            original_url: None,
            title: None,
            short_code: None,
        }
        .into_patch(MAX_URL)
        .expect_err("patch is empty");

        assert_eq!(errors.fields()[0].field, "body");
    }

    #[test]
    fn an_update_may_change_one_field() {
        let patch = UpdateUrlRequest {
            original_url: None,
            title: Some("Refsi".to_owned()),
            short_code: None,
        }
        .into_patch(MAX_URL)
        .expect("patch is valid");

        assert_eq!(patch.title.as_deref(), Some("Refsi"));
        assert!(patch.original_url.is_none());
    }

    #[test]
    fn builds_the_absolute_short_link() {
        let url = Url {
            id: 1,
            owner: Some(1),
            original_url: "https://ref.si".to_owned(),
            short_code: "refsi".to_owned(),
            title: Some("Refsi".to_owned()),
            clicks: 3,
            created_at: NaiveDateTime::default(),
            clicks_at: NaiveDateTime::default(),
        };

        let response = url.to_response("https://url.ref.si/", "/api");
        assert_eq!(response.short_url, "https://url.ref.si/api/urls/go/refsi");
    }
}
