package handlers

import (
	"net/http"

	"github.com/gorilla/mux"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/api"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/middleware"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/models"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/services"
)

const (
	msgURLNotFound   = "URL not found"
	msgShortCodeUsed = "This short code is already taken"
)

type URLHandler struct {
	urlService services.URLServiceInterface
}

func NewURLHandler(urlService services.URLServiceInterface) *URLHandler {
	return &URLHandler{urlService: urlService}
}

// CreateURL handles POST /urls: a link owned by the caller.
func (h *URLHandler) CreateURL(w http.ResponseWriter, r *http.Request) {
	userID, ok := middleware.UserID(r.Context())
	if !ok {
		api.Error(w, http.StatusUnauthorized, "Authentication required")
		return
	}
	h.create(w, r, &userID)
}

// ShortenURL handles POST /urls/shorten: public, and attributed to the
// caller when a valid token is sent.
func (h *URLHandler) ShortenURL(w http.ResponseWriter, r *http.Request) {
	var owner *uint
	if userID, ok := middleware.UserID(r.Context()); ok {
		owner = &userID
	}
	h.create(w, r, owner)
}

func (h *URLHandler) create(w http.ResponseWriter, r *http.Request, owner *uint) {
	var req models.CreateURLRequest
	if !decodeJSON(w, r, &req) {
		return
	}

	url, err := h.urlService.CreateURL(r.Context(), owner, &req)
	if err != nil {
		respondError(w, err, msgURLNotFound, msgShortCodeUsed)
		return
	}

	api.Created(w, "URL created successfully", url)
}

// GetURL handles GET /urls/{id}.
func (h *URLHandler) GetURL(w http.ResponseWriter, r *http.Request) {
	userID, _ := middleware.UserID(r.Context())
	id, ok := pathID(w, r)
	if !ok {
		return
	}

	url, err := h.urlService.GetURLByID(r.Context(), userID, id)
	if err != nil {
		respondError(w, err, msgURLNotFound, msgShortCodeUsed)
		return
	}

	api.OK(w, url)
}

// GetUserURLs handles GET /urls: the caller's links, newest first.
func (h *URLHandler) GetUserURLs(w http.ResponseWriter, r *http.Request) {
	userID, _ := middleware.UserID(r.Context())

	urls, err := h.urlService.GetUserURLs(r.Context(), userID)
	if err != nil {
		respondError(w, err, msgURLNotFound, msgShortCodeUsed)
		return
	}

	api.OK(w, urls)
}

// UpdateURL handles PUT /urls/{id}.
func (h *URLHandler) UpdateURL(w http.ResponseWriter, r *http.Request) {
	userID, _ := middleware.UserID(r.Context())
	id, ok := pathID(w, r)
	if !ok {
		return
	}

	var req models.UpdateURLRequest
	if !decodeJSON(w, r, &req) {
		return
	}

	url, err := h.urlService.UpdateURL(r.Context(), userID, id, &req)
	if err != nil {
		respondError(w, err, msgURLNotFound, msgShortCodeUsed)
		return
	}

	api.OK(w, url)
}

// DeleteURL handles DELETE /urls/{id}.
func (h *URLHandler) DeleteURL(w http.ResponseWriter, r *http.Request) {
	userID, _ := middleware.UserID(r.Context())
	id, ok := pathID(w, r)
	if !ok {
		return
	}

	if err := h.urlService.DeleteURL(r.Context(), userID, id); err != nil {
		respondError(w, err, msgURLNotFound, msgShortCodeUsed)
		return
	}

	api.OKMessage(w, "URL deleted successfully", nil)
}

// RedirectToOriginal handles GET /urls/go/{shortCode}.
//
// 302 rather than 301: a permanent redirect is cached by the browser, after
// which the click is never counted again and an edited link no longer takes
// effect for anyone who followed it once.
func (h *URLHandler) RedirectToOriginal(w http.ResponseWriter, r *http.Request) {
	url, err := h.urlService.ResolveShortCode(r.Context(), mux.Vars(r)["shortCode"])
	if err != nil {
		respondError(w, err, msgURLNotFound, msgShortCodeUsed)
		return
	}

	w.Header().Set("Location", url.OriginalURL)
	w.Header().Set("Cache-Control", "no-store, max-age=0")
	// The destination has no business learning which link was followed.
	w.Header().Set("Referrer-Policy", "no-referrer")
	api.JSON(w, http.StatusFound, api.Envelope{Success: true, Data: url})
}
