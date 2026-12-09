package configs

import (
	"errors"
	"fmt"
	"os"
	"strconv"
	"strings"
	"time"
)

// devJWTSecret is the development fallback. A production process refuses it.
const devJWTSecret = "your-secret-key"

type Config struct {
	// Server
	NodeEnv   string
	Port      string
	LogLevel  string
	APIPrefix string

	// Database
	DatabaseURL string
	DBDriver    string
	DBHost      string
	DBPort      int
	DBName      string
	DBUser      string
	DBPassword  string
	DBSSLMode   string

	// JWT
	JWTSecret    string
	JWTExpiresIn time.Duration

	// CORS: comma-separated origins; empty allows any origin outside production.
	AllowedOrigins []string

	// Rate limiting, per client IP.
	RateLimitEnabled       bool
	RateLimitPerMinute     int
	RateLimitBurst         int
	RateLimitAuthPerMinute int
	// TrustProxy reads the client IP from X-Forwarded-For. Only set it behind
	// a proxy that overwrites that header.
	TrustProxy bool

	// Email
	SMTPHost string
	SMTPPort int
	SMTPUser string
	SMTPPass string

	// Initial setup
	InitialUserPassword string
}

func LoadConfig() (*Config, error) {
	config := &Config{
		// Server
		NodeEnv:   getEnv("NODE_ENV", getEnv("APP_ENV", "development")),
		Port:      getEnv("PORT", getEnv("APP_PORT", "8080")),
		LogLevel:  getEnv("LOG_LEVEL", "info"),
		APIPrefix: getEnv("API_PREFIX", "/api"),

		// Database
		DatabaseURL: getEnv("DATABASE_URL", ""),
		DBDriver:    getEnv("DB_DRIVER", "postgres"),
		DBHost:      getEnv("DB_HOST", "localhost"),
		DBPort:      getEnvAsInt("DB_PORT", 5432),
		DBName:      getEnv("DB_NAME", "refurl"),
		DBUser:      getEnv("DB_USER", "postgres"),
		DBPassword:  getEnv("DB_PASSWORD", "password"),
		DBSSLMode:   getEnv("DB_SSL_MODE", "disable"),

		// JWT
		JWTSecret:    getEnv("JWT_SECRET", devJWTSecret),
		JWTExpiresIn: getEnvAsDuration("JWT_EXPIRES_IN", 24*time.Hour),

		AllowedOrigins: splitList(getEnv("CORS_ALLOWED_ORIGINS", "")),

		RateLimitEnabled:       getEnvAsBool("RATE_LIMIT_ENABLED", true),
		RateLimitPerMinute:     getEnvAsInt("RATE_LIMIT_PER_MINUTE", 120),
		RateLimitBurst:         getEnvAsInt("RATE_LIMIT_BURST", 20),
		RateLimitAuthPerMinute: getEnvAsInt("RATE_LIMIT_AUTH_PER_MINUTE", 10),
		TrustProxy:             getEnvAsBool("TRUST_PROXY", false),

		// Email
		SMTPHost: getEnv("SMTP_HOST", ""),
		SMTPPort: getEnvAsInt("SMTP_PORT", 587),
		SMTPUser: getEnv("SMTP_USER", ""),
		SMTPPass: getEnv("SMTP_PASS", ""),

		// Initial setup
		InitialUserPassword: getEnv("INITIAL_USER_PASSWORD", "admin123"),
	}

	if err := config.validate(); err != nil {
		return nil, err
	}
	return config, nil
}

// validate refuses to start a production process on development defaults.
func (c *Config) validate() error {
	if c.NodeEnv != "production" {
		return nil
	}
	if c.JWTSecret == devJWTSecret || len(c.JWTSecret) < 32 {
		return errors.New("JWT_SECRET must be set to at least 32 characters in production")
	}
	if len(c.AllowedOrigins) == 0 {
		return errors.New("CORS_ALLOWED_ORIGINS must be set in production")
	}
	return nil
}

func splitList(value string) []string {
	var items []string
	for _, item := range strings.Split(value, ",") {
		if item = strings.TrimSpace(item); item != "" {
			items = append(items, item)
		}
	}
	return items
}

func getEnv(key, defaultValue string) string {
	if value, exists := os.LookupEnv(key); exists {
		return value
	}
	return defaultValue
}

func getEnvAsInt(key string, defaultValue int) int {
	if value, exists := os.LookupEnv(key); exists {
		if intValue, err := strconv.Atoi(value); err == nil {
			return intValue
		}
	}
	return defaultValue
}

func getEnvAsBool(key string, defaultValue bool) bool {
	if value, exists := os.LookupEnv(key); exists {
		if boolValue, err := strconv.ParseBool(value); err == nil {
			return boolValue
		}
	}
	return defaultValue
}

func getEnvAsDuration(key string, defaultValue time.Duration) time.Duration {
	if value, exists := os.LookupEnv(key); exists {
		if duration, err := time.ParseDuration(value); err == nil {
			return duration
		}
	}
	return defaultValue
}

// GetDSN returns the database connection string
func (c *Config) GetDSN() string {
	if c.DatabaseURL != "" {
		return c.DatabaseURL
	}

	return fmt.Sprintf("host=%s port=%d user=%s password=%s dbname=%s sslmode=%s",
		c.DBHost, c.DBPort, c.DBUser, c.DBPassword, c.DBName, c.DBSSLMode)
}
