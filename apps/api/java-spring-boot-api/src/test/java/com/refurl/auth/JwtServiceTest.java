package com.refurl.auth;

import static org.assertj.core.api.Assertions.assertThat;

import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.Base64;
import java.util.List;

import com.refurl.config.AppProperties;

import org.junit.jupiter.api.Test;

class JwtServiceTest {

    private static JwtService service(String secret, Duration expiresIn, String issuer) {
        return new JwtService(new AppProperties("test", new AppProperties.Jwt(secret, expiresIn, issuer), List.of()));
    }

    private final JwtService jwt = service("test-secret-test-secret-test-secret-1234", Duration.ofHours(1), "refurl");

    @Test
    void roundTrips() {
        assertThat(jwt.verify(jwt.issue(42))).contains(42L);
    }

    @Test
    void rejectsATokenSignedWithAnotherKey() {
        JwtService other = service("another-secret-another-secret-another-12", Duration.ofHours(1), "refurl");
        assertThat(jwt.verify(other.issue(1))).isEmpty();
    }

    @Test
    void rejectsAnExpiredToken() {
        JwtService expired = service("test-secret-test-secret-test-secret-1234", Duration.ofHours(-1), "refurl");
        assertThat(jwt.verify(expired.issue(1))).isEmpty();
    }

    @Test
    void rejectsATokenFromAnotherIssuer() {
        JwtService other = service("test-secret-test-secret-test-secret-1234", Duration.ofHours(1), "someone-else");
        assertThat(jwt.verify(other.issue(1))).isEmpty();
    }

    @Test
    void rejectsAnUnsignedToken() {
        Base64.Encoder b64 = Base64.getUrlEncoder().withoutPadding();
        String header = b64.encodeToString("{\"alg\":\"none\"}".getBytes(StandardCharsets.UTF_8));
        String body = b64.encodeToString(
                "{\"sub\":\"1\",\"iss\":\"refurl\",\"exp\":4102444800}".getBytes(StandardCharsets.UTF_8));
        assertThat(jwt.verify(header + "." + body + ".")).isEmpty();
    }

    @Test
    void rejectsGarbage() {
        assertThat(jwt.verify("a.b.c")).isEmpty();
    }
}
