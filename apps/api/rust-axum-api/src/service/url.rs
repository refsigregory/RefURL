//! Short links: creating, listing, editing and resolving them.

use std::sync::Arc;

use crate::config::Config;
use crate::domain::url::{CreateUrlRequest, NewUrl, Url, UrlPatch, UrlResponse};
use crate::error::{ApiError, ApiResult};
use crate::repository::{DynUrlRepository, RepositoryError};
use crate::security::short_code;
use crate::validation;

/// How many codes to try before giving up. Each attempt costs one indexed
/// lookup, and with a 62-symbol alphabet the chance of needing more than a
/// few is negligible until the table is enormous.
const MAX_SHORT_CODE_ATTEMPTS: usize = 8;

pub struct UrlService {
    urls: DynUrlRepository,
    config: Arc<Config>,
}

impl UrlService {
    pub fn new(urls: DynUrlRepository, config: Arc<Config>) -> Self {
        Self { urls, config }
    }

    /// Creates a short link. `owner` is `None` for an anonymous link, which
    /// the public shorten endpoint allows.
    pub async fn create(
        &self,
        owner: Option<i64>,
        request: CreateUrlRequest,
    ) -> ApiResult<UrlResponse> {
        let request = request.normalised(self.config.max_url_length)?;

        let short_code = match request.short_code {
            Some(code) => {
                if self.urls.short_code_exists(&code).await.map_err(internal)? {
                    return Err(ApiError::conflict("That short code is already taken"));
                }
                code
            }
            None => self.generate_short_code().await?,
        };

        let url = self
            .urls
            .insert(NewUrl {
                owner,
                original_url: request.original_url,
                short_code,
                title: request.title,
            })
            .await
            .map_err(|error| {
                // Lost the race between the check and the insert.
                if error.violates("idx_short_code") {
                    ApiError::conflict("That short code is already taken")
                } else {
                    internal(error)
                }
            })?;

        tracing::info!(url_id = url.id, owner = ?owner, "created a short link");
        Ok(self.to_response(&url))
    }

    pub async fn get_for_owner(&self, owner: i64, id: i64) -> ApiResult<UrlResponse> {
        self.urls
            .find_for_owner(id, owner)
            .await
            .map_err(internal)?
            .map(|url| self.to_response(&url))
            // 404 rather than 403: a link somebody else owns should not be
            // distinguishable from one that does not exist.
            .ok_or_else(|| ApiError::not_found("URL not found"))
    }

    pub async fn list_for_owner(&self, owner: i64) -> ApiResult<Vec<UrlResponse>> {
        let urls = self.urls.list_for_owner(owner).await.map_err(internal)?;
        Ok(urls.iter().map(|url| self.to_response(url)).collect())
    }

    pub async fn update_for_owner(
        &self,
        owner: i64,
        id: i64,
        patch: UrlPatch,
    ) -> ApiResult<UrlResponse> {
        let url = self
            .urls
            .update_for_owner(id, owner, patch)
            .await
            .map_err(|error| {
                if error.violates("idx_short_code") {
                    ApiError::conflict("That short code is already taken")
                } else {
                    internal(error)
                }
            })?
            .ok_or_else(|| ApiError::not_found("URL not found"))?;

        tracing::info!(url_id = url.id, "updated a short link");
        Ok(self.to_response(&url))
    }

    pub async fn delete_for_owner(&self, owner: i64, id: i64) -> ApiResult<()> {
        let deleted = self
            .urls
            .delete_for_owner(id, owner)
            .await
            .map_err(internal)?;

        if !deleted {
            return Err(ApiError::not_found("URL not found"));
        }

        tracing::info!(url_id = id, "deleted a short link");
        Ok(())
    }

    /// Resolves a short code for a visitor and records the click.
    pub async fn resolve(&self, code: &str) -> ApiResult<UrlResponse> {
        // Validate before touching the database: this endpoint is public and
        // unauthenticated, so it is the cheapest place to shed nonsense.
        if validation::short_code(code).is_err() {
            return Err(ApiError::not_found("URL not found"));
        }

        let url = self
            .urls
            .resolve_and_record_click(code)
            .await
            .map_err(internal)?
            .ok_or_else(|| ApiError::not_found("URL not found"))?;

        // A stored URL is re-checked on the way out. Rows written by another
        // backend, or by a seed, have not been through this service's rules,
        // and a redirect is the one place where that matters.
        if validation::redirect_url(&url.original_url, self.config.max_url_length).is_err() {
            tracing::warn!(
                url_id = url.id,
                "refused to redirect to a stored URL that is not a plain http(s) URL"
            );
            return Err(ApiError::bad_request(
                "This link points somewhere that cannot be followed safely",
            ));
        }

        Ok(self.to_response(&url))
    }

    /// Draws candidate codes until one is free.
    async fn generate_short_code(&self) -> ApiResult<String> {
        for _ in 0..MAX_SHORT_CODE_ATTEMPTS {
            let candidate = short_code::generate(self.config.short_code_length);
            if validation::short_code(&candidate).is_err() {
                continue;
            }
            if !self
                .urls
                .short_code_exists(&candidate)
                .await
                .map_err(internal)?
            {
                return Ok(candidate);
            }
            tracing::warn!("generated short code collided, retrying");
        }

        Err(ApiError::Internal(anyhow::anyhow!(
            "could not find a free short code in {MAX_SHORT_CODE_ATTEMPTS} attempts"
        )))
    }

    fn to_response(&self, url: &Url) -> UrlResponse {
        url.to_response(&self.config.public_base_url, &self.config.api_prefix)
    }
}

fn internal(error: RepositoryError) -> ApiError {
    ApiError::Internal(anyhow::Error::new(error))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::http::StatusCode;

    use super::*;
    use crate::domain::url::UpdateUrlRequest;
    use crate::repository::memory::InMemoryUrlRepository;
    use crate::repository::UrlRepository as _;
    use crate::test_support;

    fn service() -> UrlService {
        UrlService::new(
            Arc::new(InMemoryUrlRepository::new()),
            Arc::new(test_support::test_config()),
        )
    }

    fn create(original_url: &str, short_code: Option<&str>) -> CreateUrlRequest {
        CreateUrlRequest {
            original_url: original_url.to_owned(),
            title: None,
            short_code: short_code.map(str::to_owned),
        }
    }

    #[tokio::test]
    async fn creates_a_link_with_a_generated_code() {
        let service = service();
        let url = service
            .create(Some(1), create("https://ref.si", None))
            .await
            .expect("creation succeeds");

        assert_eq!(url.clicks, 0);
        assert_eq!(url.short_code.chars().count(), 6);
        assert!(url.short_url.ends_with(&url.short_code));
    }

    #[tokio::test]
    async fn honours_a_vanity_code_and_rejects_a_duplicate() {
        let service = service();
        service
            .create(Some(1), create("https://ref.si", Some("refsi")))
            .await
            .expect("creation succeeds");

        let error = service
            .create(Some(2), create("https://example.com", Some("refsi")))
            .await
            .expect_err("the code is taken");

        assert_eq!(error.status(), StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn records_a_click_on_every_resolve() {
        let service = service();
        let created = service
            .create(None, create("https://ref.si", Some("refsi")))
            .await
            .expect("creation succeeds");

        for expected in 1..=3 {
            let resolved = service.resolve("refsi").await.expect("resolve succeeds");
            assert_eq!(resolved.clicks, expected);
            assert_eq!(resolved.id, created.id);
        }
    }

    #[tokio::test]
    async fn an_unknown_code_is_not_found() {
        let service = service();
        let error = service.resolve("nothing").await.expect_err("not found");
        assert_eq!(error.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn a_malformed_code_is_not_found_rather_than_a_query() {
        let service = service();
        for code in ["x", "'; DROP TABLE urls; --", "../../etc/passwd"] {
            let error = service.resolve(code).await.expect_err("not found");
            assert_eq!(error.status(), StatusCode::NOT_FOUND, "{code}");
        }
    }

    #[tokio::test]
    async fn one_owner_cannot_reach_another_owners_link() {
        let service = service();
        let created = service
            .create(Some(1), create("https://ref.si", None))
            .await
            .expect("creation succeeds");

        for error in [
            service
                .get_for_owner(2, created.id)
                .await
                .expect_err("hidden"),
            service
                .update_for_owner(
                    2,
                    created.id,
                    UpdateUrlRequest {
                        original_url: None,
                        title: Some("Mine now".to_owned()),
                        short_code: None,
                    }
                    .into_patch(2048)
                    .unwrap(),
                )
                .await
                .expect_err("hidden"),
            service
                .delete_for_owner(2, created.id)
                .await
                .expect_err("hidden"),
        ] {
            assert_eq!(error.status(), StatusCode::NOT_FOUND);
            assert_eq!(error.public_message(), "URL not found");
        }

        // The owner still has it.
        assert!(service.get_for_owner(1, created.id).await.is_ok());
    }

    #[tokio::test]
    async fn lists_only_the_owners_links() {
        let service = service();
        service
            .create(Some(1), create("https://ref.si", None))
            .await
            .unwrap();
        service
            .create(Some(2), create("https://example.com", None))
            .await
            .unwrap();
        service
            .create(None, create("https://anonymous.example", None))
            .await
            .unwrap();

        let urls = service.list_for_owner(1).await.expect("list succeeds");
        assert_eq!(urls.len(), 1);
        assert_eq!(urls[0].original_url, "https://ref.si");
    }

    #[tokio::test]
    async fn updates_the_fields_it_is_given_and_leaves_the_rest() {
        let service = service();
        let created = service
            .create(
                Some(1),
                CreateUrlRequest {
                    original_url: "https://ref.si".to_owned(),
                    title: Some("Refsi".to_owned()),
                    short_code: Some("refsi".to_owned()),
                },
            )
            .await
            .expect("creation succeeds");

        let updated = service
            .update_for_owner(
                1,
                created.id,
                UpdateUrlRequest {
                    original_url: Some("https://ref.si/about".to_owned()),
                    title: None,
                    short_code: None,
                }
                .into_patch(2048)
                .unwrap(),
            )
            .await
            .expect("update succeeds");

        assert_eq!(updated.original_url, "https://ref.si/about");
        assert_eq!(updated.title.as_deref(), Some("Refsi"));
        assert_eq!(updated.short_code, "refsi");
    }

    #[tokio::test]
    async fn refuses_to_create_a_link_to_a_javascript_url() {
        let service = service();
        let error = service
            .create(Some(1), create("javascript:alert(1)", None))
            .await
            .expect_err("creation fails");

        assert_eq!(error.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn refuses_to_follow_a_stored_url_another_writer_planted() {
        // A row written straight to the database, as a seed or another
        // backend might, bypassing this service's validation.
        let repository = Arc::new(InMemoryUrlRepository::new());
        repository
            .insert(NewUrl {
                owner: None,
                original_url: "javascript:alert(document.cookie)".to_owned(),
                short_code: "evil1".to_owned(),
                title: None,
            })
            .await
            .expect("insert succeeds");

        let service = UrlService::new(repository, Arc::new(test_support::test_config()));
        let error = service.resolve("evil1").await.expect_err("refused");

        assert_eq!(error.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn deleting_twice_is_not_found_the_second_time() {
        let service = service();
        let created = service
            .create(Some(1), create("https://ref.si", None))
            .await
            .unwrap();

        service.delete_for_owner(1, created.id).await.unwrap();
        let error = service
            .delete_for_owner(1, created.id)
            .await
            .expect_err("already gone");

        assert_eq!(error.status(), StatusCode::NOT_FOUND);
    }
}
