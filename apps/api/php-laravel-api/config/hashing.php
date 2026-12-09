<?php

/*
 * Argon2id at the OWASP baseline: 19 MiB, two passes, one lane; the format
 * the Rust, Flask and .NET backends write. bcrypt hashes written by the Go,
 * Express and Java backends are still verified (see App\Services\PasswordHasher).
 */

return [

    'driver' => 'argon2id',

    'bcrypt' => [
        'rounds' => 12,
        'verify' => true,
        'limit' => null,
    ],

    'argon' => [
        'memory' => 19456,
        'threads' => 1,
        'time' => 2,
        'verify' => true,
    ],

    'rehash_on_login' => false,

];
