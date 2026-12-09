package middleware

import (
	"math"
	"net"
	"net/http"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/refsigregory/refurl/apps/api/go-api/internal/api"
)

// RateLimiter is a per-client token bucket: each client may spend up to
// burst requests at once, and earns perMinute requests back every minute.
// It keeps its state in memory, so each process counts on its own; put a
// shared limiter in front when you run more than one instance.
type RateLimiter struct {
	rate       float64 // tokens per second
	burst      float64
	trustProxy bool
	now        func() time.Time

	mu        sync.Mutex
	buckets   map[string]*bucket
	lastSweep time.Time
}

type bucket struct {
	tokens float64
	seen   time.Time
}

// NewRateLimiter allows perMinute requests a minute per client, with up to
// burst at once. trustProxy reads the client address from X-Forwarded-For,
// which is only safe behind a proxy that overwrites that header.
func NewRateLimiter(perMinute, burst int, trustProxy bool) *RateLimiter {
	if perMinute < 1 {
		perMinute = 1
	}
	if burst < 1 {
		burst = 1
	}
	return &RateLimiter{
		rate:       float64(perMinute) / 60,
		burst:      float64(burst),
		trustProxy: trustProxy,
		now:        time.Now,
		buckets:    make(map[string]*bucket),
	}
}

// Allow spends one token for key. When none is left it reports how long the
// client should wait.
func (l *RateLimiter) Allow(key string) (bool, time.Duration) {
	l.mu.Lock()
	defer l.mu.Unlock()

	now := l.now()
	l.sweep(now)

	b, ok := l.buckets[key]
	if !ok {
		b = &bucket{tokens: l.burst, seen: now}
		l.buckets[key] = b
	} else {
		elapsed := now.Sub(b.seen).Seconds()
		b.tokens = math.Min(l.burst, b.tokens+elapsed*l.rate)
		b.seen = now
	}

	if b.tokens >= 1 {
		b.tokens--
		return true, 0
	}
	wait := time.Duration((1 - b.tokens) / l.rate * float64(time.Second))
	return false, wait
}

// sweep drops buckets that have refilled completely, so idle clients do not
// hold memory. It runs at most once a minute.
func (l *RateLimiter) sweep(now time.Time) {
	if now.Sub(l.lastSweep) < time.Minute {
		return
	}
	l.lastSweep = now
	full := time.Duration(l.burst / l.rate * float64(time.Second))
	for key, b := range l.buckets {
		if now.Sub(b.seen) > full {
			delete(l.buckets, key)
		}
	}
}

// Middleware rejects a client that is over its budget with 429 and a
// Retry-After header, in the shared error envelope.
func (l *RateLimiter) Middleware(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		ok, wait := l.Allow(clientIP(r, l.trustProxy))
		if !ok {
			seconds := int(math.Ceil(wait.Seconds()))
			if seconds < 1 {
				// A Retry-After of 0 invites an immediate retry.
				seconds = 1
			}
			w.Header().Set("Retry-After", strconv.Itoa(seconds))
			api.Error(w, http.StatusTooManyRequests, "Too many requests, please try again later")
			return
		}
		next.ServeHTTP(w, r)
	})
}

// clientIP works out who to charge for a request. X-Forwarded-For is only
// read when the deployment says a proxy overwrites it: trusting it otherwise
// would let any client claim a fresh address, and a fresh budget, each time.
func clientIP(r *http.Request, trustProxy bool) string {
	if trustProxy {
		if forwarded := r.Header.Get("X-Forwarded-For"); forwarded != "" {
			first := strings.TrimSpace(strings.Split(forwarded, ",")[0])
			if ip := net.ParseIP(first); ip != nil {
				return ip.String()
			}
		}
	}
	host, _, err := net.SplitHostPort(r.RemoteAddr)
	if err != nil {
		return r.RemoteAddr
	}
	return host
}
