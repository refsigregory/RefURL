using RefUrl.Api.Configuration;
using RefUrl.Api.Http;
using RefUrl.Api.Security;
using RefUrl.Api.Validation;

namespace RefUrl.Api.Features.Urls;

public static class UrlEndpoints
{
    public static RouteGroupBuilder MapUrlEndpoints(this RouteGroupBuilder api)
    {
        var urls = api.MapGroup("/urls").WithTags("Urls");

        // Public: a valid token attributes the link to its user, a missing or
        // invalid one leaves it anonymous rather than failing.
        urls.MapPost("/shorten", async (
                CreateUrlRequest request, HttpContext http, UrlService service, AppSettings settings, CancellationToken ct) =>
            Envelope.Created(
                await service.CreateAsync(TokenService.UserId(http.User), request.Validate(settings.MaxUrlLength), ct),
                "URL created successfully"))
            .AllowAnonymous()
            .WithName("shortenUrl");

        // Registered before the owner-scoped routes below, and anonymous.
        urls.MapGet("/go/{shortCode}", async (string shortCode, HttpContext http, UrlService service, CancellationToken ct) =>
            {
                var location = await service.FollowAsync(shortCode, ct);
                // 302, not 301: a permanent redirect is cached, after which clicks
                // stop counting and an edited link no longer takes effect.
                http.Response.Headers.CacheControl = "no-store";
                // The destination does not learn the short code.
                http.Response.Headers["Referrer-Policy"] = "no-referrer";
                return TypedResults.Redirect(location, permanent: false);
            })
            .AllowAnonymous()
            .WithName("followUrl");

        var owned = urls.MapGroup("").RequireAuthorization();

        owned.MapPost("", async (
                CreateUrlRequest request, HttpContext http, UrlService service, AppSettings settings, CancellationToken ct) =>
            Envelope.Created(
                await service.CreateAsync(Caller(http), request.Validate(settings.MaxUrlLength), ct),
                "URL created successfully"))
            .WithName("createUrl");

        owned.MapGet("", async (HttpContext http, UrlService service, CancellationToken ct) =>
            Envelope.Ok(await service.ListAsync(Caller(http), ct)))
            .WithName("listUrls");

        owned.MapGet("/{id:long:min(1)}", async (long id, HttpContext http, UrlService service, CancellationToken ct) =>
            Envelope.Ok(await service.GetAsync(Caller(http), id, ct)))
            .WithName("getUrl");

        owned.MapPut("/{id:long:min(1)}", async (
                long id, UpdateUrlRequest request, HttpContext http, UrlService service, AppSettings settings, CancellationToken ct) =>
            Envelope.Ok(
                await service.UpdateAsync(Caller(http), id, request.Validate(settings.MaxUrlLength), ct),
                "URL updated successfully"))
            .WithName("updateUrl");

        owned.MapDelete("/{id:long:min(1)}", async (long id, HttpContext http, UrlService service, CancellationToken ct) =>
            {
                await service.DeleteAsync(Caller(http), id, ct);
                return Envelope.Message("URL deleted successfully");
            })
            .WithName("deleteUrl");

        return api;
    }

    /// <summary>The signed-in user; the route requires authorization, so one is always there.</summary>
    private static long Caller(HttpContext http) =>
        TokenService.UserId(http.User) ?? throw ApiException.Unauthorized("Authentication required");
}
