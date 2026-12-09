<?php

namespace App\Http\Requests;

use App\Rules\Rules;

class RegisterRequest extends ApiRequest
{
    /** @return array<string, mixed> */
    public function rules(): array
    {
        return [
            'name' => ['required', 'string', self::check(static fn (string $v): ?string => Rules::text($v, required: true))],
            'email' => ['required', 'string', self::check(Rules::email(...))],
            'password' => ['required', 'string', self::check(Rules::password(...))],
        ];
    }

    /** Stored lowercased, so one mailbox cannot hold two accounts. */
    public function email(): string
    {
        return mb_strtolower($this->string('email')->toString());
    }
}
