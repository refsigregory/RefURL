<?php

/*
 * Browsers may call the API only from the origins in CORS_ALLOWED_ORIGINS,
 * comma-separated. A wildcard is refused in production (AppServiceProvider).
 */

$origins = array_values(array_filter(array_map('trim', explode(',', (string) env('CORS_ALLOWED_ORIGINS')))));

return [

    'paths' => ['*'],

    'allowed_methods' => ['GET', 'POST', 'PUT', 'DELETE', 'OPTIONS'],

    'allowed_origins' => $origins ?: (env('APP_ENV') === 'production'
        ? ['https://url.ref.si']
        : ['http://localhost:3000', 'http://localhost:3001', 'http://localhost:5173']),

    'allowed_origins_patterns' => [],

    'allowed_headers' => ['Authorization', 'Content-Type', 'X-Request-ID'],

    'exposed_headers' => ['X-Request-ID'],

    'max_age' => 600,

    'supports_credentials' => false,

];
