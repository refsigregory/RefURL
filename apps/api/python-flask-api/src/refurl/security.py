"""Password hashing, bearer tokens and short-code generation."""

from __future__ import annotations

import secrets
import string
import time
import uuid
from dataclasses import dataclass
from functools import cached_property

import jwt
from argon2 import PasswordHasher
from argon2.exceptions import InvalidHashError, VerificationError, VerifyMismatchError

# Argon2id at the OWASP baseline: 19 MiB, two passes, one lane.
_hasher = PasswordHasher(time_cost=2, memory_cost=19 * 1024, parallelism=1)

# Generated codes use case-sensitive alphanumerics: six characters give about
# 5.7e10 possibilities, so a collision needs a retry rather than a plan. A
# vanity code may also use - and _, but generated ones get read aloud.
SHORT_CODE_ALPHABET = string.ascii_letters + string.digits


def hash_password(password: str) -> str:
    return _hasher.hash(password)


class _Decoy:
    """A hash to verify against when an email is unknown, so a failed sign-in
    takes as long either way and timing does not reveal who is registered."""

    @cached_property
    def value(self) -> str:
        return _hasher.hash(secrets.token_urlsafe(24))


_decoy = _Decoy()


def verify_password(stored_hash: str | None, password: str) -> bool:
    """True when ``password`` matches. Malformed stored values, such as the
    seed's placeholder, never match and never raise."""
    try:
        return _hasher.verify(stored_hash or _decoy.value, password) and stored_hash is not None
    except (VerifyMismatchError, VerificationError, InvalidHashError):
        return False


def needs_rehash(stored_hash: str) -> bool:
    try:
        return _hasher.check_needs_rehash(stored_hash)
    except InvalidHashError:
        return True


def generate_short_code(length: int) -> str:
    return "".join(secrets.choice(SHORT_CODE_ALPHABET) for _ in range(length))


class InvalidToken(Exception):
    pass


@dataclass(frozen=True)
class TokenIssuer:
    """HS256 tokens carrying ``sub``, ``iss``, ``aud``, ``iat``, ``exp`` and
    ``jti``, all of which are required and verified."""

    secret: str
    issuer: str
    audience: str
    ttl_seconds: int

    def issue(self, user_id: int) -> str:
        now = int(time.time())
        claims = {
            "sub": str(user_id),
            "iss": self.issuer,
            "aud": self.audience,
            "iat": now,
            "exp": now + self.ttl_seconds,
            "jti": uuid.uuid4().hex,
        }
        return jwt.encode(claims, self.secret, algorithm="HS256")

    def verify(self, token: str) -> int:
        """Returns the user id, or raises ``InvalidToken``."""
        try:
            claims = jwt.decode(
                token,
                self.secret,
                # Pinning the algorithm refuses alg=none and key confusion.
                algorithms=["HS256"],
                audience=self.audience,
                issuer=self.issuer,
                options={"require": ["sub", "iss", "aud", "iat", "exp", "jti"]},
                leeway=30,
            )
            user_id = int(claims["sub"])
        except (jwt.PyJWTError, ValueError, TypeError) as exc:
            raise InvalidToken(str(exc)) from exc
        if user_id < 1:
            raise InvalidToken("sub must be a positive id")
        return user_id
