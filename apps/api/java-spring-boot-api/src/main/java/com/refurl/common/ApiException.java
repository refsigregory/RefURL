package com.refurl.common;

import java.util.List;

import org.springframework.http.HttpStatus;

/** An error a client can act on. Anything else is answered with a generic 500. */
public class ApiException extends RuntimeException {

    private final HttpStatus status;
    private final List<ErrorResponse.FieldError> details;

    public ApiException(HttpStatus status, String message) {
        this(status, message, List.of());
    }

    public ApiException(HttpStatus status, String message, List<ErrorResponse.FieldError> details) {
        super(message);
        this.status = status;
        this.details = List.copyOf(details);
    }

    public HttpStatus status() {
        return status;
    }

    public List<ErrorResponse.FieldError> details() {
        return details;
    }

    public static ApiException notFound(String message) {
        return new ApiException(HttpStatus.NOT_FOUND, message);
    }

    public static ApiException conflict(String message) {
        return new ApiException(HttpStatus.CONFLICT, message);
    }

    public static ApiException unauthorized(String message) {
        return new ApiException(HttpStatus.UNAUTHORIZED, message);
    }

    public static ApiException invalid(List<ErrorResponse.FieldError> details) {
        return new ApiException(HttpStatus.UNPROCESSABLE_CONTENT, "request body is invalid", details);
    }
}
