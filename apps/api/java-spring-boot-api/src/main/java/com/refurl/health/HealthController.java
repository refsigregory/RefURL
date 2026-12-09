package com.refurl.health;

import com.refurl.health.HealthService.Health;

import org.springframework.http.HttpStatus;
import org.springframework.http.ResponseEntity;
import org.springframework.web.bind.annotation.GetMapping;
import org.springframework.web.bind.annotation.RequestMapping;
import org.springframework.web.bind.annotation.RestController;

/**
 * Served unwrapped, as every backend does, because probes read these fields
 * directly. An unhealthy dependency answers 503, which is what makes the
 * endpoint usable as a readiness probe.
 */
@RestController
@RequestMapping("/health")
public class HealthController {

    private final HealthService health;

    public HealthController(HealthService health) {
        this.health = health;
    }

    @GetMapping
    public ResponseEntity<Health> status() {
        return respond(health.status());
    }

    @GetMapping("/detailed")
    public ResponseEntity<Health> detailed() {
        return respond(health.detailed());
    }

    private static ResponseEntity<Health> respond(Health snapshot) {
        return ResponseEntity.status(snapshot.healthy() ? HttpStatus.OK : HttpStatus.SERVICE_UNAVAILABLE)
                .body(snapshot);
    }
}
