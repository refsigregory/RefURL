<?php

namespace App\Providers;

use App\Models\User;
use App\Services\TokenService;
use App\Services\UrlService;
use Illuminate\Cache\RateLimiting\Limit;
use Illuminate\Database\Events\ConnectionEstablished;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Auth;
use Illuminate\Support\Facades\Event;
use Illuminate\Support\Facades\RateLimiter;
use Illuminate\Support\ServiceProvider;
use RuntimeException;

class AppServiceProvider extends ServiceProvider
{
    /** Refused outside development and test. */
    private const DEV_JWT_SECRET = 'development-only-insecure-secret-change-me';

    /** HS256 keys below 32 bytes weaken the MAC; php-jwt refuses them too. */
    private const MIN_SECRET_BYTES = 32;

    public function register(): void
    {
        $this->app->singleton(TokenService::class, function (): TokenService {
            $jwt = config('refurl.jwt');

            return new TokenService(
                secret: $this->jwtSecret($jwt['secret']),
                issuer: $jwt['issuer'],
                audience: $jwt['audience'],
                ttlSeconds: TokenService::parseDuration((string) $jwt['ttl']),
                leewaySeconds: (int) $jwt['leeway'],
            );
        });

        $this->app->singleton(UrlService::class, fn (): UrlService => new UrlService(
            shortCodeLength: $this->shortCodeLength(),
            maxUrlLength: (int) config('refurl.max_url_length'),
        ));
    }

    public function boot(): void
    {
        $this->guardProduction();

        // Stateless bearer authentication: the user behind a valid token, or
        // nobody. Loading the user means a deleted account's tokens stop working.
        Auth::viaRequest('jwt', function (Request $request): ?User {
            $token = $request->bearerToken();
            $userId = $token === null ? null : $this->app->make(TokenService::class)->verify($token);

            return $userId === null ? null : User::query()->find($userId);
        });

        $this->configureRateLimiting();
        $this->configureDatabase();
    }

    /** A production process refuses to start on development settings. */
    private function guardProduction(): void
    {
        if (! $this->app->environment('production')) {
            return;
        }
        $secret = config('refurl.jwt.secret');
        if (! is_string($secret) || strlen($secret) < self::MIN_SECRET_BYTES) {
            throw new RuntimeException('JWT_SECRET is required in production, at least '.self::MIN_SECRET_BYTES.' bytes');
        }
        if (in_array('*', config('cors.allowed_origins'), true)) {
            throw new RuntimeException('CORS_ALLOWED_ORIGINS must not be a wildcard in production');
        }
        if (config('app.debug')) {
            throw new RuntimeException('APP_DEBUG must be off in production');
        }
    }

    private function jwtSecret(?string $secret): string
    {
        if ($secret === null || $secret === '') {
            return self::DEV_JWT_SECRET;
        }
        if (strlen($secret) < self::MIN_SECRET_BYTES) {
            throw new RuntimeException('JWT_SECRET must be at least '.self::MIN_SECRET_BYTES.' bytes');
        }

        return $secret;
    }

    private function shortCodeLength(): int
    {
        $length = (int) config('refurl.short_code_length');
        if ($length < 4 || $length > 10) {
            throw new RuntimeException('SHORT_CODE_LENGTH must be between 4 and 10');
        }

        return $length;
    }

    /**
     * Keyed on the client address. Behind a proxy, TrustProxies (TRUST_PROXY)
     * makes that the forwarded address; otherwise X-Forwarded-For is ignored,
     * so a client cannot spoof it to dodge the limit.
     */
    private function configureRateLimiting(): void
    {
        $limits = config('refurl.rate_limit');
        $limit = static fn (int $perMinute, Request $request): Limit => $limits['enabled']
            ? Limit::perMinute($perMinute)->by($request->ip() ?? 'unknown')
            : Limit::none();

        RateLimiter::for('api', fn (Request $request) => $limit((int) $limits['per_minute'], $request));
        RateLimiter::for('auth', fn (Request $request) => $limit((int) $limits['auth_per_minute'], $request));
    }

    /** One slow query cannot hold a pooled connection indefinitely. */
    private function configureDatabase(): void
    {
        $timeoutMs = (int) config('refurl.db_statement_timeout_seconds') * 1000;
        Event::listen(ConnectionEstablished::class, static function (ConnectionEstablished $event) use ($timeoutMs): void {
            if ($timeoutMs > 0 && $event->connection->getDriverName() === 'pgsql') {
                $event->connection->statement('SET statement_timeout = '.$timeoutMs);
            }
        });
    }
}
