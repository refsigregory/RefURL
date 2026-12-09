package handlers

import (
	"net/http"

	"github.com/refsigregory/refurl/apps/api/go-api/internal/api"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/services"
)

type HealthHandler struct {
	healthService *services.HealthService
}

func NewHealthHandler(healthService *services.HealthService) *HealthHandler {
	return &HealthHandler{healthService: healthService}
}

// GetStatus handles GET /health. An unhealthy dependency answers 503, which
// is what makes the endpoint usable as a readiness probe.
func (h *HealthHandler) GetStatus(w http.ResponseWriter, r *http.Request) {
	writeHealth(w, h.healthService.GetStatus(r.Context()))
}

// GetDetailedStatus handles GET /health/detailed.
func (h *HealthHandler) GetDetailedStatus(w http.ResponseWriter, r *http.Request) {
	writeHealth(w, h.healthService.GetDetailedStatus(r.Context()))
}

func writeHealth(w http.ResponseWriter, status *services.HealthStatus) {
	code := http.StatusOK
	if !status.Healthy() {
		code = http.StatusServiceUnavailable
	}
	api.JSON(w, code, status)
}
