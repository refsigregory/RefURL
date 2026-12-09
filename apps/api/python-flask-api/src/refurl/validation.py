"""Request shapes and the input rules they enforce.

A request reaches a service only as one of these models, so nothing can be
stored without having been checked, whichever route it came through. Each
failed rule becomes one ``{"field", "message"}`` entry in ``error.details``,
and every field is checked before answering, so a client can fix them all in
one round trip.
"""

from __future__ import annotations

import re
from typing import Annotated, Any
from urllib.parse import urlsplit

from flask import request
from pydantic import AfterValidator, BaseModel, ConfigDict, StrictStr, ValidationError

from .errors import BadRequest, ValidationFailed

VARCHAR_MAX = 255
PASSWORD_MIN = 12
# Argon2 reads the whole password, so an unbounded one burns CPU for free.
PASSWORD_MAX = 256
SHORT_CODE_MIN = 4
SHORT_CODE_MAX = 10  # urls.short_code is varchar(10)
DEFAULT_MAX_URL_LENGTH = 2048

# Letters, digits, - and _. No . or /, so a code can never change the shape
# of the path it is substituted into.
SHORT_CODE_PATTERN = re.compile(r"^[A-Za-z0-9_-]+$")
_CONTROL = re.compile(r"[\x00-\x1f\x7f]")

# Codes the frontend and the API route to something else.
RESERVED_SHORT_CODES = frozenset(
    {
        "admin",
        "api",
        "assets",
        "auth",
        "dashboard",
        "docs",
        "go",
        "health",
        "login",
        "logout",
        "register",
        "static",
        "urls",
    }
)


def check_text(value: str, *, required: bool, max_len: int = VARCHAR_MAX) -> str:
    value = value.strip()
    if required and not value:
        raise ValueError("must not be empty")
    if len(value) > max_len:
        raise ValueError(f"must be at most {max_len} characters long")
    if _CONTROL.search(value):
        raise ValueError("must not contain control characters")
    return value


def check_email(value: str) -> str:
    """One @, something either side, a dot in the domain, no whitespace.

    Stricter grammars reject addresses that work; the only real proof of an
    address is a delivered message.
    """
    value = value.strip()
    if not value:
        raise ValueError("must not be empty")
    if len(value) > VARCHAR_MAX:
        raise ValueError(f"must be at most {VARCHAR_MAX} characters long")
    if any(c.isspace() for c in value):
        raise ValueError("must not contain whitespace")
    local, at, domain = value.partition("@")
    if not at or "@" in domain:
        raise ValueError("must contain exactly one @")
    if not local:
        raise ValueError("must have a local part before the @")
    if len(domain) < 3 or "." not in domain or domain.startswith(".") or domain.endswith("."):
        raise ValueError("must have a valid domain after the @")
    # Stored lowercased so one mailbox cannot hold two accounts.
    return value.lower()


def check_password(value: str) -> str:
    # Length is the only rule worth enforcing: composition rules push people
    # towards predictable substitutions.
    if len(value) < PASSWORD_MIN:
        raise ValueError(f"must be at least {PASSWORD_MIN} characters long")
    if len(value) > PASSWORD_MAX:
        raise ValueError(f"must be at most {PASSWORD_MAX} characters long")
    return value


def check_redirect_url(value: str, max_len: int = DEFAULT_MAX_URL_LENGTH) -> str:
    """Accepts only absolute http(s) URLs with a host and no credentials.

    A stored ``javascript:`` or ``data:`` URL would turn every short link into
    a cross-site scripting vector, and ``file:`` into a local file probe.
    """
    value = value.strip()
    if not value:
        raise ValueError("must not be empty")
    if len(value) > max_len:
        raise ValueError(f"must be at most {max_len} characters long")
    if any(c.isspace() for c in value) or _CONTROL.search(value):
        raise ValueError("must not contain whitespace or control characters")
    try:
        parts = urlsplit(value)
        hostname = parts.hostname
        _ = parts.port  # raises on a malformed port
    except ValueError as exc:
        raise ValueError("must be an absolute URL") from exc
    if not parts.scheme:
        raise ValueError("must be an absolute URL")
    if parts.scheme.lower() not in {"http", "https"}:
        raise ValueError(f"scheme {parts.scheme!r} is not allowed, use http or https")
    if not hostname:
        raise ValueError("must include a host")
    if parts.username is not None or parts.password is not None:
        raise ValueError("must not embed credentials")
    return value


def check_short_code(value: str) -> str:
    value = value.strip()
    if not SHORT_CODE_MIN <= len(value) <= SHORT_CODE_MAX:
        raise ValueError(f"must be between {SHORT_CODE_MIN} and {SHORT_CODE_MAX} characters long")
    if not SHORT_CODE_PATTERN.match(value):
        raise ValueError("may only contain letters, digits, - and _")
    if value.lower() in RESERVED_SHORT_CODES:
        raise ValueError("is reserved")
    return value


def _title(value: str) -> str:
    return check_text(value, required=False)


Name = Annotated[StrictStr, AfterValidator(lambda v: check_text(v, required=True))]
Email = Annotated[StrictStr, AfterValidator(check_email)]
Password = Annotated[StrictStr, AfterValidator(check_password)]
LoginEmail = Annotated[StrictStr, AfterValidator(lambda v: v.strip().lower())]
LoginPassword = Annotated[StrictStr, AfterValidator(lambda v: v[:PASSWORD_MAX])]
RedirectUrl = Annotated[StrictStr, AfterValidator(check_redirect_url)]
Title = Annotated[StrictStr, AfterValidator(_title)]
ShortCode = Annotated[StrictStr, AfterValidator(check_short_code)]


class _Request(BaseModel):
    # Unknown fields are ignored rather than refused, so an older client keeps
    # working when the contract grows.
    model_config = ConfigDict(extra="ignore", frozen=True)


class RegisterRequest(_Request):
    name: Name
    email: Email
    password: Password


class LoginRequest(_Request):
    email: LoginEmail
    password: LoginPassword


class CreateUrlRequest(_Request):
    original_url: RedirectUrl
    title: Title | None = None
    short_code: ShortCode | None = None


class UpdateUrlRequest(_Request):
    original_url: RedirectUrl | None = None
    title: Title | None = None
    short_code: ShortCode | None = None

    def changes(self) -> dict[str, str]:
        return {key: value for key, value in self.model_dump().items() if value is not None}


def parse_body[Model: _Request](model: type[Model], *, max_url_length: int | None = None) -> Model:
    """Reads the JSON body as ``model``: 400 when it is not a JSON object, 422
    when a field breaks a rule."""
    if not request.is_json:
        raise BadRequest("Content-Type must be application/json")
    payload: Any = request.get_json(silent=True)
    if not isinstance(payload, dict):
        raise BadRequest("Request body must be a JSON object")
    try:
        parsed = model.model_validate(payload)
    except ValidationError as exc:
        raise ValidationFailed(_details(exc)) from None

    if max_url_length is not None:
        url = getattr(parsed, "original_url", None)
        if url is not None and len(url) > max_url_length:
            raise ValidationFailed(
                [
                    {
                        "field": "original_url",
                        "message": f"must be at most {max_url_length} characters long",
                    }
                ]
            )
    return parsed


def _details(exc: ValidationError) -> list[dict[str, str]]:
    details = []
    for error in exc.errors(include_url=False, include_input=False):
        field = ".".join(str(part) for part in error["loc"]) or "body"
        message = error["msg"].removeprefix("Value error, ")
        if error["type"] == "missing":
            message = "is required"
        elif error["type"] == "string_type":
            message = "must be a string"
        details.append({"field": field, "message": message})
    return details
