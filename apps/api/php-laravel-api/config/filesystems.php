<?php

/*
 * The API stores no files. The local disk exists for the framework's own use
 * and is not served over HTTP.
 */

return [

    'default' => 'local',

    'disks' => [
        'local' => [
            'driver' => 'local',
            'root' => storage_path('app/private'),
            'serve' => false,
            'throw' => false,
        ],
    ],

];
