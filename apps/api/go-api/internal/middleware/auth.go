package middleware

import (
	"context"
	"net/http"
	"strings"

	"github.com/refsigregory/refurl/apps/api/go-api/internal/api"
)

// TokenValidator turns a bearer token into a user id.
type TokenValidator interface {
	ValidateToken(token string) (uint, error)
}

type contextKey struct{}

var userIDKey = contextKey{}

// WithUserID returns ctx carrying the signed-in user's id.
func WithUserID(ctx context.Context, userID uint) context.Context {
	return context.WithValue(ctx, userIDKey, userID)
}

// UserID returns the signed-in user's id, if the request carried a valid token.
func UserID(ctx context.Context) (uint, bool) {
	id, ok := ctx.Value(userIDKey).(uint)
	return id, ok
}

func bearerToken(r *http.Request) (string, bool) {
	header := r.Header.Get("Authorization")
	scheme, token, found := strings.Cut(header, " ")
	if !found || !strings.EqualFold(scheme, "Bearer") || strings.TrimSpace(token) == "" {
		return "", false
	}
	return strings.TrimSpace(token), true
}

// Auth rejects a request without a valid bearer token with 401.
func Auth(validator TokenValidator) func(http.Handler) http.Handler {
	return func(next http.Handler) http.Handler {
		return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			token, ok := bearerToken(r)
			if !ok {
				api.Error(w, http.StatusUnauthorized, "Authentication required")
				return
			}

			userID, err := validator.ValidateToken(token)
			if err != nil {
				api.Error(w, http.StatusUnauthorized, "Invalid or expired token")
				return
			}

			next.ServeHTTP(w, r.WithContext(WithUserID(r.Context(), userID)))
		})
	}
}

// OptionalAuth attaches the user when a valid token is sent, and lets the
// request through anonymously otherwise. A token that is sent but invalid is
// still rejected, so a client never silently loses its identity.
func OptionalAuth(validator TokenValidator) func(http.Handler) http.Handler {
	return func(next http.Handler) http.Handler {
		return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			if r.Header.Get("Authorization") == "" {
				next.ServeHTTP(w, r)
				return
			}
			Auth(validator)(next).ServeHTTP(w, r)
		})
	}
}
