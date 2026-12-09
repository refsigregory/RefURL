"""Bearer authentication for routes.

``require_auth`` passes the signed-in user's id to the view as ``user_id``,
so a view that needs an owner cannot be written without one.
``optional_auth`` passes ``None`` for an anonymous caller.
"""

from __future__ import annotations

from collections.abc import Callable
from functools import wraps
from typing import Any

from flask import current_app, request

from .errors import Unauthorized
from .security import InvalidToken, TokenIssuer


def tokens() -> TokenIssuer:
    issuer: TokenIssuer = current_app.extensions["refurl.tokens"]
    return issuer


def _bearer_token() -> str | None:
    header = request.headers.get("Authorization", "")
    scheme, _, token = header.partition(" ")
    if scheme.lower() != "bearer" or not token.strip():
        return None
    return token.strip()


def require_auth[R](view: Callable[..., R]) -> Callable[..., R]:
    @wraps(view)
    def wrapper(*args: Any, **kwargs: Any) -> R:
        token = _bearer_token()
        if token is None:
            raise Unauthorized("Authentication required")
        try:
            user_id = tokens().verify(token)
        except InvalidToken:
            raise Unauthorized("Invalid or expired token") from None
        return view(*args, user_id=user_id, **kwargs)

    return wrapper


def optional_auth[R](view: Callable[..., R]) -> Callable[..., R]:
    """A valid token attributes the request to its user; a missing or invalid
    one leaves it anonymous rather than failing a public endpoint."""

    @wraps(view)
    def wrapper(*args: Any, **kwargs: Any) -> R:
        token = _bearer_token()
        user_id = None
        if token is not None:
            try:
                user_id = tokens().verify(token)
            except InvalidToken:
                user_id = None
        return view(*args, user_id=user_id, **kwargs)

    return wrapper
