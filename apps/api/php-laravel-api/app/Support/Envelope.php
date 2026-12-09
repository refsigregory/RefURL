<?php

namespace App\Support;

use Illuminate\Http\JsonResponse;

/** The shared response envelope. */
final class Envelope
{
    public static function success(mixed $data = null, ?string $message = null, int $status = 200): JsonResponse
    {
        $body = ['success' => true];
        if ($message !== null) {
            $body['message'] = $message;
        }
        if ($data !== null) {
            $body['data'] = $data;
        }

        return new JsonResponse($body, $status);
    }

    /**
     * @param  list<array{field: string, message: string}>|null  $details
     */
    public static function error(int $status, string $message, string $code, ?array $details = null): JsonResponse
    {
        $error = ['message' => $message, 'code' => $code];
        if ($details) {
            $error['details'] = $details;
        }

        return new JsonResponse(['success' => false, 'message' => $message, 'error' => $error], $status);
    }

    public static function codeFor(int $status): string
    {
        return match ($status) {
            400 => 'bad_request',
            401 => 'unauthorized',
            403 => 'forbidden',
            404 => 'not_found',
            405 => 'method_not_allowed',
            409 => 'conflict',
            413 => 'payload_too_large',
            415 => 'unsupported_media_type',
            422 => 'validation_error',
            429 => 'rate_limited',
            503 => 'service_unavailable',
            default => $status >= 500 ? 'internal_error' : 'http_error',
        };
    }

    public static function messageFor(int $status): string
    {
        return match ($status) {
            401 => 'Authentication required',
            403 => 'Forbidden',
            404 => 'Route not found',
            405 => 'Method not allowed',
            413 => 'Request body is too large',
            429 => 'Too many requests, slow down',
            503 => 'Service unavailable',
            default => $status >= 500 ? 'Internal server error' : 'Bad request',
        };
    }
}
