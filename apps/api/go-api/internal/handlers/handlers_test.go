package handlers

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"testing"

	"github.com/gorilla/mux"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/mock"
	"github.com/stretchr/testify/require"

	"github.com/refsigregory/refurl/apps/api/go-api/internal/api"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/middleware"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/models"
	"github.com/refsigregory/refurl/apps/api/go-api/internal/services"
)

type mockURLService struct{ mock.Mock }

func (m *mockURLService) CreateURL(ctx context.Context, owner *uint, req *models.CreateURLRequest) (*models.URLResponse, error) {
	args := m.Called(ctx, owner, req)
	resp, _ := args.Get(0).(*models.URLResponse)
	return resp, args.Error(1)
}

func (m *mockURLService) GetURLByID(ctx context.Context, userID, id uint) (*models.URLResponse, error) {
	args := m.Called(ctx, userID, id)
	resp, _ := args.Get(0).(*models.URLResponse)
	return resp, args.Error(1)
}

func (m *mockURLService) GetUserURLs(ctx context.Context, userID uint) ([]models.URLResponse, error) {
	args := m.Called(ctx, userID)
	resp, _ := args.Get(0).([]models.URLResponse)
	return resp, args.Error(1)
}

func (m *mockURLService) UpdateURL(ctx context.Context, userID, id uint, req *models.UpdateURLRequest) (*models.URLResponse, error) {
	args := m.Called(ctx, userID, id, req)
	resp, _ := args.Get(0).(*models.URLResponse)
	return resp, args.Error(1)
}

func (m *mockURLService) DeleteURL(ctx context.Context, userID, id uint) error {
	return m.Called(ctx, userID, id).Error(0)
}

func (m *mockURLService) ResolveShortCode(ctx context.Context, code string) (*models.URLResponse, error) {
	args := m.Called(ctx, code)
	resp, _ := args.Get(0).(*models.URLResponse)
	return resp, args.Error(1)
}

type mockAuthService struct{ mock.Mock }

func (m *mockAuthService) Register(ctx context.Context, req *models.RegisterRequest) (*models.AuthResponse, error) {
	args := m.Called(ctx, req)
	resp, _ := args.Get(0).(*models.AuthResponse)
	return resp, args.Error(1)
}

func (m *mockAuthService) Login(ctx context.Context, req *models.LoginRequest) (*models.AuthResponse, error) {
	args := m.Called(ctx, req)
	resp, _ := args.Get(0).(*models.AuthResponse)
	return resp, args.Error(1)
}

func request(method, path, body string, userID uint, vars map[string]string) *http.Request {
	req := httptest.NewRequest(method, path, bytes.NewBufferString(body))
	req.Header.Set("Content-Type", "application/json")
	if userID != 0 {
		req = req.WithContext(middleware.WithUserID(req.Context(), userID))
	}
	if vars != nil {
		req = mux.SetURLVars(req, vars)
	}
	return req
}

func decode(t *testing.T, w *httptest.ResponseRecorder) map[string]interface{} {
	t.Helper()
	var body map[string]interface{}
	require.NoError(t, json.Unmarshal(w.Body.Bytes(), &body), w.Body.String())
	return body
}

func errorCode(body map[string]interface{}) interface{} {
	detail, _ := body["error"].(map[string]interface{})
	return detail["code"]
}

var sampleURL = &models.URLResponse{ID: 1, OriginalURL: "https://example.com", ShortCode: "abc123"}

func TestCreateURL(t *testing.T) {
	invalid := &services.ValidationError{Fields: []api.FieldError{{Field: "original_url", Message: "must be an absolute URL"}}}

	tests := []struct {
		name     string
		body     string
		userID   uint
		result   *models.URLResponse
		err      error
		called   bool
		status   int
		wantCode string
	}{
		{name: "created", body: `{"original_url":"https://example.com"}`, userID: 1, result: sampleURL, called: true, status: http.StatusCreated},
		{name: "no user", body: `{"original_url":"https://example.com"}`, status: http.StatusUnauthorized, wantCode: "unauthorized"},
		{name: "malformed json", body: `{"original_url":`, userID: 1, status: http.StatusBadRequest, wantCode: "bad_request"},
		{name: "trailing data", body: `{} {}`, userID: 1, status: http.StatusBadRequest, wantCode: "bad_request"},
		{name: "invalid", body: `{"original_url":"nope"}`, userID: 1, err: invalid, called: true, status: http.StatusUnprocessableEntity, wantCode: "validation_error"},
		{name: "taken", body: `{"original_url":"https://example.com","short_code":"taken"}`, userID: 1, err: services.ErrConflict, called: true, status: http.StatusConflict, wantCode: "conflict"},
		{name: "internal", body: `{"original_url":"https://example.com"}`, userID: 1, err: errors.New("pq: connection refused to 10.0.0.5"), called: true, status: http.StatusInternalServerError, wantCode: "internal_error"},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			svc := new(mockURLService)
			if tt.called {
				svc.On("CreateURL", mock.Anything, mock.Anything, mock.Anything).Return(tt.result, tt.err)
			}
			w := httptest.NewRecorder()

			NewURLHandler(svc).CreateURL(w, request(http.MethodPost, "/urls", tt.body, tt.userID, nil))

			assert.Equal(t, tt.status, w.Code)
			body := decode(t, w)
			if tt.wantCode == "" {
				assert.Equal(t, true, body["success"])
				assert.NotNil(t, body["data"])
			} else {
				assert.Equal(t, false, body["success"])
				assert.Equal(t, tt.wantCode, errorCode(body))
				assert.NotContains(t, w.Body.String(), "10.0.0.5", "internal causes must not leak")
			}
			svc.AssertExpectations(t)
		})
	}
}

func TestShortenURLIsAnonymousWithoutAToken(t *testing.T) {
	svc := new(mockURLService)
	svc.On("CreateURL", mock.Anything, (*uint)(nil), mock.Anything).Return(sampleURL, nil)
	w := httptest.NewRecorder()

	NewURLHandler(svc).ShortenURL(w, request(http.MethodPost, "/urls/shorten", `{"original_url":"https://example.com"}`, 0, nil))

	assert.Equal(t, http.StatusCreated, w.Code)
	svc.AssertExpectations(t)
}

func TestGetURL(t *testing.T) {
	t.Run("found", func(t *testing.T) {
		svc := new(mockURLService)
		svc.On("GetURLByID", mock.Anything, uint(7), uint(1)).Return(sampleURL, nil)
		w := httptest.NewRecorder()

		NewURLHandler(svc).GetURL(w, request(http.MethodGet, "/urls/1", "", 7, map[string]string{"id": "1"}))

		assert.Equal(t, http.StatusOK, w.Code)
		assert.Equal(t, true, decode(t, w)["success"])
	})

	t.Run("someone else's link is not found", func(t *testing.T) {
		svc := new(mockURLService)
		svc.On("GetURLByID", mock.Anything, uint(7), uint(1)).Return(nil, services.ErrNotFound)
		w := httptest.NewRecorder()

		NewURLHandler(svc).GetURL(w, request(http.MethodGet, "/urls/1", "", 7, map[string]string{"id": "1"}))

		assert.Equal(t, http.StatusNotFound, w.Code)
		assert.Equal(t, "not_found", errorCode(decode(t, w)))
	})

	t.Run("an id that is not a number is not found", func(t *testing.T) {
		w := httptest.NewRecorder()

		NewURLHandler(new(mockURLService)).GetURL(w, request(http.MethodGet, "/urls/x", "", 7, map[string]string{"id": "x"}))

		assert.Equal(t, http.StatusNotFound, w.Code)
	})
}

func TestDeleteURL(t *testing.T) {
	svc := new(mockURLService)
	svc.On("DeleteURL", mock.Anything, uint(7), uint(1)).Return(nil)
	w := httptest.NewRecorder()

	NewURLHandler(svc).DeleteURL(w, request(http.MethodDelete, "/urls/1", "", 7, map[string]string{"id": "1"}))

	assert.Equal(t, http.StatusOK, w.Code)
	body := decode(t, w)
	assert.Equal(t, true, body["success"])
	assert.Equal(t, "URL deleted successfully", body["message"])
}

func TestRedirect(t *testing.T) {
	t.Run("302 with no caching", func(t *testing.T) {
		svc := new(mockURLService)
		svc.On("ResolveShortCode", mock.Anything, "abc123").Return(sampleURL, nil)
		w := httptest.NewRecorder()

		NewURLHandler(svc).RedirectToOriginal(w, request(http.MethodGet, "/urls/go/abc123", "", 0, map[string]string{"shortCode": "abc123"}))

		assert.Equal(t, http.StatusFound, w.Code)
		assert.Equal(t, "https://example.com", w.Header().Get("Location"))
		assert.Contains(t, w.Header().Get("Cache-Control"), "no-store")
	})

	t.Run("unknown code", func(t *testing.T) {
		svc := new(mockURLService)
		svc.On("ResolveShortCode", mock.Anything, "nope").Return(nil, services.ErrNotFound)
		w := httptest.NewRecorder()

		NewURLHandler(svc).RedirectToOriginal(w, request(http.MethodGet, "/urls/go/nope", "", 0, map[string]string{"shortCode": "nope"}))

		assert.Equal(t, http.StatusNotFound, w.Code)
	})
}

func TestRegister(t *testing.T) {
	profile := models.UserProfile{ID: 1, Name: "Ada", Email: "ada@example.com"}

	tests := []struct {
		name   string
		result *models.AuthResponse
		err    error
		status int
	}{
		{name: "created", result: &models.AuthResponse{Token: "t", User: profile}, status: http.StatusCreated},
		{name: "email taken", err: services.ErrConflict, status: http.StatusConflict},
		{name: "invalid", err: &services.ValidationError{Fields: []api.FieldError{{Field: "email", Message: "x"}}}, status: http.StatusUnprocessableEntity},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			svc := new(mockAuthService)
			svc.On("Register", mock.Anything, mock.Anything).Return(tt.result, tt.err)
			w := httptest.NewRecorder()

			NewAuthHandler(svc).Register(w, request(http.MethodPost, "/auth/register", `{"name":"Ada","email":"ada@example.com","password":"long-enough"}`, 0, nil))

			assert.Equal(t, tt.status, w.Code)
		})
	}
}

func TestLoginFailureIsUnauthorized(t *testing.T) {
	svc := new(mockAuthService)
	svc.On("Login", mock.Anything, mock.Anything).Return(nil, services.ErrInvalidCredentials)
	w := httptest.NewRecorder()

	NewAuthHandler(svc).Login(w, request(http.MethodPost, "/auth/login", `{"email":"a@b.co","password":"x"}`, 0, nil))

	assert.Equal(t, http.StatusUnauthorized, w.Code)
	assert.Equal(t, "unauthorized", errorCode(decode(t, w)))
}
