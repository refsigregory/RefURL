<?php

use App\Models\User;

return [

    'defaults' => [
        'guard' => 'api',
        'passwords' => 'users',
    ],

    // Stateless bearer tokens, resolved by the 'jwt' request guard that
    // AppServiceProvider registers. There are no sessions.
    'guards' => [
        'api' => [
            'driver' => 'jwt',
            'provider' => 'users',
        ],
    ],

    'providers' => [
        'users' => [
            'driver' => 'eloquent',
            'model' => User::class,
        ],
    ],

];
