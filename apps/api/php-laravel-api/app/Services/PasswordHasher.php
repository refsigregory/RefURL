<?php

namespace App\Services;

use Illuminate\Contracts\Hashing\Hasher;

/**
 * New passwords are hashed with Argon2id (config/hashing.php), the format the
 * Rust, Flask and .NET backends write. bcrypt hashes written by the Go,
 * Express and Java backends are verified too and left as they are, so an
 * account keeps working on every backend that shares the database.
 */
final class PasswordHasher
{
    private ?string $decoy = null;

    public function __construct(private readonly Hasher $hasher) {}

    public function hash(string $password): string
    {
        return $this->hasher->make($password);
    }

    /**
     * True when $password matches. A missing hash is checked against a decoy,
     * so a failed sign-in costs the same either way and timing does not reveal
     * who is registered. Malformed stored values, such as the seed's
     * placeholder, never match and never throw.
     */
    public function verify(?string $storedHash, string $password): bool
    {
        if ($storedHash === null) {
            password_verify($password, $this->decoy ??= $this->hasher->make(bin2hex(random_bytes(16))));

            return false;
        }

        if (self::isBcrypt($storedHash)) {
            // bcrypt reads only the first 72 bytes; anything longer never matches.
            return strlen($password) <= 72 && password_verify($password, $storedHash);
        }

        if (! str_starts_with($storedHash, '$argon2id$')) {
            return false;
        }

        return password_verify($password, $storedHash);
    }

    /** True for an Argon2id hash made with other parameters. bcrypt is kept. */
    public function needsRehash(string $storedHash): bool
    {
        return ! self::isBcrypt($storedHash) && $this->hasher->needsRehash($storedHash);
    }

    private static function isBcrypt(string $hash): bool
    {
        return str_starts_with($hash, '$2a$') || str_starts_with($hash, '$2b$') || str_starts_with($hash, '$2y$');
    }
}
