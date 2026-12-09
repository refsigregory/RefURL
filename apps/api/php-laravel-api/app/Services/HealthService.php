<?php

namespace App\Services;

use App\Models\AppConfig;
use App\Models\Url;
use App\Models\User;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Log;
use Throwable;

/** Liveness, readiness and a few counters for operators. */
final class HealthService
{
    /** @return array{0: array<string, mixed>, 1: bool} */
    public function snapshot(): array
    {
        $started = hrtime(true);
        try {
            DB::select('SELECT 1');
            $connected = true;
        } catch (Throwable $e) {
            Log::error('database health check failed', ['exception' => $e->getMessage()]);
            $connected = false;
        }

        return [[
            'status' => $connected ? 'healthy' : 'unhealthy',
            'timestamp' => now()->utc()->toIso8601ZuluString('millisecond'),
            'database' => [
                'status' => $connected ? 'connected' : 'disconnected',
                'latency_ms' => $connected ? round((hrtime(true) - $started) / 1e6, 2) : 0,
            ],
        ], $connected];
    }

    /** @return array{0: array<string, mixed>, 1: bool} */
    public function detailed(): array
    {
        [$body, $healthy] = $this->snapshot();
        $body['version'] = '1.0.0';
        $body['environment'] = app()->environment();
        if ($healthy) {
            $body['stats'] = [
                'users' => User::query()->count(),
                'urls' => Url::query()->count(),
                'clicks' => (int) Url::query()->sum('clicks'),
            ];
            $body['configs'] = AppConfig::query()->pluck('CONFIG_VALUE', 'CONFIG_NAME');
        }

        return [$body, $healthy];
    }
}
