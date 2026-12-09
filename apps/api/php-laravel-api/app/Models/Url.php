<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Support\Carbon;

/**
 * A row of `urls` in the shared schema. The table has `created_at` and
 * `clicks_at` but no `updated_at`.
 *
 * @property int $id
 * @property int|null $owner
 * @property string $original_url
 * @property string $short_code
 * @property string|null $title
 * @property int $clicks
 * @property Carbon $created_at
 * @property Carbon $clicks_at
 */
class Url extends Model
{
    public const UPDATED_AT = null;

    protected $table = 'urls';

    protected $fillable = ['owner', 'original_url', 'short_code', 'title'];

    protected $attributes = ['clicks' => 0];

    protected function casts(): array
    {
        return [
            'id' => 'integer',
            'owner' => 'integer',
            'clicks' => 'integer',
            'created_at' => 'datetime',
            'clicks_at' => 'datetime',
        ];
    }

    /**
     * Scopes a query to one owner. Every owner-facing query goes through it,
     * so a link that belongs to someone else is indistinguishable from one
     * that does not exist.
     *
     * @param  Builder<Url>  $query
     */
    public function scopeOwnedBy(Builder $query, int $owner): void
    {
        $query->where('owner', $owner);
    }
}
