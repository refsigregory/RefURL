package main

import (
	"context"
	"errors"
	"fmt"
	"log"
	"net/http"
	"os"
	"os/signal"
	"syscall"
	"time"

	"github.com/refsigregory/refurl/apps/api/go-api/configs"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/database"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/handlers"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/router"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/services"
)

func main() {
	config, err := configs.LoadConfig()
	if err != nil {
		log.Fatalf("Failed to load configuration: %v", err)
	}

	if err := run(config); err != nil {
		log.Fatal(err)
	}
}

func run(config *configs.Config) error {
	db, err := database.NewDatabase(config)
	if err != nil {
		return fmt.Errorf("failed to initialize database: %w", err)
	}
	defer db.Close()

	healthService := services.NewHealthService(db.GetDB(), config.NodeEnv)
	authService := services.NewAuthService(db.GetDB(), config.JWTSecret, config.JWTExpiresIn)
	urlService := services.NewURLService(db.GetDB())

	handler := router.New(
		router.Config{
			APIPrefix:      config.APIPrefix,
			AllowedOrigins: config.AllowedOrigins,
			RateLimit: router.RateLimitConfig{
				Enabled:       config.RateLimitEnabled,
				PerMinute:     config.RateLimitPerMinute,
				Burst:         config.RateLimitBurst,
				AuthPerMinute: config.RateLimitAuthPerMinute,
				TrustProxy:    config.TrustProxy,
			},
		},
		handlers.NewHealthHandler(healthService),
		handlers.NewAuthHandler(authService),
		handlers.NewURLHandler(urlService),
		authService,
	)

	server := &http.Server{
		Addr:              ":" + config.Port,
		Handler:           handler,
		ReadHeaderTimeout: 5 * time.Second,
		ReadTimeout:       15 * time.Second,
		WriteTimeout:      15 * time.Second,
		IdleTimeout:       60 * time.Second,
	}

	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()

	errs := make(chan error, 1)
	go func() {
		log.Printf("go-api listening on %s (%s)", server.Addr, config.NodeEnv)
		errs <- server.ListenAndServe()
	}()

	select {
	case err := <-errs:
		if !errors.Is(err, http.ErrServerClosed) {
			return err
		}
		return nil
	case <-ctx.Done():
	}

	log.Println("shutting down")
	shutdownCtx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	return server.Shutdown(shutdownCtx)
}
