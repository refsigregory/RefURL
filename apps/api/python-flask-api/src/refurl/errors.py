"""The one error type the API raises, and its HTTP shape.

Every failure leaves the service in the shared envelope::

    {"success": false, "message": "...", "error": {"message": "...", "code": "..."}}

Unexpected exceptions are logged with their traceback and answered with a
generic message, so internals never reach a client.
"""

from __future__ import annotations

import logging
from typing import Any

from flask import Flask, Response, jsonify
from werkzeug.exceptions import HTTPException

log = logging.getLogger(__name__)

_HTTP_CODES = {
    400: "bad_request",
    401: "unauthorized",
    403: "forbidden",
    404: "not_found",
    405: "method_not_allowed",
    409: "conflict",
    413: "payload_too_large",
    415: "unsupported_media_type",
    422: "validation_error",
    429: "rate_limited",
    503: "service_unavailable",
}


class ApiError(Exception):
    """An error with a status, a stable ``code`` and an optional ``details`` list."""

    status = 500
    code = "internal_error"

    def __init__(
        self,
        message: str,
        *,
        status: int | None = None,
        code: str | None = None,
        details: list[dict[str, str]] | None = None,
    ) -> None:
        super().__init__(message)
        self.message = message
        if status is not None:
            self.status = status
        if code is not None:
            self.code = code
        self.details = details


class BadRequest(ApiError):
    status = 400
    code = "bad_request"


class Unauthorized(ApiError):
    status = 401
    code = "unauthorized"


class NotFound(ApiError):
    status = 404
    code = "not_found"


class Conflict(ApiError):
    status = 409
    code = "conflict"


class ValidationFailed(ApiError):
    status = 422
    code = "validation_error"

    def __init__(self, details: list[dict[str, str]]) -> None:
        super().__init__("request body is invalid", details=details)


def error_response(
    status: int, message: str, code: str, details: list[dict[str, str]] | None = None
) -> tuple[Response, int]:
    error: dict[str, Any] = {"message": message, "code": code}
    if details:
        error["details"] = details
    return jsonify(success=False, message=message, error=error), status


def register_error_handlers(app: Flask) -> None:
    @app.errorhandler(ApiError)
    def handle_api_error(error: ApiError) -> tuple[Response, int]:
        return error_response(error.status, error.message, error.code, error.details)

    @app.errorhandler(HTTPException)
    def handle_http_exception(error: HTTPException) -> tuple[Response, int] | HTTPException:
        status = error.code or 500
        if status < 400:
            return error
        messages = {
            404: "Route not found",
            405: "Method not allowed",
            413: "Request body is too large",
            429: "Too many requests, slow down",
        }
        message = messages.get(status) or error.description or error.name
        response, code = error_response(status, message, _HTTP_CODES.get(status, "http_error"))
        # Keep what werkzeug or the rate limiter set, such as Allow or Retry-After.
        for name, value in error.get_headers():
            if name.lower() != "content-type":
                response.headers[name] = value
        return response, code

    @app.errorhandler(Exception)
    def handle_unexpected(error: Exception) -> tuple[Response, int]:
        log.exception("unhandled error", exc_info=error)
        return error_response(500, "Internal server error", "internal_error")
