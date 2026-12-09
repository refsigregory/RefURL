package services

import (
	"crypto/subtle"
	"encoding/base64"
	"errors"
	"fmt"
	"strings"

	"golang.org/x/crypto/argon2"
	"golang.org/x/crypto/bcrypt"
)

// This backend writes bcrypt hashes. The Rust, .NET, Flask and Laravel
// backends write Argon2id hashes into the same users table, so a login here
// also verifies those: a user can sign in through any backend.

// Bounds on the Argon2id parameters read from a stored hash. They are far
// above what any RefURL backend writes and stop a tampered row from making
// one login use gigabytes of memory or minutes of CPU.
const (
	argonMaxMemoryKiB = 256 * 1024
	argonMaxTime      = 10
	argonMaxThreads   = 16
)

var errUnsupportedHash = errors.New("unsupported password hash")

// hashPassword returns a bcrypt hash of password.
func hashPassword(password string) (string, error) {
	hashed, err := bcrypt.GenerateFromPassword([]byte(password), bcrypt.DefaultCost)
	if err != nil {
		return "", err
	}
	return string(hashed), nil
}

// verifyPassword reports whether password matches stored, which may be a
// bcrypt hash or an Argon2id hash in the PHC string format.
func verifyPassword(stored, password string) bool {
	if strings.HasPrefix(stored, "$argon2id$") {
		ok, err := verifyArgon2id(stored, password)
		return err == nil && ok
	}
	return bcrypt.CompareHashAndPassword([]byte(stored), []byte(password)) == nil
}

// verifyArgon2id checks password against
// $argon2id$v=19$m=<KiB>,t=<passes>,p=<lanes>$<salt>$<hash>, with the salt
// and hash in unpadded standard base64.
func verifyArgon2id(stored, password string) (bool, error) {
	parts := strings.Split(stored, "$")
	if len(parts) != 6 || parts[1] != "argon2id" {
		return false, errUnsupportedHash
	}

	var version int
	if _, err := fmt.Sscanf(parts[2], "v=%d", &version); err != nil || version != argon2.Version {
		return false, errUnsupportedHash
	}

	var memory, passes uint32
	var lanes uint8
	if _, err := fmt.Sscanf(parts[3], "m=%d,t=%d,p=%d", &memory, &passes, &lanes); err != nil {
		return false, errUnsupportedHash
	}
	if memory == 0 || memory > argonMaxMemoryKiB || passes == 0 || passes > argonMaxTime ||
		lanes == 0 || lanes > argonMaxThreads {
		return false, errUnsupportedHash
	}

	salt, err := base64.RawStdEncoding.DecodeString(parts[4])
	if err != nil {
		return false, errUnsupportedHash
	}
	want, err := base64.RawStdEncoding.DecodeString(parts[5])
	if err != nil || len(want) < 16 || len(want) > 64 {
		return false, errUnsupportedHash
	}

	got := argon2.IDKey([]byte(password), salt, passes, memory, lanes, uint32(len(want)))
	return subtle.ConstantTimeCompare(got, want) == 1, nil
}
