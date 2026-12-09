using RefUrl.Api.Http;
using RefUrl.Api.Validation;

namespace RefUrl.Api.Features.Auth;

public static class AuthEndpoints
{
    public const string RateLimitPolicy = "auth";

    public static RouteGroupBuilder MapAuthEndpoints(this RouteGroupBuilder api)
    {
        // The surface worth guessing against gets a tighter budget.
        var auth = api.MapGroup("/auth").RequireRateLimiting(RateLimitPolicy).WithTags("Auth");

        auth.MapPost("/register", async (RegisterRequest request, AuthService service, CancellationToken ct) =>
            Envelope.Created(await service.RegisterAsync(request.Validate(), ct), "User registered successfully"))
            .WithName("register");

        auth.MapPost("/login", async (LoginRequest request, AuthService service, CancellationToken ct) =>
            Envelope.Ok(await service.LoginAsync(request.Validate(), ct), "Login successful"))
            .WithName("login");

        return api;
    }
}
