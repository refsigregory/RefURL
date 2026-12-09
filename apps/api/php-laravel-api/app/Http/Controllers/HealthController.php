<?php

namespace App\Http\Controllers;

use App\Services\HealthService;
use Illuminate\Http\JsonResponse;

/**
 * Health is unwrapped (no envelope) so probes can read it directly: 200 when
 * the database answers, 503 when it does not.
 */
class HealthController
{
    public function __construct(private readonly HealthService $health) {}

    public function show(): JsonResponse
    {
        return $this->respond(...$this->health->snapshot());
    }

    public function detailed(): JsonResponse
    {
        return $this->respond(...$this->health->detailed());
    }

    /** @param  array<string, mixed>  $body */
    private function respond(array $body, bool $healthy): JsonResponse
    {
        return response()->json($body, $healthy ? 200 : 503)->header('Cache-Control', 'no-store');
    }
}
