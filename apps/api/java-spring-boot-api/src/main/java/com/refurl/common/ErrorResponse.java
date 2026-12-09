package com.refurl.common;

import java.util.List;

import com.fasterxml.jackson.annotation.JsonInclude;

import org.springframework.http.HttpStatus;

/**
 * The error envelope every RefURL backend shares:
 * {@code {"success": false, "message": ..., "error": {"message", "code", "details"}}}.
 */
public record ErrorResponse(boolean success, String message, Detail error) {

    @JsonInclude(JsonInclude.Include.NON_EMPTY)
    public record Detail(String message, String code, List<FieldError> details) {
    }

    public record FieldError(String field, String message) {
    }

    public static ErrorResponse of(HttpStatus status, String message) {
        return of(status, message, List.of());
    }

    public static ErrorResponse of(HttpStatus status, String message, List<FieldError> details) {
        return new ErrorResponse(false, message, new Detail(message, codeFor(status), details));
    }

    /** A stable, machine-readable code for each status. Clients branch on this. */
    static String codeFor(HttpStatus status) {
        return switch (status) {
            case BAD_REQUEST -> "bad_request";
            case UNPROCESSABLE_CONTENT -> "validation_error";
            case UNAUTHORIZED -> "unauthorized";
            case FORBIDDEN -> "forbidden";
            case NOT_FOUND -> "not_found";
            case METHOD_NOT_ALLOWED -> "method_not_allowed";
            case CONFLICT -> "conflict";
            case CONTENT_TOO_LARGE -> "payload_too_large";
            case UNSUPPORTED_MEDIA_TYPE -> "unsupported_media_type";
            case TOO_MANY_REQUESTS -> "too_many_requests";
            case SERVICE_UNAVAILABLE -> "service_unavailable";
            default -> "internal_error";
        };
    }
}
