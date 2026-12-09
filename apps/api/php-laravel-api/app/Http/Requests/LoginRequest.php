<?php

namespace App\Http\Requests;

use App\Rules\Rules;

class LoginRequest extends ApiRequest
{
    /** @return array<string, mixed> */
    public function rules(): array
    {
        return [
            'email' => ['required', 'string'],
            'password' => ['required', 'string'],
        ];
    }

    public function email(): string
    {
        return mb_strtolower($this->string('email')->toString());
    }

    /** Truncated to the policy's maximum, so a huge password cannot burn CPU. */
    public function password(): string
    {
        return mb_substr($this->string('password')->toString(), 0, Rules::PASSWORD_MAX);
    }
}
