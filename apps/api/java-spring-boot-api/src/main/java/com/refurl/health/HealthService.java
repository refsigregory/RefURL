package com.refurl.health;

import java.time.Duration;
import java.time.Instant;
import java.time.temporal.ChronoUnit;
import java.util.Map;

import com.fasterxml.jackson.annotation.JsonInclude;
import com.refurl.config.AppProperties;

import org.springframework.jdbc.core.JdbcTemplate;
import org.springframework.stereotype.Service;

/** The snapshot served to probes and the dashboard. */
@Service
public class HealthService {

    private static final String VERSION = "1.0.0";

    private final JdbcTemplate jdbc;
    private final String environment;
    private final Instant startedAt = Instant.now();

    public HealthService(JdbcTemplate jdbc, AppProperties properties) {
        this.jdbc = jdbc;
        this.environment = properties.environment();
    }

    @JsonInclude(JsonInclude.Include.NON_NULL)
    public record Health(
            String status,
            String timestamp,
            long uptimeSeconds,
            String version,
            String environment,
            Database database,
            Map<String, Long> stats) {

        public boolean healthy() {
            return "healthy".equals(status);
        }
    }

    @JsonInclude(JsonInclude.Include.NON_NULL)
    public record Database(String status, Long latencyMs) {
    }

    /** Cheap enough for a liveness probe. */
    public Health status() {
        return snapshot(false);
    }

    /** Adds the link counters. */
    public Health detailed() {
        return snapshot(true);
    }

    private Health snapshot(boolean withStats) {
        String timestamp = Instant.now().truncatedTo(ChronoUnit.SECONDS).toString();
        long uptime = Duration.between(startedAt, Instant.now()).toSeconds();

        long start = System.nanoTime();
        try {
            jdbc.queryForObject("SELECT 1", Integer.class);
        } catch (RuntimeException e) {
            return new Health("unhealthy", timestamp, uptime, VERSION, environment,
                    new Database("disconnected", null), null);
        }
        long latency = Duration.ofNanos(System.nanoTime() - start).toMillis();

        Map<String, Long> stats = null;
        if (withStats) {
            stats = jdbc.queryForObject(
                    "SELECT COUNT(*) AS total_urls, COALESCE(SUM(clicks), 0) AS total_clicks FROM urls",
                    (rs, row) -> Map.of("total_urls", rs.getLong(1), "total_clicks", rs.getLong(2)));
        }
        return new Health("healthy", timestamp, uptime, VERSION, environment,
                new Database("connected", latency), stats);
    }
}
