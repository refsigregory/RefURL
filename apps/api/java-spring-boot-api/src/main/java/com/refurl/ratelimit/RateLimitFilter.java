package com.refurl.ratelimit;

import java.io.IOException;
import java.time.Clock;
import java.util.concurrent.ConcurrentHashMap;

import com.refurl.common.ErrorResponse;

import jakarta.servlet.FilterChain;
import jakarta.servlet.ServletException;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

import org.springframework.http.HttpStatus;
import org.springframework.http.MediaType;
import org.springframework.web.filter.OncePerRequestFilter;

import tools.jackson.databind.json.JsonMapper;

/**
 * Per-client-IP rate limiting with token buckets: a general budget for every
 * request and a tighter one for {@code /auth/*}, to slow password guessing.
 * Over budget the API answers 429 with {@code Retry-After}, in the shared
 * error envelope.
 *
 * <p>The buckets live in memory, so each instance counts on its own. Put a
 * shared limiter in front when you run more than one.
 */
public class RateLimitFilter extends OncePerRequestFilter {

    private final TokenBuckets general;
    private final TokenBuckets auth;
    private final boolean trustProxy;
    private final JsonMapper json;

    public RateLimitFilter(RateLimitSettings settings, JsonMapper json, Clock clock) {
        this.general = new TokenBuckets(settings.perMinute(), settings.burst(), clock);
        this.auth = new TokenBuckets(settings.authPerMinute(), settings.authPerMinute(), clock);
        this.trustProxy = settings.trustProxy();
        this.json = json;
    }

    @Override
    protected void doFilterInternal(HttpServletRequest request, HttpServletResponse response, FilterChain chain)
            throws ServletException, IOException {
        String client = clientIp(request, trustProxy);

        long waitSeconds = general.tryAcquire(client);
        if (waitSeconds == 0 && request.getServletPath().startsWith("/auth/")) {
            waitSeconds = auth.tryAcquire(client);
        }
        if (waitSeconds > 0) {
            response.setStatus(HttpStatus.TOO_MANY_REQUESTS.value());
            response.setHeader("Retry-After", Long.toString(waitSeconds));
            response.setContentType(MediaType.APPLICATION_JSON_VALUE);
            json.writeValue(response.getOutputStream(),
                    ErrorResponse.of(HttpStatus.TOO_MANY_REQUESTS, "Too many requests, please try again later"));
            return;
        }
        chain.doFilter(request, response);
    }

    /**
     * Who to charge for a request. {@code X-Forwarded-For} is read only when
     * the deployment says a proxy overwrites it: trusting it otherwise lets any
     * client claim a fresh address, and a fresh budget, with every request.
     */
    static String clientIp(HttpServletRequest request, boolean trustProxy) {
        if (trustProxy) {
            String forwarded = request.getHeader("X-Forwarded-For");
            if (forwarded != null && !forwarded.isBlank()) {
                String first = forwarded.split(",", 2)[0].trim();
                if (!first.isEmpty() && first.matches("[0-9A-Fa-f:.]+")) {
                    return first;
                }
            }
        }
        return request.getRemoteAddr();
    }

    /** One token bucket per key, refilled continuously. */
    static final class TokenBuckets {

        private static final long SWEEP_EVERY_NANOS = 60_000_000_000L;

        private final double tokensPerNano;
        private final double capacity;
        private final Clock clock;
        private final ConcurrentHashMap<String, Bucket> buckets = new ConcurrentHashMap<>();
        private volatile long lastSweep;

        TokenBuckets(int perMinute, int burst, Clock clock) {
            this.tokensPerNano = Math.max(perMinute, 1) / 60_000_000_000.0;
            this.capacity = Math.max(burst, 1);
            this.clock = clock;
            this.lastSweep = nanos();
        }

        /** Spends one token; returns 0 when allowed, otherwise the seconds to wait. */
        long tryAcquire(String key) {
            long now = nanos();
            sweep(now);
            Bucket bucket = buckets.computeIfAbsent(key, k -> new Bucket(capacity, now));
            synchronized (bucket) {
                bucket.tokens = Math.min(capacity, bucket.tokens + (now - bucket.updated) * tokensPerNano);
                bucket.updated = now;
                if (bucket.tokens >= 1) {
                    bucket.tokens -= 1;
                    return 0;
                }
                double waitNanos = (1 - bucket.tokens) / tokensPerNano;
                // Round up: a Retry-After of 0 invites an immediate retry.
                return Math.max(1, (long) Math.ceil(waitNanos / 1_000_000_000.0));
            }
        }

        int size() {
            return buckets.size();
        }

        /** Drops buckets that have refilled completely, so idle clients hold no memory. */
        private void sweep(long now) {
            if (now - lastSweep < SWEEP_EVERY_NANOS) {
                return;
            }
            lastSweep = now;
            long fullAfter = (long) (capacity / tokensPerNano);
            buckets.entrySet().removeIf(e -> now - e.getValue().updated > fullAfter);
        }

        private long nanos() {
            return clock.millis() * 1_000_000L;
        }

        private static final class Bucket {
            double tokens;
            long updated;

            Bucket(double tokens, long updated) {
                this.tokens = tokens;
                this.updated = updated;
            }
        }
    }
}
