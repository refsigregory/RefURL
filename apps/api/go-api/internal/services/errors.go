package services

import (
	"errors"
	"strings"

	"github.com/refsigregory/refurl/apps/api/go-api/internal/api"
)

var (
	// ErrNotFound is returned for a missing record, and for one that belongs
	// to someone else, so ids cannot be probed.
	ErrNotFound = errors.New("not found")
	// ErrConflict is returned when a unique value is already taken.
	ErrConflict = errors.New("conflict")
	// ErrInvalidCredentials is the one answer for a wrong password and an
	// unknown email alike.
	ErrInvalidCredentials = errors.New("invalid email or password")
)

// ValidationError lists every invalid field of a request.
type ValidationError struct {
	Fields []api.FieldError
}

func (e *ValidationError) Error() string {
	parts := make([]string, len(e.Fields))
	for i, f := range e.Fields {
		parts[i] = f.Field + " " + f.Message
	}
	return "request body is invalid: " + strings.Join(parts, ", ")
}

// check records err against field, if there is one.
func (e *ValidationError) check(field string, err error) {
	if err != nil {
		e.Fields = append(e.Fields, api.FieldError{Field: field, Message: err.Error()})
	}
}

// orNil returns the error only when a field failed.
func (e *ValidationError) orNil() error {
	if len(e.Fields) == 0 {
		return nil
	}
	return e
}

// isUniqueViolation reports whether err is a Postgres unique_violation.
func isUniqueViolation(err error) bool {
	if err == nil {
		return false
	}
	var coded interface{ SQLState() string }
	if errors.As(err, &coded) {
		return coded.SQLState() == "23505"
	}
	return strings.Contains(err.Error(), "SQLSTATE 23505")
}
