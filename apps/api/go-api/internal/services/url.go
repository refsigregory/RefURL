package services

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"time"

	"github.com/refsigregory/refurl/apps/api/go-api/internal/models"
	"github.com/refsigregory/refurl/apps/api/go-api/pkg/validator"
	"gorm.io/gorm"
	"gorm.io/gorm/clause"
)

// generateAttempts bounds the retries when a generated code collides.
const generateAttempts = 5

type URLServiceInterface interface {
	// CreateURL stores a link. owner is nil for a link made without signing in.
	CreateURL(ctx context.Context, owner *uint, req *models.CreateURLRequest) (*models.URLResponse, error)
	GetURLByID(ctx context.Context, userID uint, id uint) (*models.URLResponse, error)
	GetUserURLs(ctx context.Context, userID uint) ([]models.URLResponse, error)
	UpdateURL(ctx context.Context, userID uint, id uint, req *models.UpdateURLRequest) (*models.URLResponse, error)
	DeleteURL(ctx context.Context, userID uint, id uint) error
	// ResolveShortCode counts a click and returns the link to redirect to.
	ResolveShortCode(ctx context.Context, shortCode string) (*models.URLResponse, error)
}

type URLService struct {
	db *gorm.DB
}

func NewURLService(db *gorm.DB) *URLService {
	return &URLService{db: db}
}

func normaliseTitle(title *string, v *ValidationError) *string {
	if title == nil {
		return nil
	}
	trimmed := strings.TrimSpace(*title)
	if trimmed == "" {
		return nil
	}
	if len([]rune(trimmed)) > validator.TextMaxLength {
		v.check("title", fmt.Errorf("must be at most %d characters long", validator.TextMaxLength))
	}
	return &trimmed
}

func (s *URLService) CreateURL(ctx context.Context, owner *uint, req *models.CreateURLRequest) (*models.URLResponse, error) {
	v := &ValidationError{}
	originalURL := strings.TrimSpace(req.OriginalURL)
	v.check("original_url", validator.ValidateRedirectURL(originalURL))
	title := normaliseTitle(req.Title, v)

	var requested string
	if req.ShortCode != nil && strings.TrimSpace(*req.ShortCode) != "" {
		requested = strings.TrimSpace(*req.ShortCode)
		v.check("short_code", validator.ValidateShortCode(requested))
	}
	if err := v.orNil(); err != nil {
		return nil, err
	}

	url := &models.URL{
		Owner:       owner,
		OriginalURL: originalURL,
		Title:       title,
		ClicksAt:    time.Now().UTC(),
	}

	// A requested code is tried once: taken means taken. A generated one is
	// retried, because a collision is just bad luck.
	for attempt := 0; ; attempt++ {
		if requested != "" {
			url.ShortCode = requested
		} else {
			code, err := generateShortCode(GeneratedShortCodeLength)
			if err != nil {
				return nil, fmt.Errorf("generate short code: %w", err)
			}
			url.ShortCode = code
		}

		err := s.db.WithContext(ctx).Create(url).Error
		if err == nil {
			break
		}
		if !isUniqueViolation(err) {
			return nil, fmt.Errorf("insert url: %w", err)
		}
		if requested != "" {
			return nil, ErrConflict
		}
		if attempt+1 >= generateAttempts {
			return nil, fmt.Errorf("no free short code after %d attempts", generateAttempts)
		}
		url.ID = 0
	}

	resp := url.ToResponse()
	return &resp, nil
}

func (s *URLService) findOwned(ctx context.Context, userID, id uint) (*models.URL, error) {
	var url models.URL
	err := s.db.WithContext(ctx).Where("id = ? AND owner = ?", id, userID).First(&url).Error
	if errors.Is(err, gorm.ErrRecordNotFound) {
		return nil, ErrNotFound
	}
	if err != nil {
		return nil, fmt.Errorf("find url: %w", err)
	}
	return &url, nil
}

func (s *URLService) GetURLByID(ctx context.Context, userID uint, id uint) (*models.URLResponse, error) {
	url, err := s.findOwned(ctx, userID, id)
	if err != nil {
		return nil, err
	}
	resp := url.ToResponse()
	return &resp, nil
}

func (s *URLService) GetUserURLs(ctx context.Context, userID uint) ([]models.URLResponse, error) {
	var urls []models.URL
	err := s.db.WithContext(ctx).
		Where("owner = ?", userID).
		Order("created_at DESC, id DESC").
		Find(&urls).Error
	if err != nil {
		return nil, fmt.Errorf("list urls: %w", err)
	}

	responses := make([]models.URLResponse, len(urls))
	for i := range urls {
		responses[i] = urls[i].ToResponse()
	}
	return responses, nil
}

func (s *URLService) UpdateURL(ctx context.Context, userID uint, id uint, req *models.UpdateURLRequest) (*models.URLResponse, error) {
	v := &ValidationError{}
	updates := map[string]interface{}{}

	if req.OriginalURL != nil {
		originalURL := strings.TrimSpace(*req.OriginalURL)
		v.check("original_url", validator.ValidateRedirectURL(originalURL))
		updates["original_url"] = originalURL
	}
	if req.Title != nil {
		updates["title"] = normaliseTitle(req.Title, v)
	}
	if req.ShortCode != nil {
		code := strings.TrimSpace(*req.ShortCode)
		v.check("short_code", validator.ValidateShortCode(code))
		updates["short_code"] = code
	}
	if len(updates) == 0 {
		v.check("body", errors.New("must change original_url, title or short_code"))
	}
	if err := v.orNil(); err != nil {
		return nil, err
	}

	var url models.URL
	result := s.db.WithContext(ctx).
		Model(&url).
		Clauses(clause.Returning{}).
		Where("id = ? AND owner = ?", id, userID).
		Updates(updates)
	if isUniqueViolation(result.Error) {
		return nil, ErrConflict
	}
	if result.Error != nil {
		return nil, fmt.Errorf("update url: %w", result.Error)
	}
	if result.RowsAffected == 0 {
		return nil, ErrNotFound
	}

	resp := url.ToResponse()
	return &resp, nil
}

func (s *URLService) DeleteURL(ctx context.Context, userID uint, id uint) error {
	result := s.db.WithContext(ctx).Where("id = ? AND owner = ?", id, userID).Delete(&models.URL{})
	if result.Error != nil {
		return fmt.Errorf("delete url: %w", result.Error)
	}
	if result.RowsAffected == 0 {
		return ErrNotFound
	}
	return nil
}

func (s *URLService) ResolveShortCode(ctx context.Context, shortCode string) (*models.URLResponse, error) {
	// One statement, so concurrent clicks are all counted.
	var url models.URL
	result := s.db.WithContext(ctx).
		Model(&url).
		Clauses(clause.Returning{}).
		Where("short_code = ?", shortCode).
		UpdateColumns(map[string]interface{}{
			"clicks":    gorm.Expr("clicks + 1"),
			"clicks_at": time.Now().UTC(),
		})
	if result.Error != nil {
		return nil, fmt.Errorf("resolve short code: %w", result.Error)
	}
	if result.RowsAffected == 0 {
		return nil, ErrNotFound
	}

	// Rows written by a seed or another backend have not been through this
	// service's rules, so the target is checked again on the way out.
	if err := validator.ValidateRedirectURL(url.OriginalURL); err != nil {
		return nil, ErrNotFound
	}

	resp := url.ToResponse()
	return &resp, nil
}
