package handlers

import (
	"net/http"

	"github.com/refsigregory/refurl/apps/api/go-api/internal/api"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/models"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/services"
)

type AuthHandler struct {
	authService services.AuthServiceInterface
}

func NewAuthHandler(authService services.AuthServiceInterface) *AuthHandler {
	return &AuthHandler{authService: authService}
}

// Register handles POST /auth/register.
func (h *AuthHandler) Register(w http.ResponseWriter, r *http.Request) {
	var req models.RegisterRequest
	if !decodeJSON(w, r, &req) {
		return
	}

	resp, err := h.authService.Register(r.Context(), &req)
	if err != nil {
		respondError(w, err, "Not found", "An account with this email already exists")
		return
	}

	api.Created(w, "User registered successfully", resp)
}

// Login handles POST /auth/login.
func (h *AuthHandler) Login(w http.ResponseWriter, r *http.Request) {
	var req models.LoginRequest
	if !decodeJSON(w, r, &req) {
		return
	}

	resp, err := h.authService.Login(r.Context(), &req)
	if err != nil {
		respondError(w, err, "Not found", "Conflict")
		return
	}

	api.OKMessage(w, "Login successful", resp)
}
