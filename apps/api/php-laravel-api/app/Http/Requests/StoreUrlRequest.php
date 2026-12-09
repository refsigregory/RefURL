<?php

namespace App\Http\Requests;

use App\Rules\Rules;

class StoreUrlRequest extends ApiRequest
{
    /** @return array<string, mixed> */
    public function rules(): array
    {
        $max = self::maxUrlLength();

        return [
            'original_url' => ['required', 'string', self::check(static fn (string $v): ?string => Rules::redirectUrl($v, $max))],
            'title' => ['nullable', 'string', self::title()],
            'short_code' => ['nullable', 'string', self::check(Rules::shortCode(...))],
        ];
    }

    /** @return array{original_url: string, title?: string|null, short_code?: string|null} */
    public function link(): array
    {
        /** @var array{original_url: string, title?: string|null, short_code?: string|null} */
        return $this->validated();
    }
}
