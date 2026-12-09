"""Password hashing, bearer tokens and short-code generation.

New passwords are hashed with Argon2id, as the Rust backend does. Hashes
written by the Go, Express and Java backends are bcrypt; those are verified
too and left as they are, so an account keeps working on every backend that
shares the database.
"""

from __future__ import annotations

import secrets
import string
import time
import uuid
from dataclasses import dataclass
from functools import cached_property

import bcrypt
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


def _is_bcrypt(stored_hash: str) -> bool:
    return stored_hash.startswith(("$2a$", "$2b$", "$2y$"))


def verify_password(stored_hash: str | None, password: str) -> bool:
    """True when ``password`` matches. Malformed stored values, such as the
    seed's placeholder, never match and never raise."""
    if stored_hash is not None and _is_bcrypt(stored_hash):
        try:
            return bcrypt.checkpw(password.encode(), stored_hash.encode())
        except ValueError:
            # bcrypt reads at most 72 bytes and refuses longer input.
            return False
    try:
        return _hasher.verify(stored_hash or _decoy.value, password) and stored_hash is not None
    except (VerifyMismatchError, VerificationError, InvalidHashError):
        return False


def needs_rehash(stored_hash: str) -> bool:
    """True for an Argon2 hash made with older parameters. A bcrypt hash is
    kept, because the other backends can only read bcrypt."""
    if _is_bcrypt(stored_hash):
        return False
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
