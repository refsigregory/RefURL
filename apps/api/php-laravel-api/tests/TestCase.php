<?php

namespace Tests;

use Illuminate\Database\Schema\Blueprint;
use Illuminate\Foundation\Testing\TestCase as BaseTestCase;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Response;
use Illuminate\Support\Facades\Schema;
use Illuminate\Testing\TestResponse;

/**
 * Feature tests run the real application over an in-memory SQLite database.
 * The schema mirrors the shared Atlas schema (database/ at the repository
 * root), which this application never migrates itself; the conformance suite
 * in tests/conformance covers the same contract against Postgres.
 */
abstract class TestCase extends BaseTestCase
{
    public const PASSWORD = 'Corr3ct-Horse-Battery!';

    protected function setUp(): void
    {
        parent::setUp();

        Schema::create('users', function (Blueprint $table): void {
            $table->id();
            $table->string('email')->unique('idx_email');
            $table->string('password');
            $table->string('name');
            $table->timestamp('created_at')->useCurrent();
            $table->timestamp('updated_at')->useCurrent();
        });
        Schema::create('urls', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('owner')->nullable()->constrained('users')->nullOnDelete();
            $table->text('original_url');
            $table->string('short_code', 10)->unique('idx_short_code');
            $table->string('title')->nullable();
            $table->bigInteger('clicks')->default(0);
            $table->timestamp('created_at')->useCurrent();
            $table->timestamp('clicks_at')->useCurrent();
        });
        Schema::create('configs', function (Blueprint $table): void {
            $table->id();
            $table->string('CONFIG_NAME')->unique('idx_config_name');
            $table->string('CONFIG_VALUE');
        });
    }

    /**
     * Each request starts with no resolved user, as a real one does. Without
     * this the guard would remember the previous request's user.
     *
     * @param  array<string, mixed>  $parameters
     * @param  array<string, string>  $cookies
     * @param  array<string, mixed>  $files
     * @param  array<string, mixed>  $server
     * @return TestResponse<Response>
     */
    public function call($method, $uri, $parameters = [], $cookies = [], $files = [], $server = [], $content = null)
    {
        $this->app['auth']->forgetGuards();

        return parent::call($method, $uri, $parameters, $cookies, $files, $server, $content);
    }

    /** Registers an account and returns its bearer token. */
    protected function register(string $email, string $name = 'Test User'): string
    {
        $response = $this->postJson('/api/auth/register', ['name' => $name, 'email' => $email, 'password' => self::PASSWORD]);
        $response->assertCreated();

        return $response->json('data.token');
    }

    /**
     * @param  array<string, mixed>  $body
     * @return TestResponse<JsonResponse>
     */
    protected function api(string $method, string $uri, ?string $token = null, array $body = []): TestResponse
    {
        $headers = $token === null ? [] : ['Authorization' => "Bearer {$token}"];

        return $this->json($method, "/api{$uri}", $body, $headers);
    }
}
