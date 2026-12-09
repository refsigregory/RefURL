using System.Text.Json;
using Microsoft.AspNetCore.Diagnostics;

namespace RefUrl.Api.Http;

/// <summary>
/// Turns every exception into the error envelope. Unexpected ones are logged
/// with their stack trace and answered with a generic message, so internals
/// never reach a client.
/// </summary>
internal sealed partial class ApiExceptionHandler(ILogger<ApiExceptionHandler> logger) : IExceptionHandler
{
    public async ValueTask<bool> TryHandleAsync(HttpContext context, Exception exception, CancellationToken cancellationToken)
    {
        var (status, code, message, details) = exception switch
        {
            ApiException api => (api.Status, api.Code, api.Message, api.Details),
            // Binding failures: malformed JSON, a wrong field type, a missing body.
            BadHttpRequestException bad when bad.InnerException is JsonException =>
                (400, "bad_request", "Request body must be valid JSON matching the expected shape", null),
            BadHttpRequestException { StatusCode: 413 } =>
                (413, "payload_too_large", "Request body is too large", null),
            BadHttpRequestException { StatusCode: 415 } =>
                (400, "bad_request", "Content-Type must be application/json", null),
            BadHttpRequestException bad =>
                (bad.StatusCode, Envelope.CodeFor(bad.StatusCode), "Request body must be a JSON object", null),
            OperationCanceledException when context.RequestAborted.IsCancellationRequested =>
                (499, "client_closed_request", "Client closed the request", (IReadOnlyList<FieldError>?)null),
            _ => (500, "internal_error", "Internal server error", null),
        };

        if (status >= 500)
        {
            LogUnhandled(logger, exception);
        }

        if (context.Response.HasStarted)
        {
            return false;
        }
        await Envelope.WriteErrorAsync(context, status, message, code, details);
        return true;
    }

    [LoggerMessage(Level = LogLevel.Error, Message = "Unhandled error")]
    private static partial void LogUnhandled(ILogger logger, Exception exception);
}
