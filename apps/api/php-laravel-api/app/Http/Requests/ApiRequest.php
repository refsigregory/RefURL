<?php

namespace App\Http\Requests;

use App\Exceptions\ApiException;
use App\Rules\Rules;
use Closure;
use Illuminate\Contracts\Validation\Validator;
use Illuminate\Foundation\Http\FormRequest;

/**
 * Base for request bodies. Rules are checked field by field and every failure
 * is reported, so a client can fix them all in one round trip. Strings are
 * trimmed by the global TrimStrings middleware, except passwords.
 */
abstract class ApiRequest extends FormRequest
{
    public function authorize(): bool
    {
        // Who may act on what is decided in the services, by owner-scoped queries.
        return true;
    }

    /**
     * Adapts one of the shared Rules checks into a Laravel rule closure.
     *
     * @param  callable(string): ?string  $check
     */
    protected static function check(callable $check): Closure
    {
        return static function (string $attribute, mixed $value, Closure $fail) use ($check): void {
            if (is_string($value) && ($message = $check($value)) !== null) {
                $fail($message);
            }
        };
    }

    protected static function maxUrlLength(): int
    {
        return (int) config('refurl.max_url_length');
    }

    /** @return array<string, string> */
    public function messages(): array
    {
        return [
            'required' => 'is required',
            'string' => 'must be a string',
            'present_with' => 'is required',
            'required_without_all' => 'must change at least one of original_url, short_code or title',
        ];
    }

    protected function failedValidation(Validator $validator): never
    {
        $details = [];
        foreach ($validator->errors()->messages() as $field => $messages) {
            foreach ($messages as $message) {
                $details[] = ['field' => $field, 'message' => $message];
            }
        }

        throw new ApiException(422, 'validation_error', 'request body is invalid', $details);
    }

    /** Shared text rule for titles. */
    protected static function title(): Closure
    {
        return self::check(static fn (string $v): ?string => Rules::text($v, required: false));
    }
}
