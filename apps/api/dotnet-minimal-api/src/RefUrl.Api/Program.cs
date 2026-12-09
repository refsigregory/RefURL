using System.Text.Json;
using System.Threading.RateLimiting;
using Microsoft.AspNetCore.Authentication.JwtBearer;
using Microsoft.AspNetCore.HttpOverrides;
using Microsoft.EntityFrameworkCore;
using Microsoft.IdentityModel.JsonWebTokens;
using RefUrl.Api.Configuration;
using RefUrl.Api.Data;
using RefUrl.Api.Features.Auth;
using RefUrl.Api.Features.Health;
using RefUrl.Api.Features.Urls;
using RefUrl.Api.Http;
using RefUrl.Api.Security;

var builder = WebApplication.CreateBuilder(new WebApplicationOptions
{
    Args = args,
    // appsettings.json is read from next to the binary, wherever it is started from.
    ContentRootPath = AppContext.BaseDirectory,
});
var settings = AppSettings.From(builder.Configuration);

// ---- Hosting -----------------------------------------------------------------
builder.WebHost.UseUrls($"http://{settings.Host}:{settings.Port}");
builder.WebHost.ConfigureKestrel(kestrel =>
{
    kestrel.AddServerHeader = false;
    kestrel.Limits.MaxRequestBodySize = settings.MaxBodyBytes;
});

builder.Logging.ClearProviders();
if (settings.LogJson)
{
    builder.Logging.AddJsonConsole(o => o.IncludeScopes = true);
}
else
{
    builder.Logging.AddSimpleConsole(o => o.SingleLine = true);
}

// ---- Services ----------------------------------------------------------------
builder.Services.AddSingleton(settings);
builder.Services.AddSingleton(TimeProvider.System);
builder.Services.AddSingleton<PasswordHasher>();
builder.Services.AddSingleton<TokenService>();
builder.Services.AddScoped<AuthService>();
builder.Services.AddScoped<UrlService>();

// Tests swap the provider; everything else runs on Postgres.
if (!builder.Environment.IsEnvironment("Testing"))
{
    builder.Services.AddDbContextPool<RefUrlDbContext>(options => options.UseNpgsql(
        settings.ConnectionString,
        npgsql => npgsql.CommandTimeout(settings.DbStatementTimeoutSeconds)));
}

builder.Services.AddHealthChecks().AddDbContextCheck<RefUrlDbContext>(HealthEndpoints.DatabaseCheck);

builder.Services.ConfigureHttpJsonOptions(options =>
{
    options.SerializerOptions.PropertyNamingPolicy = JsonNamingPolicy.SnakeCaseLower;
    options.SerializerOptions.DictionaryKeyPolicy = null;
});

builder.Services.Configure<RouteHandlerOptions>(o => o.ThrowOnBadRequest = true);
builder.Services.AddExceptionHandler<ApiExceptionHandler>();
builder.Services.AddProblemDetails();

builder.Services
    .AddAuthentication(JwtBearerDefaults.AuthenticationScheme)
    .AddJwtBearer(options =>
    {
        options.MapInboundClaims = false;
        options.RequireHttpsMetadata = false;
        options.Events = new JwtBearerEvents
        {
            OnTokenValidated = context =>
            {
                // Every claim the issuer writes is required, not just the signed ones.
                var principal = context.Principal!;
                if (TokenService.UserId(principal) is null
                    || principal.FindFirst(JwtRegisteredClaimNames.Jti) is null
                    || principal.FindFirst(JwtRegisteredClaimNames.Iat) is null)
                {
                    context.Fail("Token is missing required claims");
                }
                return Task.CompletedTask;
            },
            OnChallenge = async context =>
            {
                context.HandleResponse();
                var message = context.AuthenticateFailure is null ? "Authentication required" : "Invalid or expired token";
                context.Response.Headers.WWWAuthenticate = "Bearer";
                await Envelope.WriteErrorAsync(context.HttpContext, StatusCodes.Status401Unauthorized, message, "unauthorized");
            },
        };
    });
builder.Services.AddOptions<JwtBearerOptions>(JwtBearerDefaults.AuthenticationScheme)
    .Configure<TokenService>((options, tokens) => options.TokenValidationParameters = tokens.ValidationParameters());
builder.Services.AddAuthorization();

builder.Services.AddCors(cors => cors.AddDefaultPolicy(policy => policy
    .WithOrigins([.. settings.CorsAllowedOrigins])
    .WithHeaders("Authorization", "Content-Type", SecurityHeaders.RequestIdHeader)
    .WithMethods("GET", "POST", "PUT", "DELETE", "OPTIONS")
    .WithExposedHeaders(SecurityHeaders.RequestIdHeader)
    .SetPreflightMaxAge(TimeSpan.FromMinutes(10))));

builder.Services.AddRateLimiter(limiter =>
{
    limiter.RejectionStatusCode = StatusCodes.Status429TooManyRequests;
    limiter.OnRejected = async (context, ct) =>
    {
        if (context.Lease.TryGetMetadata(MetadataName.RetryAfter, out var retryAfter))
        {
            context.HttpContext.Response.Headers.RetryAfter = ((int)Math.Ceiling(retryAfter.TotalSeconds)).ToString(System.Globalization.CultureInfo.InvariantCulture);
        }
        await Envelope.WriteErrorAsync(context.HttpContext, 429, "Too many requests, slow down", "rate_limited");
    };

    // Keyed on the client address. Behind a proxy, the forwarded-headers
    // middleware (TRUST_PROXY) makes that the forwarded address; otherwise
    // X-Forwarded-For is ignored, so a client cannot spoof it to dodge the limit.
    limiter.GlobalLimiter = PartitionedRateLimiter.Create<HttpContext, string>(context =>
        settings.RateLimitEnabled
            ? RateLimitPartition.GetFixedWindowLimiter(ClientKey(context), _ => Window(settings.RateLimitPerMinute))
            : RateLimitPartition.GetNoLimiter("off"));
    limiter.AddPolicy(AuthEndpoints.RateLimitPolicy, context =>
        settings.RateLimitEnabled
            ? RateLimitPartition.GetFixedWindowLimiter(ClientKey(context), _ => Window(settings.RateLimitAuthPerMinute))
            : RateLimitPartition.GetNoLimiter("off"));
});

builder.Services.AddRequestTimeouts(timeouts => timeouts.DefaultPolicy = new()
{
    Timeout = settings.RequestTimeout,
    TimeoutStatusCode = StatusCodes.Status408RequestTimeout,
});

if (settings.TrustProxy)
{
    // Only behind a proxy that overwrites X-Forwarded-For.
    builder.Services.Configure<ForwardedHeadersOptions>(options =>
    {
        options.ForwardedHeaders = ForwardedHeaders.XForwardedFor | ForwardedHeaders.XForwardedProto;
        options.KnownIPNetworks.Clear();
        options.KnownProxies.Clear();
        options.ForwardLimit = 1;
    });
}

// ---- Pipeline ----------------------------------------------------------------
var app = builder.Build();

if (settings.TrustProxy)
{
    app.UseForwardedHeaders();
}
app.UseSecurityHeaders(settings.IsProduction);
app.UseExceptionHandler();
// Unknown routes, wrong methods and bare status codes get the error envelope too.
app.UseStatusCodePages(context => Envelope.WriteErrorAsync(
    context.HttpContext,
    context.HttpContext.Response.StatusCode,
    Envelope.MessageFor(context.HttpContext.Response.StatusCode),
    Envelope.CodeFor(context.HttpContext.Response.StatusCode)));
app.UseCors();
app.UseRateLimiter();
app.UseAuthentication();
app.UseAuthorization();
app.UseRequestTimeouts();

var api = app.MapGroup(settings.ApiPrefix);
api.MapHealthEndpoints();
api.MapAuthEndpoints();
api.MapUrlEndpoints();

await app.RunAsync();

static string ClientKey(HttpContext context) => context.Connection.RemoteIpAddress?.ToString() ?? "unknown";

static FixedWindowRateLimiterOptions Window(int perMinute) => new()
{
    PermitLimit = perMinute,
    Window = TimeSpan.FromMinutes(1),
    QueueLimit = 0,
};

/// <summary>Exposed for <c>WebApplicationFactory</c> in the tests.</summary>
public partial class Program;
