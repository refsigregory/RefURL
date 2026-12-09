package com.refurl.auth;

import java.nio.charset.StandardCharsets;
import java.time.Instant;
import java.util.Date;
import java.util.Optional;
import java.util.UUID;

import javax.crypto.SecretKey;

import com.refurl.config.AppProperties;

import io.jsonwebtoken.Claims;
import io.jsonwebtoken.JwtException;
import io.jsonwebtoken.Jwts;
import io.jsonwebtoken.security.Keys;

import org.springframework.stereotype.Service;

/**
 * HS256 tokens carrying {@code sub}, {@code iss}, {@code iat}, {@code exp}
 * and {@code jti}. Parsing verifies the signature, the issuer and the expiry;
 * unsigned ({@code alg: none}) tokens are rejected by the parser.
 */
@Service
public class JwtService {

    private final SecretKey key;
    private final AppProperties.Jwt settings;

    public JwtService(AppProperties properties) {
        this.settings = properties.jwt();
        this.key = Keys.hmacShaKeyFor(settings.secret().getBytes(StandardCharsets.UTF_8));
    }

    public String issue(long userId) {
        Instant now = Instant.now();
        return Jwts.builder()
                .subject(Long.toString(userId))
                .issuer(settings.issuer())
                .issuedAt(Date.from(now))
                .expiration(Date.from(now.plus(settings.expiresIn())))
                .id(UUID.randomUUID().toString())
                .signWith(key, Jwts.SIG.HS256)
                .compact();
    }

    /** The user id a valid token was issued for, or empty for any invalid token. */
    public Optional<Long> verify(String token) {
        try {
            Claims claims = Jwts.parser()
                    .verifyWith(key)
                    .requireIssuer(settings.issuer())
                    .build()
                    .parseSignedClaims(token)
                    .getPayload();
            if (claims.getExpiration() == null) {
                return Optional.empty();
            }
            long id = Long.parseLong(claims.getSubject());
            return id > 0 ? Optional.of(id) : Optional.empty();
        } catch (JwtException | IllegalArgumentException e) {
            return Optional.empty();
        }
    }
}
