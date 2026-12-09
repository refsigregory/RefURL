<?php

namespace App\Http\Resources;

use App\Models\Url;
use Illuminate\Http\Request;
use Illuminate\Http\Resources\Json\JsonResource;

/** @mixin Url */
class UrlResource extends JsonResource
{
    /** @return array<string, mixed> */
    public function toArray(Request $request): array
    {
        $base = config('refurl.public_base_url');
        $prefix = config('refurl.api_prefix');

        return [
            'id' => $this->id,
            'original_url' => $this->original_url,
            'short_code' => $this->short_code,
            // Absolute, so a client does not have to know how the redirect route is spelled.
            'short_url' => $base.($prefix === '' ? '' : '/'.$prefix).'/urls/go/'.$this->short_code,
            'title' => $this->title,
            'clicks' => $this->clicks,
            'created_at' => $this->created_at->toIso8601String(),
            'clicks_at' => $this->clicks_at->toIso8601String(),
        ];
    }
}
