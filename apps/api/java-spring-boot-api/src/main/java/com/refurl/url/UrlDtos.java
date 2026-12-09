package com.refurl.url;

import java.time.LocalDateTime;

/** Request and response shapes of the link endpoints. */
public final class UrlDtos {

    private UrlDtos() {
    }

    public record CreateUrlRequest(String originalUrl, String title, String shortCode) {
    }

    /** A patch: a null field leaves the stored value alone. */
    public record UpdateUrlRequest(String originalUrl, String title, String shortCode) {
    }

    public record UrlResponse(
            long id,
            String originalUrl,
            String shortCode,
            String title,
            long clicks,
            LocalDateTime createdAt,
            LocalDateTime clicksAt) {

        static UrlResponse from(Url url) {
            return new UrlResponse(url.getId(), url.getOriginalUrl(), url.getShortCode(), url.getTitle(),
                    url.getClicks(), url.getCreatedAt(), url.getClicksAt());
        }
    }
}
