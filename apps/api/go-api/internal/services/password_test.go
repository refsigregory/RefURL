package services

import (
	"testing"

	"github.com/stretchr/testify/assert"
)

// Written by argon2-cffi (the Flask backend) with the parameters every
// Argon2id backend uses: m=19456, t=2, p=1.
const argon2idFixture = "$argon2id$v=19$m=19456,t=2,p=1$ex1ORx/HRDr2Yt1mD9VhxA$lko0unEQFcYn4s8ZE9Ood2taUP5wapDFg2BjMG6wexc"

const fixturePassword = "Corr3ct-Horse-Battery!"

func TestVerifyPasswordReadsBcrypt(t *testing.T) {
	hashed, err := hashPassword(fixturePassword)
	assert.NoError(t, err)
	assert.Contains(t, hashed, "$2a$")
	assert.True(t, verifyPassword(hashed, fixturePassword))
	assert.False(t, verifyPassword(hashed, "wrong-password-123"))
}

func TestVerifyPasswordReadsArgon2idFromOtherBackends(t *testing.T) {
	assert.True(t, verifyPassword(argon2idFixture, fixturePassword))
	assert.False(t, verifyPassword(argon2idFixture, "wrong-password-123"))
}

func TestVerifyPasswordRefusesMalformedOrOversizedArgon2id(t *testing.T) {
	for _, stored := range []string{
		"$argon2id$v=19$m=19456,t=2,p=1$ex1ORx/HRDr2Yt1mD9VhxA",
		"$argon2id$v=16$m=19456,t=2,p=1$ex1ORx/HRDr2Yt1mD9VhxA$lko0unEQFcYn4s8ZE9Ood2taUP5wapDFg2BjMG6wexc",
		"$argon2id$v=19$m=99999999,t=2,p=1$ex1ORx/HRDr2Yt1mD9VhxA$lko0unEQFcYn4s8ZE9Ood2taUP5wapDFg2BjMG6wexc",
		"$argon2id$v=19$m=19456,t=2,p=1$!!!$lko0unEQFcYn4s8ZE9Ood2taUP5wapDFg2BjMG6wexc",
		"plain-text",
	} {
		assert.False(t, verifyPassword(stored, fixturePassword), stored)
	}
}
