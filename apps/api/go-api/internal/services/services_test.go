package services

import (
	"context"
	"errors"
	"regexp"
	"testing"
	"time"

	"github.com/golang-jwt/jwt/v5"
	"github.com/jackc/pgx/v5/pgconn"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"

	"github.com/refsigregory/refurl/apps/api/go-api/internal/models"
)

func ptr(s string) *string { return &s }

func TestCreateURLValidatesBeforeTouchingTheDatabase(t *testing.T) {
	// A nil *gorm.DB would panic if reached, which proves validation runs first.
	svc := NewURLService(nil)

	for _, bad := range []string{"javascript:alert(1)", "ftp://example.com", "not a url", "https://user:pw@example.com", ""} {
		_, err := svc.CreateURL(context.Background(), nil, &models.CreateURLRequest{OriginalURL: bad})
		var invalid *ValidationError
		assert.True(t, errors.As(err, &invalid), "%q should be rejected", bad)
	}

	_, err := svc.CreateURL(context.Background(), nil, &models.CreateURLRequest{
		OriginalURL: "https://example.com",
		ShortCode:   ptr("no spaces"),
	})
	var invalid *ValidationError
	require.True(t, errors.As(err, &invalid))
	assert.Equal(t, "short_code", invalid.Fields[0].Field)
}

func TestUpdateURLRequiresAField(t *testing.T) {
	_, err := NewURLService(nil).UpdateURL(context.Background(), 1, 1, &models.UpdateURLRequest{})
	var invalid *ValidationError
	assert.True(t, errors.As(err, &invalid))
}

func TestRegisterValidatesBeforeTouchingTheDatabase(t *testing.T) {
	svc := NewAuthService(nil, "test-secret-test-secret-test-secret", time.Hour)

	_, err := svc.Register(context.Background(), &models.RegisterRequest{Name: " ", Email: "not-an-email", Password: "short"})

	var invalid *ValidationError
	require.True(t, errors.As(err, &invalid))
	assert.Len(t, invalid.Fields, 3)
}

func TestGeneratedShortCodes(t *testing.T) {
	pattern := regexp.MustCompile(`^[A-Za-z0-9]{6}$`)
	seen := map[string]bool{}
	for i := 0; i < 200; i++ {
		code, err := generateShortCode(GeneratedShortCodeLength)
		require.NoError(t, err)
		assert.Regexp(t, pattern, code)
		seen[code] = true
	}
	assert.Greater(t, len(seen), 195, "codes should not repeat")
}

func TestTokenRoundTrip(t *testing.T) {
	svc := NewAuthService(nil, "test-secret-test-secret-test-secret", time.Hour)

	token, err := svc.generateToken(42)
	require.NoError(t, err)

	id, err := svc.ValidateToken(token)
	require.NoError(t, err)
	assert.Equal(t, uint(42), id)
}

func TestTokensThatMustBeRejected(t *testing.T) {
	svc := NewAuthService(nil, "test-secret-test-secret-test-secret", time.Hour)
	other := NewAuthService(nil, "another-secret-another-secret-xx", time.Hour)

	forged, _ := other.generateToken(1)

	unsigned := jwt.NewWithClaims(jwt.SigningMethodNone, jwt.RegisteredClaims{
		Subject: "1", Issuer: tokenIssuer, ExpiresAt: jwt.NewNumericDate(time.Now().Add(time.Hour)),
	})
	none, _ := unsigned.SignedString(jwt.UnsafeAllowNoneSignatureType)

	expired := NewAuthService(nil, "test-secret-test-secret-test-secret", -time.Hour)
	expired.expiresIn = -time.Hour
	old, _ := expired.generateToken(1)

	for name, token := range map[string]string{"wrong key": forged, "alg none": none, "expired": old, "garbage": "a.b.c"} {
		_, err := svc.ValidateToken(token)
		assert.Error(t, err, name)
	}
}

func TestIsUniqueViolation(t *testing.T) {
	assert.True(t, isUniqueViolation(&pgconn.PgError{Code: "23505"}))
	assert.False(t, isUniqueViolation(&pgconn.PgError{Code: "23503"}))
	assert.False(t, isUniqueViolation(errors.New("boom")))
	assert.False(t, isUniqueViolation(nil))
}
