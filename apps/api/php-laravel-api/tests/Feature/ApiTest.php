<?php

namespace Tests\Feature;

use App\Models\Url;
use App\Providers\AppServiceProvider;
use Illuminate\Support\Facades\DB;
use PHPUnit\Framework\Attributes\DataProvider;
use Tests\TestCase;

/** The HTTP surface end to end: statuses, the envelope, ownership and headers. */
class ApiTest extends TestCase
{
    public function test_health_is_unwrapped_and_healthy(): void
    {
        $this->getJson('/api/health')
            ->assertOk()
            ->assertJsonPath('status', 'healthy')
            ->assertJsonPath('database.status', 'connected')
            ->assertJsonMissingPath('success');
    }

    public function test_detailed_health_adds_counters(): void
    {
        $this->getJson('/api/health/detailed')->assertOk()->assertJsonPath('stats.urls', 0);
    }

    public function test_registers_and_signs_in_without_leaking_the_hash(): void
    {
        $this->api('POST', '/auth/register', body: ['name' => 'Ada', 'email' => 'Ada@Example.com', 'password' => self::PASSWORD])
            ->assertCreated()
            ->assertJsonPath('data.user.email', 'ada@example.com')
            ->assertJsonMissingPath('data.user.password');

        $login = $this->api('POST', '/auth/login', body: ['email' => 'ada@example.com', 'password' => self::PASSWORD]);
        $login->assertOk();
        $this->assertStringNotContainsString('argon2', (string) $login->getContent());
    }

    public function test_refuses_a_duplicate_email(): void
    {
        $this->register('dup@example.com');
        $this->api('POST', '/auth/register', body: ['name' => 'X', 'email' => 'DUP@example.com', 'password' => self::PASSWORD])
            ->assertConflict()
            ->assertJsonPath('error.code', 'conflict');
    }

    public function test_reports_every_invalid_field(): void
    {
        $response = $this->api('POST', '/auth/register', body: ['name' => '', 'email' => 'x', 'password' => 5]);
        $response->assertUnprocessable();
        $this->assertEqualsCanonicalizing(['name', 'email', 'password'], array_column($response->json('error.details'), 'field'));
    }

    public function test_login_failures_share_one_message(): void
    {
        $this->register('known@example.com');
        $wrong = $this->api('POST', '/auth/login', body: ['email' => 'known@example.com', 'password' => 'nope']);
        $unknown = $this->api('POST', '/auth/login', body: ['email' => 'ghost@example.com', 'password' => self::PASSWORD]);
        $wrong->assertUnauthorized();
        $unknown->assertUnauthorized();
        $this->assertSame($wrong->json('error.message'), $unknown->json('error.message'));
    }

    public function test_urls_need_a_valid_token(): void
    {
        $this->api('GET', '/urls')->assertUnauthorized()->assertJsonPath('success', false);
        $this->api('GET', '/urls', 'forged.token.value')->assertUnauthorized();
        // Without Accept: application/json too: there is no login page to redirect to.
        $this->get('/api/urls')->assertUnauthorized();
    }

    public function test_creates_lists_updates_and_deletes_a_link(): void
    {
        $token = $this->register('owner@example.com');
        $link = $this->api('POST', '/urls', $token, ['original_url' => 'https://example.com', 'title' => 'Ex'])
            ->assertCreated()
            ->assertJsonPath('data.clicks', 0)
            ->json('data');
        $this->assertSame(6, strlen($link['short_code']));
        $this->assertSame("http://short.test/api/urls/go/{$link['short_code']}", $link['short_url']);

        $this->assertSame([$link['id']], array_column($this->api('GET', '/urls', $token)->json('data'), 'id'));

        $this->api('PUT', "/urls/{$link['id']}", $token, ['title' => 'New', 'short_code' => 'fresh1'])
            ->assertOk()
            ->assertJsonPath('data.title', 'New')
            ->assertJsonPath('data.short_code', 'fresh1')
            ->assertJsonPath('data.original_url', 'https://example.com');

        $this->api('DELETE', "/urls/{$link['id']}", $token)->assertOk();
        $this->api('GET', "/urls/{$link['id']}", $token)->assertNotFound();
    }

    public function test_update_needs_a_change(): void
    {
        $token = $this->register('noop@example.com');
        $id = $this->api('POST', '/urls', $token, ['original_url' => 'https://a.example'])->json('data.id');
        $this->call('PUT', "/api/urls/{$id}", server: [
            'HTTP_AUTHORIZATION' => "Bearer {$token}",
            'CONTENT_TYPE' => 'application/json',
            'HTTP_ACCEPT' => 'application/json',
        ], content: '{}')->assertUnprocessable();
    }

    public function test_another_users_link_is_not_found(): void
    {
        $alice = $this->register('alice@example.com');
        $bob = $this->register('bob@example.com');
        $id = $this->api('POST', '/urls', $alice, ['original_url' => 'https://a.example'])->json('data.id');

        $this->api('GET', "/urls/{$id}", $bob)->assertNotFound();
        $this->api('PUT', "/urls/{$id}", $bob, ['title' => 'Hijacked'])->assertNotFound();
        $this->api('DELETE', "/urls/{$id}", $bob)->assertNotFound();
        $this->api('GET', "/urls/{$id}", $alice)->assertOk()->assertJsonPath('data.title', null);
    }

    public function test_huge_ids_are_not_found(): void
    {
        $token = $this->register('big@example.com');
        $this->api('GET', '/urls/99999999999999999999', $token)->assertNotFound();
    }

    public function test_short_code_conflicts(): void
    {
        $token = $this->register('codes@example.com');
        $this->api('POST', '/urls', $token, ['original_url' => 'https://a.example', 'short_code' => 'mine'])->assertCreated();
        $this->api('POST', '/urls/shorten', body: ['original_url' => 'https://b.example', 'short_code' => 'mine'])->assertConflict();
    }

    #[DataProvider('unsafeUrls')]
    public function test_rejects_unsafe_urls(string $url): void
    {
        $token = $this->register('unsafe@example.com');
        $this->api('POST', '/urls', $token, ['original_url' => $url])->assertUnprocessable();
    }

    /** @return iterable<array{string}> */
    public static function unsafeUrls(): iterable
    {
        yield ['javascript:alert(1)'];
        yield ['not a url'];
        yield ['ftp://example.com/file'];
    }

    #[DataProvider('badBodies')]
    public function test_answers_400_for_a_body_that_is_not_a_json_object(string $body, string $contentType): void
    {
        $this->call('POST', '/api/urls/shorten', server: ['CONTENT_TYPE' => $contentType, 'HTTP_ACCEPT' => 'application/json'], content: $body)
            ->assertBadRequest()
            ->assertJsonPath('error.code', 'bad_request');
    }

    /** @return iterable<string, array{string, string}> */
    public static function badBodies(): iterable
    {
        yield 'truncated' => ['{"original_url":', 'application/json'];
        yield 'array' => ['["https://a.example"]', 'application/json'];
        yield 'form' => ['original_url=https://a.example', 'application/x-www-form-urlencoded'];
    }

    public function test_body_size_is_capped(): void
    {
        config(['refurl.max_body_bytes' => 1024]);
        $this->api('POST', '/urls/shorten', body: ['original_url' => 'https://a.example/'.str_repeat('a', 2048)])
            ->assertStatus(413)
            ->assertJsonPath('error.code', 'payload_too_large');
    }

    public function test_public_shortening_is_attributed_when_signed_in(): void
    {
        $this->api('POST', '/urls/shorten', body: ['original_url' => 'https://a.example'])->assertCreated();

        $token = $this->register('public@example.com');
        $id = $this->api('POST', '/urls/shorten', $token, ['original_url' => 'https://b.example'])->json('data.id');
        $this->assertSame([$id], array_column($this->api('GET', '/urls', $token)->json('data'), 'id'));

        $this->api('POST', '/urls/shorten', 'forged.token.value', ['original_url' => 'https://c.example'])->assertCreated();
    }

    public function test_redirect_counts_clicks_and_is_not_cached(): void
    {
        $id = $this->api('POST', '/urls/shorten', body: ['original_url' => 'https://example.com/x?y=1', 'short_code' => 'hop1'])->json('data.id');

        $response = $this->get('/api/urls/go/hop1');
        $response->assertStatus(302)->assertHeader('Location', 'https://example.com/x?y=1')->assertHeader('Referrer-Policy', 'no-referrer');
        $this->assertStringContainsString('no-store', (string) $response->headers->get('Cache-Control'));
        $this->assertSame(1, Url::query()->whereKey($id)->sole()->clicks);
    }

    public function test_redirect_refuses_unsafe_stored_urls(): void
    {
        DB::table('urls')->insert(['original_url' => 'javascript:alert(1)', 'short_code' => 'evil1']);
        $this->getJson('/api/urls/go/evil1')->assertBadRequest();
        $this->getJson('/api/urls/go/nope404')->assertNotFound();
        $this->getJson('/api/urls/go/a.b')->assertNotFound();
    }

    public function test_unknown_routes_and_methods_use_the_envelope_and_security_headers(): void
    {
        $this->get('/api/definitely-not-a-route')
            ->assertNotFound()
            ->assertJsonPath('success', false)
            ->assertHeader('X-Content-Type-Options', 'nosniff')
            ->assertHeader('X-Frame-Options', 'DENY')
            ->assertHeader('X-Request-ID');

        $this->deleteJson('/api/health')->assertStatus(405)->assertJsonPath('error.code', 'method_not_allowed');

        $this->getJson('/api/health', ['X-Request-ID' => 'abc-123'])->assertHeader('X-Request-ID', 'abc-123');
        $generated = $this->getJson('/api/health', ['X-Request-ID' => '<script>'.str_repeat('a', 200)])->headers->get('X-Request-ID');
        $this->assertMatchesRegularExpression('/^[a-f0-9]{32}$/', (string) $generated);
    }

    public function test_cors_allows_only_listed_origins(): void
    {
        $this->getJson('/api/health', ['Origin' => 'http://localhost:5173'])
            ->assertHeader('Access-Control-Allow-Origin', 'http://localhost:5173');
        $this->getJson('/api/health', ['Origin' => 'https://evil.example'])
            ->assertHeaderMissing('Access-Control-Allow-Origin');
    }

    public function test_auth_is_rate_limited(): void
    {
        config(['refurl.rate_limit.enabled' => true, 'refurl.rate_limit.auth_per_minute' => 2]);
        $provider = $this->app->getProvider(AppServiceProvider::class);
        $this->assertInstanceOf(AppServiceProvider::class, $provider);
        $provider->boot();

        $body = ['email' => 'x@example.com', 'password' => 'whatever-password'];
        $statuses = array_map(fn () => $this->api('POST', '/auth/login', body: $body)->status(), range(1, 3));
        $this->assertSame([401, 401, 429], $statuses);

        $this->api('POST', '/auth/login', body: $body)
            ->assertStatus(429)
            ->assertJsonPath('error.code', 'rate_limited')
            ->assertHeader('Retry-After');
    }
}
