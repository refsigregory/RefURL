<?php

namespace App\Rules;

/**
 * The input rules shared by every RefURL backend. Each returns null when the
 * value passes, or the message for `error.details`.
 */
final class Rules
{
    public const VARCHAR_MAX = 255;

    public const PASSWORD_MIN = 12;

    /** Argon2 reads the whole password, so an unbounded one burns CPU for free. */
    public const PASSWORD_MAX = 256;

    public const SHORT_CODE_MIN = 4;

    /** `urls.short_code` is varchar(10). */
    public const SHORT_CODE_MAX = 10;

    /** Codes the frontend and the API route to something else. */
    private const RESERVED_SHORT_CODES = [
        'admin', 'api', 'assets', 'auth', 'dashboard', 'docs', 'go', 'health',
        'login', 'logout', 'register', 'static', 'urls',
    ];

    public static function text(string $value, bool $required, int $max = self::VARCHAR_MAX): ?string
    {
        if ($required && $value === '') {
            return 'must not be empty';
        }
        if (mb_strlen($value) > $max) {
            return "must be at most {$max} characters long";
        }

        return preg_match('/[\x00-\x1F\x7F]/', $value) ? 'must not contain control characters' : null;
    }

    /**
     * One @, something either side, a dot in the domain, no whitespace.
     * Stricter grammars reject addresses that work; the only real proof of an
     * address is a delivered message.
     */
    public static function email(string $value): ?string
    {
        if ($value === '') {
            return 'must not be empty';
        }
        if (mb_strlen($value) > self::VARCHAR_MAX) {
            return 'must be at most '.self::VARCHAR_MAX.' characters long';
        }
        if (preg_match('/\s/u', $value)) {
            return 'must not contain whitespace';
        }
        $parts = explode('@', $value);
        if (count($parts) !== 2) {
            return 'must contain exactly one @';
        }
        [$local, $domain] = $parts;
        if ($local === '') {
            return 'must have a local part before the @';
        }
        if (strlen($domain) < 3 || ! str_contains($domain, '.') || str_starts_with($domain, '.') || str_ends_with($domain, '.')) {
            return 'must have a valid domain after the @';
        }

        return null;
    }

    /**
     * Length is the only rule worth enforcing: composition rules push people
     * towards predictable substitutions.
     */
    public static function password(string $value): ?string
    {
        $length = mb_strlen($value);

        return match (true) {
            $length < self::PASSWORD_MIN => 'must be at least '.self::PASSWORD_MIN.' characters long',
            $length > self::PASSWORD_MAX => 'must be at most '.self::PASSWORD_MAX.' characters long',
            default => null,
        };
    }

    /**
     * Only absolute http(s) URLs with a host and no credentials. A stored
     * `javascript:` or `data:` URL would turn every short link into a
     * cross-site scripting vector, and `file:` into a local file probe.
     */
    public static function redirectUrl(string $value, int $max): ?string
    {
        if ($value === '') {
            return 'must not be empty';
        }
        if (strlen($value) > $max) {
            return "must be at most {$max} characters long";
        }
        if (preg_match('/[\s\x00-\x1F\x7F]/u', $value)) {
            return 'must not contain whitespace or control characters';
        }

        $parts = parse_url($value);
        if ($parts === false || ! isset($parts['scheme'])) {
            return 'must be an absolute URL';
        }
        $scheme = strtolower($parts['scheme']);
        if ($scheme !== 'http' && $scheme !== 'https') {
            return "scheme '{$parts['scheme']}' is not allowed, use http or https";
        }
        if (! isset($parts['host']) || $parts['host'] === '' || ! str_starts_with(strtolower($value), $scheme.'://')) {
            return 'must include a host';
        }
        if (isset($parts['user']) || isset($parts['pass'])) {
            return 'must not embed credentials';
        }

        return null;
    }

    public static function shortCode(string $value): ?string
    {
        $length = strlen($value);
        if ($length < self::SHORT_CODE_MIN || $length > self::SHORT_CODE_MAX) {
            return 'must be between '.self::SHORT_CODE_MIN.' and '.self::SHORT_CODE_MAX.' characters long';
        }
        // Letters, digits, - and _. No . or /, so a code can never change the
        // shape of the path it is substituted into.
        if (! preg_match('/^[A-Za-z0-9_-]+$/', $value)) {
            return 'may only contain letters, digits, - and _';
        }

        return in_array(strtolower($value), self::RESERVED_SHORT_CODES, true) ? 'is reserved' : null;
    }
}
