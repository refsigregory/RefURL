package com.refurl.config;

import java.time.Duration;
import java.util.List;

import org.springframework.boot.context.properties.ConfigurationProperties;
import org.springframework.boot.context.properties.bind.DefaultValue;

/**
 * Application settings, bound from {@code app.*} in application.yml, which
 * reads them from the environment.
 *
 * @param environment    development, test or production
 * @param jwt            token signing settings
 * @param allowedOrigins origins allowed by CORS; empty allows none
 */
@ConfigurationProperties(prefix = "app")
public record AppProperties(
        @DefaultValue("development") String environment,
        Jwt jwt,
        @DefaultValue List<String> allowedOrigins) {

    /** The development fallback for {@code JWT_SECRET}. Production refuses it. */
    public static final String DEV_JWT_SECRET = "dev-only-secret-change-me-dev-only-secret-change-me";

    public AppProperties {
        if (jwt == null) {
            jwt = new Jwt(DEV_JWT_SECRET, Duration.ofHours(24), "refurl");
        }
        if ("production".equals(environment)) {
            if (DEV_JWT_SECRET.equals(jwt.secret())) {
                throw new IllegalStateException("JWT_SECRET must be set in production");
            }
            if (allowedOrigins.stream().anyMatch("*"::equals)) {
                throw new IllegalStateException("CORS_ALLOWED_ORIGINS must not be * in production");
            }
        }
        if (jwt.secret().getBytes(java.nio.charset.StandardCharsets.UTF_8).length < 32) {
            throw new IllegalStateException("JWT_SECRET must be at least 32 bytes");
        }
    }

    public record Jwt(
            @DefaultValue(DEV_JWT_SECRET) String secret,
            @DefaultValue("24h") Duration expiresIn,
            @DefaultValue("refurl") String issuer) {
    }
}
