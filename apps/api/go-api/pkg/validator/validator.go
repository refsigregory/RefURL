// Package validator holds the input rules shared by the services.
package validator

import (
	"errors"
	"fmt"
	"net/mail"
	"net/url"
	"regexp"
	"strings"
	"unicode"
	"unicode/utf8"
)

const (
	PasswordMinLength  = 8
	PasswordMaxLength  = 128
	TextMaxLength      = 255
	ShortCodeMinLength = 4
	ShortCodeMaxLength = 10
	URLMaxLength       = 2048
)

var (
	ErrInvalidEmail    = errors.New("must be a valid email address")
	ErrInvalidPassword = fmt.Errorf("must be between %d and %d characters long", PasswordMinLength, PasswordMaxLength)
	ErrEmptyField      = errors.New("must not be empty")

	shortCodePattern = regexp.MustCompile(`^[A-Za-z0-9_-]+$`)
)

// ValidateEmail checks that email is a single bare address.
func ValidateEmail(email string) error {
	if email == "" {
		return ErrEmptyField
	}
	if len(email) > TextMaxLength {
		return ErrInvalidEmail
	}
	parsed, err := mail.ParseAddress(email)
	if err != nil || parsed.Address != email || !strings.Contains(email[strings.LastIndex(email, "@"):], ".") {
		return ErrInvalidEmail
	}
	return nil
}

// ValidatePassword checks the password length.
func ValidatePassword(password string) error {
	n := utf8.RuneCountInString(password)
	if n == 0 {
		return ErrEmptyField
	}
	if n < PasswordMinLength || n > PasswordMaxLength {
		return ErrInvalidPassword
	}
	return nil
}

// ValidateText checks a required, length-limited text field.
func ValidateText(value string) error {
	if strings.TrimSpace(value) == "" {
		return ErrEmptyField
	}
	if utf8.RuneCountInString(value) > TextMaxLength {
		return fmt.Errorf("must be at most %d characters long", TextMaxLength)
	}
	return nil
}

// ValidateRedirectURL checks a URL the service will later redirect a browser
// to. Only absolute http and https URLs with a host are accepted: a stored
// javascript: or data: URL would turn the short link into an XSS vector, and
// embedded credentials would be handed to whoever follows it.
func ValidateRedirectURL(raw string) error {
	if raw == "" {
		return ErrEmptyField
	}
	if len(raw) > URLMaxLength {
		return fmt.Errorf("must be at most %d characters long", URLMaxLength)
	}
	for _, r := range raw {
		if unicode.IsSpace(r) || unicode.IsControl(r) {
			return errors.New("must not contain whitespace or control characters")
		}
	}

	parsed, err := url.Parse(raw)
	if err != nil || !parsed.IsAbs() {
		return errors.New("must be an absolute URL")
	}
	if parsed.Scheme != "http" && parsed.Scheme != "https" {
		return fmt.Errorf("scheme %q is not allowed, use http or https", parsed.Scheme)
	}
	if parsed.Hostname() == "" {
		return errors.New("must include a host")
	}
	if parsed.User != nil {
		return errors.New("must not embed credentials")
	}
	return nil
}

// ValidateShortCode checks a requested vanity code.
func ValidateShortCode(code string) error {
	if len(code) < ShortCodeMinLength || len(code) > ShortCodeMaxLength {
		return fmt.Errorf("must be between %d and %d characters long", ShortCodeMinLength, ShortCodeMaxLength)
	}
	if !shortCodePattern.MatchString(code) {
		return errors.New("may only contain letters, digits, '-' and '_'")
	}
	return nil
}

// SanitizeString removes leading/trailing whitespace.
func SanitizeString(s string) string {
	return strings.TrimSpace(s)
}
