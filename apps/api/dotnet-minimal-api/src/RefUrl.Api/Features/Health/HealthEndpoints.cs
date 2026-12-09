using System.Diagnostics;
using System.Reflection;
using Microsoft.AspNetCore.Diagnostics.HealthChecks;
using Microsoft.AspNetCore.Routing;
using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.Diagnostics.HealthChecks;
using RefUrl.Api.Configuration;
using RefUrl.Api.Data;

namespace RefUrl.Api.Features.Health;

/// <summary>
/// Liveness and readiness, unwrapped (no envelope) so probes can read them
/// directly: <c>200</c> when the database answers, <c>503</c> when it does not.
/// </summary>
public static class HealthEndpoints
{
    public const string DatabaseCheck = "database";
    private static readonly long Started = Stopwatch.GetTimestamp();
    private static readonly string Version =
        typeof(HealthEndpoints).Assembly.GetCustomAttribute<AssemblyInformationalVersionAttribute>()?.InformationalVersion.Split('+')[0]
        ?? "1.0.0";

    public static RouteGroupBuilder MapHealthEndpoints(this RouteGroupBuilder api)
    {
        api.MapHealthChecks("/health", new HealthCheckOptions
        {
            ResponseWriter = (context, report) => context.Response.WriteAsJsonAsync(Snapshot(report)),
            ResultStatusCodes =
            {
                [HealthStatus.Healthy] = StatusCodes.Status200OK,
                [HealthStatus.Degraded] = StatusCodes.Status200OK,
                [HealthStatus.Unhealthy] = StatusCodes.Status503ServiceUnavailable,
            },
        })
            .WithMetadata(new HttpMethodMetadata([HttpMethods.Get, HttpMethods.Head]))
            .DisableRateLimiting();

        api.MapGet("/health/detailed", async (
                HealthCheckService checks, RefUrlDbContext db, AppSettings settings, HttpContext http, CancellationToken ct) =>
            {
                var report = await checks.CheckHealthAsync(ct);
                var body = Snapshot(report);
                body["version"] = Version;
                body["environment"] = settings.Environment;
                if (report.Status != HealthStatus.Unhealthy)
                {
                    body["stats"] = new Dictionary<string, long>
                    {
                        ["users"] = await db.Users.LongCountAsync(ct),
                        ["urls"] = await db.Urls.LongCountAsync(ct),
                        ["clicks"] = await db.Urls.SumAsync(u => (long?)u.Clicks, ct) ?? 0,
                    };
                    body["configs"] = await db.Configs.AsNoTracking().ToDictionaryAsync(c => c.Name, c => c.Value, ct);
                }
                http.Response.Headers.CacheControl = "no-store";
                return TypedResults.Json(
                    body,
                    statusCode: report.Status == HealthStatus.Unhealthy ? StatusCodes.Status503ServiceUnavailable : StatusCodes.Status200OK);
            })
            .WithName("getDetailedHealth");

        return api;
    }

    private static Dictionary<string, object> Snapshot(HealthReport report)
    {
        var connected = report.Entries.TryGetValue(DatabaseCheck, out var database) && database.Status == HealthStatus.Healthy;
        return new Dictionary<string, object>
        {
            ["status"] = report.Status == HealthStatus.Unhealthy ? "unhealthy" : "healthy",
            ["timestamp"] = DateTimeOffset.UtcNow.ToString("O", System.Globalization.CultureInfo.InvariantCulture),
            ["uptime_seconds"] = (long)Stopwatch.GetElapsedTime(Started).TotalSeconds,
            ["database"] = new Dictionary<string, object>
            {
                ["status"] = connected ? "connected" : "disconnected",
                ["latency_ms"] = Math.Round(database.Duration.TotalMilliseconds, 2),
            },
        };
    }
}
