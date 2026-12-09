<?php

namespace Tests\Unit;

use App\Services\TokenService;
use Firebase\JWT\JWT;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

class TokenServiceTest extends TestCase
{
    private const SECRET = 'ssssssssssssssssssssssssssssssssssssssss';

    private function tokens(string $secret = self::SECRET, string $issuer = 'refurl', string $audience = 'refurl-api', int $ttl = 60): TokenService
    {
        return new TokenService($secret, $issuer, $audience, $ttl);
    }

    public function test_round_trips_a_token(): void
    {
        $this->assertSame(42, $this->tokens()->verify($this->tokens()->issue(42)));
    }

    public function test_rejects_tokens_from_another_key_issuer_or_audience(): void
    {
        $verifier = $this->tokens();
        $this->assertNull($verifier->verify($this->tokens(secret: str_repeat('x', 40))->issue(1)));
        $this->assertNull($verifier->verify($this->tokens(issuer: 'someone')->issue(1)));
        $this->assertNull($verifier->verify($this->tokens(audience: 'another-api')->issue(1)));
        $this->assertNull($verifier->verify($this->tokens(ttl: -120)->issue(1)));
        $this->assertNull($verifier->verify('not-a-token'));
    }

    public function test_requires_every_claim(): void
    {
        $token = JWT::encode(['sub' => '1', 'exp' => time() + 60], self::SECRET, 'HS256');
        $this->assertNull($this->tokens()->verify($token));
    }

    public function test_refuses_alg_none_and_other_algorithms(): void
    {
        $claims = ['sub' => '1', 'iss' => 'refurl', 'aud' => 'refurl-api', 'iat' => time(), 'exp' => time() + 60, 'jti' => 'x'];
        $b64 = static fn (string $s): string => rtrim(strtr(base64_encode($s), '+/', '-_'), '=');
        $none = $b64('{"alg":"none","typ":"JWT"}').'.'.$b64(json_encode($claims, JSON_THROW_ON_ERROR)).'.';
        $this->assertNull($this->tokens()->verify($none));

        $hs512 = JWT::encode($claims, str_repeat('s', 64), 'HS512');
        $this->assertNull($this->tokens()->verify($hs512));
    }

    #[DataProvider('durations')]
    public function test_parses_durations(string $raw, int $seconds): void
    {
        $this->assertSame($seconds, TokenService::parseDuration($raw));
    }

    /** @return iterable<array{string, int}> */
    public static function durations(): iterable
    {
        yield ['45s', 45];
        yield ['30m', 1800];
        yield ['24h', 86400];
        yield ['7d', 604800];
        yield ['3600', 3600];
    }

    public function test_rejects_bad_durations(): void
    {
        foreach (['', 'soon', '-1h', '0'] as $raw) {
            try {
                TokenService::parseDuration($raw);
                $this->fail("{$raw} should be rejected");
            } catch (\InvalidArgumentException) {
                $this->addToAssertionCount(1);
            }
        }
    }
}
