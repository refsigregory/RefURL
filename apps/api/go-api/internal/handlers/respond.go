package handlers

import (
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"strconv"

	"github.com/gorilla/mux"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/api"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/services"
	"github.com/refsigregory/refurl/apps/api/go-api/pkg/logger"
)

// maxBodyBytes caps a request body.
const maxBodyBytes = 64 << 10

// decodeJSON reads one JSON object from the body into dst.
func decodeJSON(w http.ResponseWriter, r *http.Request, dst interface{}) bool {
	r.Body = http.MaxBytesReader(w, r.Body, maxBodyBytes)
	dec := json.NewDecoder(r.Body)
	if err := dec.Decode(dst); err != nil {
		var tooLarge *http.MaxBytesError
		if errors.As(err, &tooLarge) {
			api.Error(w, http.StatusRequestEntityTooLarge, "Request body is too large")
			return false
		}
		api.Error(w, http.StatusBadRequest, "Request body must be a JSON object")
		return false
	}
	if _, err := dec.Token(); err != io.EOF {
		api.Error(w, http.StatusBadRequest, "Request body must be a single JSON object")
		return false
	}
	return true
}

// pathID parses the {id} route variable.
func pathID(w http.ResponseWriter, r *http.Request) (uint, bool) {
	id, err := strconv.ParseUint(mux.Vars(r)["id"], 10, 64)
	if err != nil || id == 0 {
		// Not a link id at all, so there is no such link.
		api.Error(w, http.StatusNotFound, "URL not found")
		return 0, false
	}
	return uint(id), true
}

// respondError maps a service error onto the shared error envelope. Anything
// unexpected is logged and answered with a generic message, so database
// errors never reach a client.
func respondError(w http.ResponseWriter, err error, notFound, conflict string) {
	var invalid *services.ValidationError
	switch {
	case errors.As(err, &invalid):
		api.ErrorWithDetails(w, http.StatusUnprocessableEntity, "request body is invalid", invalid.Fields)
	case errors.Is(err, services.ErrNotFound):
		api.Error(w, http.StatusNotFound, notFound)
	case errors.Is(err, services.ErrConflict):
		api.Error(w, http.StatusConflict, conflict)
	case errors.Is(err, services.ErrInvalidCredentials):
		api.Error(w, http.StatusUnauthorized, "Invalid email or password")
	default:
		logger.Error("unhandled error: %v", err)
		api.Error(w, http.StatusInternalServerError, "Internal server error")
	}
}
