"""Accounts: registration and sign-in."""

from __future__ import annotations

import logging

from sqlalchemy import select
from sqlalchemy.exc import IntegrityError

from ..errors import Conflict, Unauthorized
from ..extensions import db
from ..models import User
from ..security import TokenIssuer, hash_password, needs_rehash, verify_password
from ..validation import LoginRequest, RegisterRequest

log = logging.getLogger(__name__)

# One message for both failures, so a sign-in does not reveal which emails
# are registered.
INVALID_CREDENTIALS = "Invalid email or password"


def register(data: RegisterRequest, tokens: TokenIssuer) -> dict[str, object]:
    if db.session.scalar(select(User.id).where(User.email == data.email)) is not None:
        raise Conflict("An account with that email already exists")

    user = User(email=data.email, name=data.name, password=hash_password(data.password))
    db.session.add(user)
    try:
        db.session.commit()
    except IntegrityError:
        # Two registrations raced past the check; the unique index decided.
        db.session.rollback()
        raise Conflict("An account with that email already exists") from None

    log.info("registered a user", extra={"user_id": user.id})
    return {"user": user.to_dict(), "token": tokens.issue(user.id)}


def login(data: LoginRequest, tokens: TokenIssuer) -> dict[str, object]:
    user = db.session.scalar(select(User).where(User.email == data.email))
    # Verify against a decoy when the email is unknown, so both paths cost
    # the same and timing does not tell them apart.
    if not verify_password(user.password if user else None, data.password) or user is None:
        log.info("failed sign-in")
        raise Unauthorized(INVALID_CREDENTIALS)

    if needs_rehash(user.password):
        user.password = hash_password(data.password)
        db.session.commit()

    return {"user": user.to_dict(), "token": tokens.issue(user.id)}
