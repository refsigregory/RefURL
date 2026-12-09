<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;

/**
 * The `configs` table: read-only settings seeded for display.
 *
 * @property string $CONFIG_NAME
 * @property string $CONFIG_VALUE
 */
class AppConfig extends Model
{
    public $timestamps = false;

    protected $table = 'configs';
}
