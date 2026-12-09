package router

import (
	"net/http"

	"github.com/gorilla/mux"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/api"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/handlers"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/middleware"
)

// Config is what the router needs beyond the handlers.
type Config struct {
	APIPrefix      string
	AllowedOrigins []string
	RateLimit      RateLimitConfig
}

// RateLimitConfig sets the per-client request budgets. Auth routes get their
// own, tighter budget on top of the general one, to slow password guessing.
type RateLimitConfig struct {
	Enabled       bool
	PerMinute     int
	Burst         int
	AuthPerMinute int
	TrustProxy    bool
}

// New builds the HTTP handler, middleware included.
func New(
	cfg Config,
	healthHandler *handlers.HealthHandler,
	authHandler *handlers.AuthHandler,
	urlHandler *handlers.URLHandler,
	tokens middleware.TokenValidator,
) http.Handler {
	r := mux.NewRouter()
	r.NotFoundHandler = http.HandlerFunc(notFound)
	r.MethodNotAllowedHandler = http.HandlerFunc(methodNotAllowed)

	prefix := cfg.APIPrefix
	if prefix == "" {
		prefix = "/api"
	}
	apiRouter := r.PathPrefix(prefix).Subrouter()

	// Public.
	apiRouter.HandleFunc("/health", healthHandler.GetStatus).Methods(http.MethodGet)
	apiRouter.HandleFunc("/health/detailed", healthHandler.GetDetailedStatus).Methods(http.MethodGet)
	authLimit := func(h http.Handler) http.Handler { return h }
	if cfg.RateLimit.Enabled {
		authLimiter := middleware.NewRateLimiter(
			cfg.RateLimit.AuthPerMinute, cfg.RateLimit.AuthPerMinute, cfg.RateLimit.TrustProxy)
		authLimit = authLimiter.Middleware
	}
	apiRouter.Handle("/auth/register", authLimit(http.HandlerFunc(authHandler.Register))).Methods(http.MethodPost)
	apiRouter.Handle("/auth/login", authLimit(http.HandlerFunc(authHandler.Login))).Methods(http.MethodPost)
	apiRouter.HandleFunc("/urls/go/{shortCode}", urlHandler.RedirectToOriginal).Methods(http.MethodGet)
	apiRouter.Handle("/urls/shorten",
		middleware.OptionalAuth(tokens)(http.HandlerFunc(urlHandler.ShortenURL)),
	).Methods(http.MethodPost)

	// Owner-scoped: every route needs a valid token.
	auth := middleware.Auth(tokens)
	apiRouter.Handle("/urls", auth(http.HandlerFunc(urlHandler.CreateURL))).Methods(http.MethodPost)
	apiRouter.Handle("/urls", auth(http.HandlerFunc(urlHandler.GetUserURLs))).Methods(http.MethodGet)
	apiRouter.Handle("/urls/{id}", auth(http.HandlerFunc(urlHandler.GetURL))).Methods(http.MethodGet)
	apiRouter.Handle("/urls/{id}", auth(http.HandlerFunc(urlHandler.UpdateURL))).Methods(http.MethodPut)
	apiRouter.Handle("/urls/{id}", auth(http.HandlerFunc(urlHandler.DeleteURL))).Methods(http.MethodDelete)

	// Outermost first: every response, including a 404 or a recovered panic,
	// is logged and carries the security headers.
	var handler http.Handler = r
	if cfg.RateLimit.Enabled {
		limiter := middleware.NewRateLimiter(
			cfg.RateLimit.PerMinute, cfg.RateLimit.Burst, cfg.RateLimit.TrustProxy)
		handler = limiter.Middleware(handler)
	}
	handler = middleware.Recover(handler)
	handler = middleware.CORS(cfg.AllowedOrigins)(handler)
	handler = middleware.SecurityHeaders(handler)
	handler = middleware.Logger(handler)
	return handler
}

func notFound(w http.ResponseWriter, _ *http.Request) {
	api.Error(w, http.StatusNotFound, "Route not found")
}

func methodNotAllowed(w http.ResponseWriter, _ *http.Request) {
	api.Error(w, http.StatusMethodNotAllowed, "Method not allowed")
}
