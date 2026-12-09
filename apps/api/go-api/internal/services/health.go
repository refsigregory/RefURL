package services

import (
	"context"
	"time"

	"gorm.io/gorm"
)

const version = "1.0.0"

type HealthService struct {
	db        *gorm.DB
	env       string
	startTime time.Time
}

func NewHealthService(db *gorm.DB, env string) *HealthService {
	return &HealthService{db: db, env: env, startTime: time.Now()}
}

type DatabaseHealth struct {
	Status    string `json:"status"`
	LatencyMs *int64 `json:"latency_ms,omitempty"`
}

type URLStats struct {
	TotalURLs   int64 `json:"total_urls"`
	TotalClicks int64 `json:"total_clicks"`
}

// HealthStatus is served unwrapped: probes and uptime checks read it directly.
type HealthStatus struct {
	Status        string         `json:"status"`
	Timestamp     string         `json:"timestamp"`
	UptimeSeconds int64          `json:"uptime_seconds"`
	Version       string         `json:"version"`
	Environment   string         `json:"environment"`
	Database      DatabaseHealth `json:"database"`
	Stats         *URLStats      `json:"stats,omitempty"`
}

// Healthy reports whether every dependency is up.
func (h *HealthStatus) Healthy() bool {
	return h.Status == "healthy"
}

func (s *HealthService) snapshot(ctx context.Context) *HealthStatus {
	status := &HealthStatus{
		Status:        "healthy",
		Timestamp:     time.Now().UTC().Format(time.RFC3339),
		UptimeSeconds: int64(time.Since(s.startTime).Seconds()),
		Version:       version,
		Environment:   s.env,
		Database:      DatabaseHealth{Status: "connected"},
	}

	ctx, cancel := context.WithTimeout(ctx, 2*time.Second)
	defer cancel()

	start := time.Now()
	sqlDB, err := s.db.DB()
	if err == nil {
		err = sqlDB.PingContext(ctx)
	}
	if err != nil {
		status.Status = "unhealthy"
		status.Database.Status = "disconnected"
		return status
	}
	latency := time.Since(start).Milliseconds()
	status.Database.LatencyMs = &latency
	return status
}

// GetStatus is cheap enough for a liveness probe.
func (s *HealthService) GetStatus(ctx context.Context) *HealthStatus {
	return s.snapshot(ctx)
}

// GetDetailedStatus adds link counters.
func (s *HealthService) GetDetailedStatus(ctx context.Context) *HealthStatus {
	status := s.snapshot(ctx)
	if !status.Healthy() {
		return status
	}

	var stats URLStats
	err := s.db.WithContext(ctx).
		Table("urls").
		Select("COUNT(*) AS total_urls, COALESCE(SUM(clicks), 0) AS total_clicks").
		Scan(&stats).Error
	if err == nil {
		status.Stats = &stats
	}
	return status
}
