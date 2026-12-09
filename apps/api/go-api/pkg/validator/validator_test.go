package validator

import (
	"strings"
	"testing"

	"github.com/stretchr/testify/assert"
)

func TestValidateRedirectURL(t *testing.T) {
	valid := []string{"https://example.com", "http://example.com/a?b=c#d", "https://sub.example.co.id:8443/x"}
	invalid := []string{
		"", "javascript:alert(1)", "data:text/html,hi", "ftp://example.com", "file:///etc/passwd",
		"//example.com", "example.com", "https://", "https://user:pw@example.com", "https://exa mple.com",
		"https://example.com/" + strings.Repeat("a", URLMaxLength),
	}

	for _, u := range valid {
		assert.NoError(t, ValidateRedirectURL(u), u)
	}
	for _, u := range invalid {
		assert.Error(t, ValidateRedirectURL(u), u)
	}
}

func TestValidateShortCode(t *testing.T) {
	for _, c := range []string{"abcd", "A_b-9", "abcdefghij"} {
		assert.NoError(t, ValidateShortCode(c), c)
	}
	for _, c := range []string{"abc", "abcdefghijk", "has space", "slash/", "ümlaut"} {
		assert.Error(t, ValidateShortCode(c), c)
	}
}

func TestValidateEmail(t *testing.T) {
	assert.NoError(t, ValidateEmail("ada@example.com"))
	for _, e := range []string{"", "not-an-email", "Ada <ada@example.com>", "ada@localhost", "a@b@c.com"} {
		assert.Error(t, ValidateEmail(e), e)
	}
}

func TestValidatePassword(t *testing.T) {
	assert.NoError(t, ValidatePassword("long-enough"))
	assert.Error(t, ValidatePassword("short"))
	assert.Error(t, ValidatePassword(strings.Repeat("x", PasswordMaxLength+1)))
}
