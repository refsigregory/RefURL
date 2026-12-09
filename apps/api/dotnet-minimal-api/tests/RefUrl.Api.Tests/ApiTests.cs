using System.Net;
using System.Net.Http.Json;
using System.Text;
using RefUrl.Api.Data;

namespace RefUrl.Api.Tests;

/// <summary>The HTTP surface end to end: statuses, the envelope, ownership and headers.</summary>
public sealed class ApiTests : IAsyncLifetime
{
    private readonly ApiFactory _factory = new();
    private HttpClient _client = null!;

    public async ValueTask InitializeAsync() => _client = await _factory.StartAsync();

    public async ValueTask DisposeAsync()
    {
        _client.Dispose();
        await _factory.DisposeAsync();
    }

    [Fact]
    public async Task Health_is_unwrapped_and_healthy()
    {
        var response = await _client.GetAsync("/api/health");
        Assert.Equal(HttpStatusCode.OK, response.StatusCode);
        var body = await response.JsonAsync();
        Assert.Equal("healthy", body.GetProperty("status").GetString());
        Assert.Equal("connected", body.GetProperty("database").GetProperty("status").GetString());
        Assert.False(body.TryGetProperty("success", out _));
    }

    [Fact]
    public async Task Detailed_health_adds_counters()
    {
        var body = await (await _client.GetAsync("/api/health/detailed")).JsonAsync();
        Assert.Equal(0, body.GetProperty("stats").GetProperty("urls").GetInt64());
    }

    [Fact]
    public async Task Registers_and_signs_in_without_leaking_the_hash()
    {
        var created = await _client.PostAsJsonAsync("/api/auth/register",
            new { name = "Ada", email = "Ada@Example.com", password = ApiFactory.Password });
        Assert.Equal(HttpStatusCode.Created, created.StatusCode);
        var user = (await created.JsonAsync()).GetProperty("data").GetProperty("user");
        Assert.Equal("ada@example.com", user.GetProperty("email").GetString());
        Assert.False(user.TryGetProperty("password", out _));

        var login = await _client.PostAsJsonAsync("/api/auth/login", new { email = "ada@example.com", password = ApiFactory.Password });
        Assert.Equal(HttpStatusCode.OK, login.StatusCode);
        Assert.DoesNotContain("argon2", await login.Content.ReadAsStringAsync(), StringComparison.Ordinal);
    }

    [Fact]
    public async Task Refuses_a_duplicate_email()
    {
        await _client.RegisterAsync("dup@example.com");
        var response = await _client.PostAsJsonAsync("/api/auth/register",
            new { name = "X", email = "DUP@example.com", password = ApiFactory.Password });
        Assert.Equal(HttpStatusCode.Conflict, response.StatusCode);
        Assert.Equal("conflict", (await response.JsonAsync()).GetProperty("error").GetProperty("code").GetString());
    }

    [Fact]
    public async Task Reports_every_invalid_field()
    {
        var response = await _client.PostAsJsonAsync("/api/auth/register", new { name = "", email = "x" });
        Assert.Equal(HttpStatusCode.UnprocessableEntity, response.StatusCode);
        var fields = (await response.JsonAsync()).GetProperty("error").GetProperty("details")
            .EnumerateArray().Select(d => d.GetProperty("field").GetString()).ToHashSet();
        Assert.Equal(["name", "email", "password"], fields);
    }

    [Fact]
    public async Task Login_failures_share_one_message()
    {
        await _client.RegisterAsync("known@example.com");
        var wrong = await _client.PostAsJsonAsync("/api/auth/login", new { email = "known@example.com", password = "nope" });
        var unknown = await _client.PostAsJsonAsync("/api/auth/login", new { email = "ghost@example.com", password = ApiFactory.Password });
        Assert.Equal(HttpStatusCode.Unauthorized, wrong.StatusCode);
        Assert.Equal(HttpStatusCode.Unauthorized, unknown.StatusCode);
        Assert.Equal(
            (await wrong.JsonAsync()).GetProperty("error").GetProperty("message").GetString(),
            (await unknown.JsonAsync()).GetProperty("error").GetProperty("message").GetString());
    }

    [Fact]
    public async Task Urls_need_a_valid_token()
    {
        var missing = await _client.GetAsync("/api/urls");
        Assert.Equal(HttpStatusCode.Unauthorized, missing.StatusCode);
        Assert.False((await missing.JsonAsync()).GetProperty("success").GetBoolean());

        var forged = await _client.SendAsync(HttpMethod.Get, "/api/urls", token: "forged.token.value");
        Assert.Equal(HttpStatusCode.Unauthorized, forged.StatusCode);
    }

    [Fact]
    public async Task Creates_lists_updates_and_deletes_a_link()
    {
        var token = await _client.RegisterAsync("owner@example.com");
        var created = await _client.SendAsync(HttpMethod.Post, "/api/urls", token, new { original_url = "https://example.com", title = "Ex" });
        Assert.Equal(HttpStatusCode.Created, created.StatusCode);
        var link = (await created.JsonAsync()).GetProperty("data");
        var id = link.GetProperty("id").GetInt64();
        var code = link.GetProperty("short_code").GetString()!;
        Assert.Equal(6, code.Length);
        Assert.Equal($"http://short.test/api/urls/go/{code}", link.GetProperty("short_url").GetString());
        Assert.Equal(0, link.GetProperty("clicks").GetInt64());

        var listed = (await (await _client.SendAsync(HttpMethod.Get, "/api/urls", token)).JsonAsync()).GetProperty("data");
        Assert.Equal([id], listed.EnumerateArray().Select(u => u.GetProperty("id").GetInt64()));

        var updated = await _client.SendAsync(HttpMethod.Put, $"/api/urls/{id}", token, new { title = "New", short_code = "fresh1" });
        Assert.Equal(HttpStatusCode.OK, updated.StatusCode);
        var data = (await updated.JsonAsync()).GetProperty("data");
        Assert.Equal("New", data.GetProperty("title").GetString());
        Assert.Equal("fresh1", data.GetProperty("short_code").GetString());
        Assert.Equal("https://example.com", data.GetProperty("original_url").GetString());

        Assert.Equal(HttpStatusCode.OK, (await _client.SendAsync(HttpMethod.Delete, $"/api/urls/{id}", token)).StatusCode);
        Assert.Equal(HttpStatusCode.NotFound, (await _client.SendAsync(HttpMethod.Get, $"/api/urls/{id}", token)).StatusCode);
    }

    [Fact]
    public async Task Update_needs_a_change()
    {
        var token = await _client.RegisterAsync("noop@example.com");
        var id = (await (await _client.SendAsync(HttpMethod.Post, "/api/urls", token, new { original_url = "https://a.example" })).JsonAsync())
            .GetProperty("data").GetProperty("id").GetInt64();
        var response = await _client.SendAsync(HttpMethod.Put, $"/api/urls/{id}", token, new { });
        Assert.Equal(HttpStatusCode.UnprocessableEntity, response.StatusCode);
    }

    [Fact]
    public async Task Another_users_link_is_not_found()
    {
        var alice = await _client.RegisterAsync("alice@example.com");
        var bob = await _client.RegisterAsync("bob@example.com");
        var id = (await (await _client.SendAsync(HttpMethod.Post, "/api/urls", alice, new { original_url = "https://a.example" })).JsonAsync())
            .GetProperty("data").GetProperty("id").GetInt64();

        Assert.Equal(HttpStatusCode.NotFound, (await _client.SendAsync(HttpMethod.Get, $"/api/urls/{id}", bob)).StatusCode);
        Assert.Equal(HttpStatusCode.NotFound, (await _client.SendAsync(HttpMethod.Put, $"/api/urls/{id}", bob, new { title = "Hijacked" })).StatusCode);
        Assert.Equal(HttpStatusCode.NotFound, (await _client.SendAsync(HttpMethod.Delete, $"/api/urls/{id}", bob)).StatusCode);
        var mine = (await (await _client.SendAsync(HttpMethod.Get, $"/api/urls/{id}", alice)).JsonAsync()).GetProperty("data");
        Assert.Equal(System.Text.Json.JsonValueKind.Null, mine.GetProperty("title").ValueKind);
    }

    [Fact]
    public async Task Short_code_conflicts()
    {
        var token = await _client.RegisterAsync("codes@example.com");
        var first = await _client.SendAsync(HttpMethod.Post, "/api/urls", token, new { original_url = "https://a.example", short_code = "mine" });
        Assert.Equal(HttpStatusCode.Created, first.StatusCode);
        var again = await _client.PostAsJsonAsync("/api/urls/shorten", new { original_url = "https://b.example", short_code = "mine" });
        Assert.Equal(HttpStatusCode.Conflict, again.StatusCode);
    }

    [Theory]
    [InlineData("javascript:alert(1)")]
    [InlineData("not a url")]
    [InlineData("ftp://example.com/file")]
    public async Task Rejects_unsafe_urls(string unsafeUrl)
    {
        var token = await _client.RegisterAsync($"unsafe{unsafeUrl.Length}@example.com");
        var response = await _client.SendAsync(HttpMethod.Post, "/api/urls", token, new { original_url = unsafeUrl });
        Assert.Equal(HttpStatusCode.UnprocessableEntity, response.StatusCode);
    }

    [Theory]
    [InlineData("{\"original_url\":")]
    [InlineData("[\"https://a.example\"]")]
    [InlineData("{\"original_url\":5}")]
    public async Task Answers_400_for_a_body_that_is_not_the_expected_json(string body)
    {
        var response = await _client.PostAsync("/api/urls/shorten", new StringContent(body, Encoding.UTF8, "application/json"));
        Assert.Equal(HttpStatusCode.BadRequest, response.StatusCode);
        Assert.Equal("bad_request", (await response.JsonAsync()).GetProperty("error").GetProperty("code").GetString());
    }

    [Fact]
    public async Task Public_shortening_is_attributed_when_signed_in()
    {
        Assert.Equal(HttpStatusCode.Created,
            (await _client.PostAsJsonAsync("/api/urls/shorten", new { original_url = "https://a.example" })).StatusCode);

        var token = await _client.RegisterAsync("public@example.com");
        var signedIn = await _client.SendAsync(HttpMethod.Post, "/api/urls/shorten", token, new { original_url = "https://b.example" });
        var id = (await signedIn.JsonAsync()).GetProperty("data").GetProperty("id").GetInt64();
        var listed = (await (await _client.SendAsync(HttpMethod.Get, "/api/urls", token)).JsonAsync()).GetProperty("data");
        Assert.Equal([id], listed.EnumerateArray().Select(u => u.GetProperty("id").GetInt64()));

        var invalidToken = await _client.SendAsync(HttpMethod.Post, "/api/urls/shorten", "forged.token.value", new { original_url = "https://c.example" });
        Assert.Equal(HttpStatusCode.Created, invalidToken.StatusCode);
    }

    [Fact]
    public async Task Redirect_counts_clicks_and_is_not_cached()
    {
        var created = await _client.PostAsJsonAsync("/api/urls/shorten", new { original_url = "https://example.com/x?y=1", short_code = "hop1" });
        var id = (await created.JsonAsync()).GetProperty("data").GetProperty("id").GetInt64();

        var response = await _client.GetAsync("/api/urls/go/hop1");
        Assert.Equal(HttpStatusCode.Found, response.StatusCode);
        Assert.Equal("https://example.com/x?y=1", response.Headers.Location?.OriginalString);
        Assert.True(response.Headers.CacheControl?.NoStore);
        Assert.Equal("no-referrer", response.Headers.GetValues("Referrer-Policy").Single());
        Assert.Equal(1, await _factory.WithDbAsync(async db => (await db.Urls.FindAsync(id))!.Clicks));
    }

    [Fact]
    public async Task Redirect_refuses_unsafe_stored_urls()
    {
        await _factory.WithDbAsync(async db =>
        {
            db.Urls.Add(new Url { OriginalUrl = "javascript:alert(1)", ShortCode = "evil1" });
            return await db.SaveChangesAsync();
        });
        Assert.Equal(HttpStatusCode.BadRequest, (await _client.GetAsync("/api/urls/go/evil1")).StatusCode);
        Assert.Equal(HttpStatusCode.NotFound, (await _client.GetAsync("/api/urls/go/nope404")).StatusCode);
        Assert.Equal(HttpStatusCode.NotFound, (await _client.GetAsync("/api/urls/go/a.b")).StatusCode);
    }

    [Fact]
    public async Task Unknown_routes_and_methods_use_the_envelope_and_security_headers()
    {
        var missing = await _client.GetAsync("/api/definitely-not-a-route");
        Assert.Equal(HttpStatusCode.NotFound, missing.StatusCode);
        Assert.False((await missing.JsonAsync()).GetProperty("success").GetBoolean());
        Assert.Equal("nosniff", missing.Headers.GetValues("X-Content-Type-Options").Single());
        Assert.Equal("DENY", missing.Headers.GetValues("X-Frame-Options").Single());
        Assert.NotEmpty(missing.Headers.GetValues("X-Request-ID").Single());

        var wrongMethod = await _client.DeleteAsync("/api/health");
        Assert.Equal(HttpStatusCode.MethodNotAllowed, wrongMethod.StatusCode);
        Assert.Equal("method_not_allowed", (await wrongMethod.JsonAsync()).GetProperty("error").GetProperty("code").GetString());

        using var echo = new HttpRequestMessage(HttpMethod.Get, "/api/health");
        echo.Headers.Add("X-Request-ID", "abc-123");
        Assert.Equal("abc-123", (await _client.SendAsync(echo)).Headers.GetValues("X-Request-ID").Single());

        using var unsafeId = new HttpRequestMessage(HttpMethod.Get, "/api/health");
        unsafeId.Headers.TryAddWithoutValidation("X-Request-ID", "<script>" + new string('a', 200));
        Assert.Matches("^[a-f0-9]{32}$", (await _client.SendAsync(unsafeId)).Headers.GetValues("X-Request-ID").Single());
    }

    [Fact]
    public async Task Cors_allows_only_listed_origins()
    {
        using var allowed = new HttpRequestMessage(HttpMethod.Get, "/api/health");
        allowed.Headers.Add("Origin", "http://localhost:5173");
        Assert.Equal("http://localhost:5173",
            (await _client.SendAsync(allowed)).Headers.GetValues("Access-Control-Allow-Origin").Single());

        using var denied = new HttpRequestMessage(HttpMethod.Get, "/api/health");
        denied.Headers.Add("Origin", "https://evil.example");
        Assert.False((await _client.SendAsync(denied)).Headers.Contains("Access-Control-Allow-Origin"));
    }
}

public sealed class LimitsTests
{
    [Fact]
    public async Task Auth_is_rate_limited()
    {
        await using var factory = new ApiFactory(new Dictionary<string, string>
        {
            ["RATE_LIMIT_ENABLED"] = "true",
            ["RATE_LIMIT_AUTH_PER_MINUTE"] = "2",
        });
        using var client = await factory.StartAsync();
        var body = new { email = "x@example.com", password = "whatever-password" };
        var statuses = new List<HttpStatusCode>();
        for (var i = 0; i < 3; i++)
        {
            statuses.Add((await client.PostAsJsonAsync("/api/auth/login", body)).StatusCode);
        }
        Assert.Equal([HttpStatusCode.Unauthorized, HttpStatusCode.Unauthorized, HttpStatusCode.TooManyRequests], statuses);

        var limited = await client.PostAsJsonAsync("/api/auth/login", body);
        Assert.Equal("rate_limited", (await limited.JsonAsync()).GetProperty("error").GetProperty("code").GetString());
        Assert.True(limited.Headers.Contains("Retry-After"));
    }
}
