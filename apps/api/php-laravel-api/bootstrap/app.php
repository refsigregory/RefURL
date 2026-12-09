<?php

use App\Exceptions\ApiException;
use App\Http\Middleware\EnsureJsonBody;
use App\Http\Middleware\SecurityHeaders;
use App\Support\Envelope;
use Illuminate\Auth\AuthenticationException;
use Illuminate\Foundation\Application;
use Illuminate\Foundation\Configuration\Exceptions;
use Illuminate\Foundation\Configuration\Middleware;
use Illuminate\Http\Exceptions\PostTooLargeException;
use Illuminate\Http\Exceptions\ThrottleRequestsException;
use Illuminate\Http\Request;
use Illuminate\Validation\ValidationException;
use Symfony\Component\HttpKernel\Exception\HttpExceptionInterface;

return Application::configure(basePath: dirname(__DIR__))
    ->withRouting(
        api: __DIR__.'/../routes/api.php',
        apiPrefix: trim((string) env('API_PREFIX', '/api'), '/'),
    )
    ->withMiddleware(function (Middleware $middleware): void {
        // Outermost, so error responses carry the headers too.
        $middleware->prepend(SecurityHeaders::class);
        $middleware->api(prepend: [EnsureJsonBody::class]);
        $middleware->throttleApi('api');
        // An API has no login page to send a guest to: answer 401 instead.
        $middleware->redirectGuestsTo(fn () => null);
        $middleware->trustProxies(at: filter_var(env('TRUST_PROXY', false), FILTER_VALIDATE_BOOL) ? '*' : []);
    })
    ->withExceptions(function (Exceptions $exceptions): void {
        // Every failure leaves in the shared error envelope. Unexpected ones
        // are logged with their trace and answered with a generic message, so
        // internals never reach a client, whatever APP_DEBUG says.
        $exceptions->dontReport([ApiException::class]);
        $exceptions->shouldRenderJsonWhen(fn () => true);

        $exceptions->render(function (Throwable $e, Request $request) {
            return match (true) {
                $e instanceof ApiException => Envelope::error($e->status, $e->getMessage(), $e->errorCode, $e->details),
                $e instanceof AuthenticationException => Envelope::error(401, 'Authentication required', 'unauthorized')
                    ->header('WWW-Authenticate', 'Bearer'),
                $e instanceof ValidationException => Envelope::error(422, 'request body is invalid', 'validation_error'),
                $e instanceof ThrottleRequestsException => Envelope::error(429, Envelope::messageFor(429), 'rate_limited')
                    ->withHeaders($e->getHeaders()),
                $e instanceof PostTooLargeException => Envelope::error(413, Envelope::messageFor(413), 'payload_too_large'),
                $e instanceof HttpExceptionInterface => Envelope::error(
                    $e->getStatusCode(),
                    Envelope::messageFor($e->getStatusCode()),
                    Envelope::codeFor($e->getStatusCode()),
                )->withHeaders($e->getHeaders()),
                default => Envelope::error(500, 'Internal server error', 'internal_error'),
            };
        });
    })->create();
