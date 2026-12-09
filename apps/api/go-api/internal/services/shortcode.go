package services

import (
	"crypto/rand"
	"math/big"
)

const (
	shortCodeAlphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789"
	// GeneratedShortCodeLength is the length of a code the service picks.
	GeneratedShortCodeLength = 6
)

// generateShortCode returns a random code from a CSPRNG, so codes cannot be
// predicted from one another.
func generateShortCode(length int) (string, error) {
	max := big.NewInt(int64(len(shortCodeAlphabet)))
	code := make([]byte, length)
	for i := range code {
		n, err := rand.Int(rand.Reader, max)
		if err != nil {
			return "", err
		}
		code[i] = shortCodeAlphabet[n.Int64()]
	}
	return string(code), nil
}
