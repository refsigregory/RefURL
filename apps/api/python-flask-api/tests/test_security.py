from __future__ import annotations

import time

import bcrypt
import jwt
import pytest

from refurl.security import (
    InvalidToken,
    TokenIssuer,
    generate_short_code,
    hash_password,
    needs_rehash,
    verify_password,
)

ISSUER = TokenIssuer(secret="s" * 40, issuer="refurl", audience="refurl-api", ttl_seconds=60)


def test_hashes_with_argon2id_and_verifies() -> None:
    hashed = hash_password("Corr3ct-Horse-Battery!")
    assert hashed.startswith("$argon2id$")
    assert verify_password(hashed, "Corr3ct-Horse-Battery!")
    assert not verify_password(hashed, "wrong-password-123")
    assert not needs_rehash(hashed)


def test_never_matches_a_malformed_or_missing_hash() -> None:
    assert not verify_password("dummypassword", "dummypassword")
    assert not verify_password(None, "anything-at-all")
    assert needs_rehash("dummypassword")


def test_round_trips_a_token() -> None:
    assert ISSUER.verify(ISSUER.issue(42)) == 42


@pytest.mark.parametrize(
    "token",
    [
        "not-a-token",
        jwt.encode({"sub": "1"}, "s" * 40, algorithm="HS256"),  # missing claims
        TokenIssuer("x" * 40, "refurl", "refurl-api", 60).issue(1),  # wrong key
        TokenIssuer("s" * 40, "refurl", "another-api", 60).issue(1),  # wrong audience
        TokenIssuer("s" * 40, "someone", "refurl-api", 60).issue(1),  # wrong issuer
    ],
)
def test_rejects_bad_tokens(token: str) -> None:
    with pytest.raises(InvalidToken):
        ISSUER.verify(token)


def test_rejects_alg_none() -> None:
    now = int(time.time())
    claims = {
        "sub": "1",
        "iss": "refurl",
        "aud": "refurl-api",
        "iat": now,
        "exp": now + 60,
        "jti": "x",
    }
    token = jwt.encode(claims, key=None, algorithm="none")
    with pytest.raises(InvalidToken):
        ISSUER.verify(token)


def test_rejects_an_expired_token() -> None:
    expired = TokenIssuer("s" * 40, "refurl", "refurl-api", ttl_seconds=-120).issue(1)
    with pytest.raises(InvalidToken):
        ISSUER.verify(expired)


def test_generated_codes_are_valid_and_distinct() -> None:
    codes = {generate_short_code(6) for _ in range(1000)}
    assert len(codes) == 1000
    for code in codes:
        assert len(code) == 6
        assert code.isascii()
        assert code.isalnum()


def test_reads_bcrypt_hashes_written_by_the_other_backends() -> None:
    hashed = bcrypt.hashpw(b"Corr3ct-Horse-Battery!", bcrypt.gensalt(rounds=4)).decode()
    go_style = "$2a$" + hashed[4:]
    for stored in (hashed, go_style):
        assert verify_password(stored, "Corr3ct-Horse-Battery!")
        assert not verify_password(stored, "wrong-password-123")
        assert not needs_rehash(stored)
    assert not verify_password(hashed, "x" * 100)
