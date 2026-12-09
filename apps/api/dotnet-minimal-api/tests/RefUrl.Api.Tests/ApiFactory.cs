using System.Net.Http.Headers;
using System.Net.Http.Json;
using System.Text.Json;
using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.Mvc.Testing;
using Microsoft.Data.Sqlite;
using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.DependencyInjection;
using RefUrl.Api.Data;

namespace RefUrl.Api.Tests;

/// <summary>
/// The real application, middleware and services over an in-memory SQLite
/// database, so the whole HTTP surface runs without a server. The conformance
/// suite in tests/conformance covers the same contract against Postgres.
/// </summary>
public sealed class ApiFactory : WebApplicationFactory<Program>
{
    public const string Password = "Corr3ct-Horse-Battery!";
    private readonly SqliteConnection _connection = new("DataSource=:memory:");
    private readonly Dictionary<string, string> _settings = new()
    {
        ["APP_ENV"] = "test",
        ["JWT_SECRET"] = "test-secret-that-is-long-enough-for-hs256-x",
        ["PUBLIC_BASE_URL"] = "http://short.test",
        ["RATE_LIMIT_ENABLED"] = "false",
    };

    public ApiFactory(IDictionary<string, string>? overrides = null)
    {
        foreach (var (key, value) in overrides ?? new Dictionary<string, string>())
        {
            _settings[key] = value;
        }
        _connection.Open();
    }

    protected override void ConfigureWebHost(IWebHostBuilder builder)
    {
        builder.UseEnvironment("Testing");
        foreach (var (key, value) in _settings)
        {
            builder.UseSetting(key, value);
        }
        builder.ConfigureServices(services =>
            services.AddDbContext<RefUrlDbContext>(options => options.UseSqlite(_connection)));
    }

    public async Task<HttpClient> StartAsync()
    {
        var client = CreateClient(new WebApplicationFactoryClientOptions { AllowAutoRedirect = false });
        await using var scope = Services.CreateAsyncScope();
        await scope.ServiceProvider.GetRequiredService<RefUrlDbContext>().Database.EnsureCreatedAsync();
        return client;
    }

    public async Task<T> WithDbAsync<T>(Func<RefUrlDbContext, Task<T>> action)
    {
        await using var scope = Services.CreateAsyncScope();
        return await action(scope.ServiceProvider.GetRequiredService<RefUrlDbContext>());
    }

    protected override void Dispose(bool disposing)
    {
        base.Dispose(disposing);
        if (disposing)
        {
            _connection.Dispose();
        }
    }
}

internal static class HttpExtensions
{
    public static async Task<string> RegisterAsync(this HttpClient client, string email, string name = "Test User")
    {
        var response = await client.PostAsJsonAsync("/api/auth/register", new { name, email, password = ApiFactory.Password });
        Assert.Equal(System.Net.HttpStatusCode.Created, response.StatusCode);
        return (await response.JsonAsync()).GetProperty("data").GetProperty("token").GetString()!;
    }

    public static async Task<JsonElement> JsonAsync(this HttpResponseMessage response) =>
        JsonDocument.Parse(await response.Content.ReadAsStringAsync()).RootElement;

    public static Task<HttpResponseMessage> SendAsync(
        this HttpClient client, HttpMethod method, string path, string? token = null, object? body = null)
    {
        var request = new HttpRequestMessage(method, path);
        if (token is not null)
        {
            request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", token);
        }
        if (body is not null)
        {
            request.Content = JsonContent.Create(body);
        }
        return client.SendAsync(request);
    }
}
