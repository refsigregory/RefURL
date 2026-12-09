<?php

/*
 * RefURL's own settings, read from the environment variable names every
 * RefURL backend shares. AppServiceProvider refuses to boot a production
 * process that still relies on a development secret.
 */

return [

    'api_prefix' => trim((string) env('API_PREFIX', '/api'), '/'),

    // Used to build the absolute short link in responses.
    'public_base_url' => rtrim((string) env('PUBLIC_BASE_URL', 'http://localhost:'.env('PORT', env('APP_PORT', 8080))), '/'),

    'jwt' => [
        'secret' => env('JWT_SECRET'),
        'ttl' => env('JWT_EXPIRES_IN', '24h'),
        'issuer' => env('JWT_ISSUER', 'refurl'),
        'audience' => env('JWT_AUDIENCE', 'refurl-api'),
        'leeway' => 30,
    ],

    'rate_limit' => [
        'enabled' => filter_var(env('RATE_LIMIT_ENABLED', true), FILTER_VALIDATE_BOOL),
        'per_minute' => (int) env('RATE_LIMIT_PER_MINUTE', 120),
        'auth_per_minute' => (int) env('RATE_LIMIT_AUTH_PER_MINUTE', 10),
    ],

    // Only behind a proxy that overwrites X-Forwarded-For.
    'trust_proxy' => filter_var(env('TRUST_PROXY', false), FILTER_VALIDATE_BOOL),

    'max_body_bytes' => (int) env('MAX_BODY_BYTES', 64 * 1024),
    'short_code_length' => (int) env('SHORT_CODE_LENGTH', 6),
    'max_url_length' => (int) env('MAX_URL_LENGTH', 2048),
    'db_statement_timeout_seconds' => (int) env('DB_STATEMENT_TIMEOUT_SECONDS', 10),

];
