package com.refurl.ratelimit;

import org.springframework.boot.context.properties.ConfigurationProperties;
import org.springframework.boot.context.properties.bind.DefaultValue;

/**
 * Rate-limit settings, bound from {@code app.rate-limit.*}.
 *
 * @param enabled       turn the limiter off, for example behind a gateway that limits already
 * @param perMinute     requests a minute per client IP
 * @param burst         requests a client may send at once
 * @param authPerMinute requests a minute per client IP to {@code /auth/*}
 * @param trustProxy    read the client IP from X-Forwarded-For; only behind a proxy that overwrites it
 */
@ConfigurationProperties(prefix = "app.rate-limit")
public record RateLimitSettings(
        @DefaultValue("true") boolean enabled,
        @DefaultValue("120") int perMinute,
        @DefaultValue("20") int burst,
        @DefaultValue("10") int authPerMinute,
        @DefaultValue("false") boolean trustProxy) {
}
