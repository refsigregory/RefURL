<?php

namespace App\Http\Middleware;

use App\Exceptions\ApiException;
use Closure;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

/**
 * Bodies are JSON objects or nothing. Laravel would otherwise read malformed
 * JSON as an empty body and answer with confusing "is required" errors; this
 * answers 400 for what cannot be parsed, and 413 past MAX_BODY_BYTES.
 */
class EnsureJsonBody
{
    public function handle(Request $request, Closure $next): Response
    {
        if (! in_array($request->getMethod(), ['POST', 'PUT', 'PATCH'], true)) {
            return $next($request);
        }

        $max = (int) config('refurl.max_body_bytes');
        $declared = (int) $request->headers->get('Content-Length', '0');
        $content = $request->getContent();
        if ($declared > $max || strlen($content) > $max) {
            throw new ApiException(413, 'payload_too_large', 'Request body is too large');
        }

        if (! $request->isJson()) {
            throw ApiException::badRequest('Content-Type must be application/json');
        }

        try {
            $decoded = json_decode($content, false, 32, JSON_THROW_ON_ERROR);
        } catch (\JsonException) {
            throw ApiException::badRequest('Request body must be valid JSON');
        }
        if (! $decoded instanceof \stdClass) {
            throw ApiException::badRequest('Request body must be a JSON object');
        }

        return $next($request);
    }
}
