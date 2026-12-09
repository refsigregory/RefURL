<?php

namespace App\Http\Requests;

use App\Rules\Rules;

class UpdateUrlRequest extends ApiRequest
{
    /** @return array<string, mixed> */
    public function rules(): array
    {
        $max = self::maxUrlLength();

        return [
            'original_url' => ['sometimes', 'required', 'string', self::check(static fn (string $v): ?string => Rules::redirectUrl($v, $max))],
            'title' => ['sometimes', 'nullable', 'string', self::title()],
            'short_code' => ['sometimes', 'required', 'string', self::check(Rules::shortCode(...))],
            'body' => ['required_without_all:original_url,title,short_code'],
        ];
    }

    /** @return array{original_url?: string, title?: string|null, short_code?: string} */
    public function changes(): array
    {
        /** @var array{original_url?: string, title?: string|null, short_code?: string} */
        return $this->safe()->only(['original_url', 'title', 'short_code']);
    }
}
