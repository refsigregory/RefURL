<?php

use Illuminate\Support\Str;

/*
 * The shared variable names (DB_NAME, DB_USER, DB_SSL_MODE, DATABASE_URL)
 * come first, so the repository's root .env works unchanged; Laravel's own
 * names (DB_DATABASE, DB_USERNAME, DB_URL) are honoured as fallbacks.
 *
 * The schema belongs to the Atlas migrations in database/ at the repository
 * root, so this application ships no migrations of its own.
 */

return [

    'default' => env('DB_CONNECTION', 'pgsql'),

    'connections' => [

        'pgsql' => [
            'driver' => 'pgsql',
            'url' => env('DATABASE_URL', env('DB_URL')),
            'host' => env('DB_HOST', 'localhost'),
            'port' => env('DB_PORT', '5432'),
            'database' => env('DB_NAME', env('DB_DATABASE', 'refurl')),
            'username' => env('DB_USER', env('DB_USERNAME', 'postgres')),
            'password' => env('DB_PASSWORD', 'password'),
            'charset' => 'utf8',
            'prefix' => '',
            'prefix_indexes' => true,
            'search_path' => 'public',
            'sslmode' => env('DB_SSL_MODE', env('DB_SSLMODE', 'disable')),
            'options' => [
                PDO::ATTR_TIMEOUT => (int) env('DB_ACQUIRE_TIMEOUT_SECONDS', 5),
                PDO::ATTR_EMULATE_PREPARES => false,
            ],
        ],

        // Used by the test suite, in memory.
        'sqlite' => [
            'driver' => 'sqlite',
            'database' => env('DB_DATABASE', ':memory:'),
            'prefix' => '',
            'foreign_key_constraints' => true,
        ],

    ],

    'migrations' => [
        'table' => 'migrations',
        'update_date_on_publish' => true,
    ],

    'redis' => [

        'client' => env('REDIS_CLIENT', 'phpredis'),

        'options' => [
            'cluster' => env('REDIS_CLUSTER', 'redis'),
            'prefix' => env('REDIS_PREFIX', Str::slug((string) env('APP_NAME', 'refurl')).'-'),
        ],

        'default' => [
            'url' => env('REDIS_URL'),
            'host' => env('REDIS_HOST', '127.0.0.1'),
            'username' => env('REDIS_USERNAME'),
            'password' => env('REDIS_PASSWORD'),
            'port' => env('REDIS_PORT', '6379'),
            'database' => env('REDIS_DB', '0'),
        ],

        'cache' => [
            'url' => env('REDIS_URL'),
            'host' => env('REDIS_HOST', '127.0.0.1'),
            'username' => env('REDIS_USERNAME'),
            'password' => env('REDIS_PASSWORD'),
            'port' => env('REDIS_PORT', '6379'),
            'database' => env('REDIS_CACHE_DB', '1'),
        ],

    ],

];
