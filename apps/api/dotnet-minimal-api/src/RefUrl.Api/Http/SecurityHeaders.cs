using System.Text.RegularExpressions;

namespace RefUrl.Api.Http;

/// <summary>
/// Request ids and closed security headers on every response, errors and
/// redirects included. The API serves JSON, not documents, so nothing may
/// load from it and nothing may frame it.
/// </summary>
internal static partial class SecurityHeaders
{
    public const string RequestIdHeader = "X-Request-ID";

    [GeneratedRegex("^[A-Za-z0-9._-]{1,128}$")]
    private static partial Regex SafeRequestId();

    public static IApplicationBuilder UseSecurityHeaders(this IApplicationBuilder app, bool production) =>
        app.Use(async (context, next) =>
        {
            // A caller's id is kept only when it is safe to echo and log.
            var incoming = context.Request.Headers[RequestIdHeader].ToString();
            context.TraceIdentifier = SafeRequestId().IsMatch(incoming) ? incoming : Guid.NewGuid().ToString("N");

            context.Response.OnStarting(() =>
            {
                var headers = context.Response.Headers;
                headers.XContentTypeOptions = "nosniff";
                headers.XFrameOptions = "DENY";
                headers.ContentSecurityPolicy = "default-src 'none'; frame-ancestors 'none'";
                headers["Cross-Origin-Resource-Policy"] = "same-site";
                if (!headers.ContainsKey("Referrer-Policy"))
                {
                    headers["Referrer-Policy"] = "no-referrer";
                }
                if (production)
                {
                    headers.StrictTransportSecurity = "max-age=31536000; includeSubDomains";
                }
                headers[RequestIdHeader] = context.TraceIdentifier;
                return Task.CompletedTask;
            });

            await next(context);
        });
}
