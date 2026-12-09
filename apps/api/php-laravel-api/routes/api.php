<?php

use App\Http\Controllers\AuthController;
use App\Http\Controllers\HealthController;
use App\Http\Controllers\UrlController;
use Illuminate\Support\Facades\Route;

/*
 * Mounted under API_PREFIX (/api by default) by bootstrap/app.php.
 * shared/contract/openapi.yaml is the source of truth for every route here.
 */

Route::withoutMiddleware('throttle:api')->group(function (): void {
    Route::get('/health', [HealthController::class, 'show']);
});
Route::get('/health/detailed', [HealthController::class, 'detailed']);

// The surface worth guessing against gets a tighter budget.
Route::prefix('auth')->middleware('throttle:auth')->group(function (): void {
    Route::post('/register', [AuthController::class, 'register']);
    Route::post('/login', [AuthController::class, 'login']);
});

Route::prefix('urls')->group(function (): void {
    Route::post('/shorten', [UrlController::class, 'shorten']);
    Route::get('/go/{shortCode}', [UrlController::class, 'follow']);

    Route::middleware('auth:api')->group(function (): void {
        Route::post('/', [UrlController::class, 'store']);
        Route::get('/', [UrlController::class, 'index']);
        Route::get('/{id}', [UrlController::class, 'show'])->whereNumber('id');
        Route::put('/{id}', [UrlController::class, 'update'])->whereNumber('id');
        Route::delete('/{id}', [UrlController::class, 'destroy'])->whereNumber('id');
    });
});
