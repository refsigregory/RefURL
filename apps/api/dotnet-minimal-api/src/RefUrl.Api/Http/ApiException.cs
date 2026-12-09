namespace RefUrl.Api.Http;

/// <summary>One failed rule, reported in <c>error.details</c>.</summary>
public sealed record FieldError(string Field, string Message);

/// <summary>
/// An error with an HTTP status and a stable <c>code</c>. Services throw it;
/// <see cref="ApiExceptionHandler"/> turns it into the error envelope.
/// </summary>
public class ApiException(int status, string code, string message, IReadOnlyList<FieldError>? details = null)
    : Exception(message)
{
    public int Status { get; } = status;
    public string Code { get; } = code;
    public IReadOnlyList<FieldError>? Details { get; } = details;

    public static ApiException BadRequest(string message) => new(400, "bad_request", message);
    public static ApiException Unauthorized(string message) => new(401, "unauthorized", message);
    public static ApiException NotFound(string message) => new(404, "not_found", message);
    public static ApiException Conflict(string message) => new(409, "conflict", message);
    public static ApiException Validation(IReadOnlyList<FieldError> details) =>
        new(422, "validation_error", "request body is invalid", details);
}
