package com.refurl.ratelimit;

import static org.assertj.core.api.Assertions.assertThat;

import java.time.Clock;
import java.time.Duration;
import java.time.Instant;
import java.time.ZoneId;
import java.time.ZoneOffset;

import org.junit.jupiter.api.Test;
import org.springframework.mock.web.MockFilterChain;
import org.springframework.mock.web.MockHttpServletRequest;
import org.springframework.mock.web.MockHttpServletResponse;

import tools.jackson.databind.json.JsonMapper;

class RateLimitFilterTest {

    /** A clock the test moves by hand. */
    static final class ManualClock extends Clock {
        Instant now = Instant.EPOCH;

        @Override
        public ZoneId getZone() {
            return ZoneOffset.UTC;
        }

        @Override
        public Clock withZone(ZoneId zone) {
            return this;
        }

        @Override
        public Instant instant() {
            return now;
        }
    }

    @Test
    void bucketSpendsTheBurstThenRefills() {
        ManualClock clock = new ManualClock();
        var buckets = new RateLimitFilter.TokenBuckets(60, 2, clock); // one token a second

        assertThat(buckets.tryAcquire("a")).isZero();
        assertThat(buckets.tryAcquire("a")).isZero();
        assertThat(buckets.tryAcquire("a")).isEqualTo(1);
        assertThat(buckets.tryAcquire("b")).isZero();

        clock.now = clock.now.plus(Duration.ofSeconds(1));
        assertThat(buckets.tryAcquire("a")).isZero();
    }

    @Test
    void idleClientsAreSwept() {
        ManualClock clock = new ManualClock();
        var buckets = new RateLimitFilter.TokenBuckets(60, 2, clock);

        buckets.tryAcquire("a");
        clock.now = clock.now.plus(Duration.ofMinutes(2));
        buckets.tryAcquire("b");

        assertThat(buckets.size()).isEqualTo(1);
    }

    @Test
    void authRoutesGetTheirOwnTighterBudget() throws Exception {
        var filter = new RateLimitFilter(new RateLimitSettings(true, 100, 100, 1, false),
                JsonMapper.builder().build(), new ManualClock());

        assertThat(send(filter, "/auth/login").getStatus()).isEqualTo(200);

        MockHttpServletResponse limited = send(filter, "/auth/login");
        assertThat(limited.getStatus()).isEqualTo(429);
        assertThat(limited.getHeader("Retry-After")).isEqualTo("60");
        assertThat(limited.getContentAsString())
                .contains("\"success\":false")
                .contains("\"code\":\"too_many_requests\"");

        // The general budget is untouched.
        assertThat(send(filter, "/urls/shorten").getStatus()).isEqualTo(200);
    }

    @Test
    void forwardedForIsReadOnlyWhenTrusted() {
        var request = new MockHttpServletRequest();
        request.setRemoteAddr("198.51.100.1");
        request.addHeader("X-Forwarded-For", "203.0.113.9, 10.0.0.1");

        assertThat(RateLimitFilter.clientIp(request, false)).isEqualTo("198.51.100.1");
        assertThat(RateLimitFilter.clientIp(request, true)).isEqualTo("203.0.113.9");
    }

    private static MockHttpServletResponse send(RateLimitFilter filter, String path) throws Exception {
        var request = new MockHttpServletRequest("POST", "/api" + path);
        request.setContextPath("/api");
        request.setServletPath(path);
        request.setRemoteAddr("203.0.113.7");
        var response = new MockHttpServletResponse();
        filter.doFilter(request, response, new MockFilterChain());
        return response;
    }
}
