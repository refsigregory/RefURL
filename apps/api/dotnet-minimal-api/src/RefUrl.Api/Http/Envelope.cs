using System.Text.Json.Serialization;

namespace RefUrl.Api.Http;

/// <summary>The success half of the shared envelope.</summary>
public sealed record SuccessEnvelope<T>(
    [property: JsonPropertyOrder(-2)] bool Success,
    [property: JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] string? Message,
    [property: JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] T? Data);

/// <summary>The error half of the shared envelope.</summary>
public sealed record ErrorEnvelope(bool Success, string Message, ErrorBody Error);

public sealed record ErrorBody(
    string Message,
    string Code,
    [property: JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)] IReadOnlyList<FieldError>? Details);

public static class Envelope
{
    public static IResult Ok<T>(T data, string? message = null) =>
        TypedResults.Ok(new SuccessEnvelope<T>(true, message, data));

    public static IResult Created<T>(T data, string message) =>
        TypedResults.Json(new SuccessEnvelope<T>(true, message, data), statusCode: StatusCodes.Status201Created);

    public static IResult Message(string message) =>
        TypedResults.Ok(new SuccessEnvelope<object>(true, message, null));

    public static ErrorEnvelope Error(string message, string code, IReadOnlyList<FieldError>? details = null) =>
        new(false, message, new ErrorBody(message, code, details is { Count: > 0 } ? details : null));

    public static Task WriteErrorAsync(
        HttpContext context, int status, string message, string code, IReadOnlyList<FieldError>? details = null)
    {
        context.Response.StatusCode = status;
        return context.Response.WriteAsJsonAsync(Error(message, code, details));
    }

    public static string CodeFor(int status) => status switch
    {
        400 => "bad_request",
        401 => "unauthorized",
        403 => "forbidden",
        404 => "not_found",
        405 => "method_not_allowed",
        408 => "request_timeout",
        409 => "conflict",
        413 => "payload_too_large",
        415 => "unsupported_media_type",
        422 => "validation_error",
        429 => "rate_limited",
        503 => "service_unavailable",
        _ => status >= 500 ? "internal_error" : "http_error",
    };

    public static string MessageFor(int status) => status switch
    {
        400 => "Bad request",
        401 => "Authentication required",
        403 => "Forbidden",
        404 => "Route not found",
        405 => "Method not allowed",
        408 => "Request timed out",
        413 => "Request body is too large",
        415 => "Content-Type must be application/json",
        429 => "Too many requests, slow down",
        503 => "Service unavailable",
        _ => status >= 500 ? "Internal server error" : "Request failed",
    };
}
