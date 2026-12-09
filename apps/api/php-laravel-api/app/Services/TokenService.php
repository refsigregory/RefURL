<?php

namespace App\Services;

use Firebase\JWT\JWT;
use Firebase\JWT\Key;
use Illuminate\Support\Str;
use Throwable;

/**
 * HS256 bearer tokens carrying `sub`, `iss`, `aud`, `iat`, `exp` and `jti`,
 * all of which are required and verified.
 */
final class TokenService
{
    private const ALGORITHM = 'HS256';

    public function __construct(
        private readonly string $secret,
        private readonly string $issuer,
        private readonly string $audience,
        private readonly int $ttlSeconds,
        private readonly int $leewaySeconds = 30,
    ) {}

    public function issue(int $userId): string
    {
        $now = time();

        return JWT::encode([
            'sub' => (string) $userId,
            'iss' => $this->issuer,
            'aud' => $this->audience,
            'iat' => $now,
            'exp' => $now + $this->ttlSeconds,
            'jti' => Str::uuid()->getHex()->toString(),
        ], $this->secret, self::ALGORITHM);
    }

    /** The user id the token was issued to, or null for any invalid token. */
    public function verify(string $token): ?int
    {
        JWT::$leeway = $this->leewaySeconds;
        try {
            // A Key pins the algorithm, which refuses alg=none and key confusion.
            $claims = (array) JWT::decode($token, new Key($this->secret, self::ALGORITHM));
        } catch (Throwable) {
            return null;
        }

        foreach (['sub', 'iss', 'aud', 'iat', 'exp', 'jti'] as $claim) {
            if (! isset($claims[$claim])) {
                return null;
            }
        }
        $audiences = (array) $claims['aud'];
        if ($claims['iss'] !== $this->issuer || ! in_array($this->audience, $audiences, true)) {
            return null;
        }

        $sub = $claims['sub'];
        if (! is_string($sub) || ! ctype_digit($sub) || strlen($sub) > 18 || (int) $sub < 1) {
            return null;
        }

        return (int) $sub;
    }

    /** Seconds from `3600`, `45s`, `30m`, `24h` or `7d`. */
    public static function parseDuration(string $raw): int
    {
        if (! preg_match('/^(\d+)\s*([smhd]?)$/', trim($raw), $match) || (int) $match[1] === 0) {
            throw new \InvalidArgumentException("JWT_EXPIRES_IN must look like 3600, 45s, 30m, 24h or 7d, got '{$raw}'");
        }

        return (int) $match[1] * ['' => 1, 's' => 1, 'm' => 60, 'h' => 3600, 'd' => 86400][$match[2]];
    }
}
