package models

import (
	"time"
)

// URL maps onto the shared `urls` table. Owner and Title are nullable there:
// a link made without signing in has no owner.
type URL struct {
	ID          uint   `gorm:"primaryKey"`
	Owner       *uint  `gorm:"column:owner"`
	OriginalURL string `gorm:"not null"`
	ShortCode   string `gorm:"not null"`
	Title       *string
	Clicks      int64 `gorm:"not null;default:0"`
	CreatedAt   time.Time
	ClicksAt    time.Time
}

// TableName specifies the table name for the URL model.
func (URL) TableName() string {
	return "urls"
}

type CreateURLRequest struct {
	OriginalURL string  `json:"original_url"`
	Title       *string `json:"title"`
	ShortCode   *string `json:"short_code"`
}

// UpdateURLRequest is a patch: a nil field leaves the stored value alone.
type UpdateURLRequest struct {
	OriginalURL *string `json:"original_url"`
	Title       *string `json:"title"`
	ShortCode   *string `json:"short_code"`
}

type URLResponse struct {
	ID          uint      `json:"id"`
	OriginalURL string    `json:"original_url"`
	ShortCode   string    `json:"short_code"`
	Title       *string   `json:"title"`
	Clicks      int64     `json:"clicks"`
	CreatedAt   time.Time `json:"created_at"`
	ClicksAt    time.Time `json:"clicks_at"`
}

// ToResponse builds the public view of a link.
func (u *URL) ToResponse() URLResponse {
	return URLResponse{
		ID:          u.ID,
		OriginalURL: u.OriginalURL,
		ShortCode:   u.ShortCode,
		Title:       u.Title,
		Clicks:      u.Clicks,
		CreatedAt:   u.CreatedAt,
		ClicksAt:    u.ClicksAt,
	}
}
