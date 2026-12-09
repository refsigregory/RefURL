package com.refurl.url;

import static org.assertj.core.api.Assertions.assertThat;

import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

class RedirectUrlsTest {

    @ParameterizedTest
    @ValueSource(strings = {"https://example.com", "http://example.com/a?b=c#d", "https://sub.example.co.id:8443/x"})
    void acceptsHttpAndHttpsUrls(String url) {
        assertThat(RedirectUrls.isSafe(url)).isTrue();
    }

    @ParameterizedTest
    @ValueSource(strings = {"", " ", "javascript:alert(1)", "data:text/html,hi", "ftp://example.com",
            "file:///etc/passwd", "example.com", "//example.com", "https://user:pw@example.com",
            "https://exa mple.com"})
    void rejectsEverythingElse(String url) {
        assertThat(RedirectUrls.problem(url)).isPresent();
    }

    @org.junit.jupiter.api.Test
    void rejectsOverlongUrls() {
        assertThat(RedirectUrls.isSafe("https://example.com/" + "a".repeat(RedirectUrls.MAX_LENGTH))).isFalse();
    }
}
