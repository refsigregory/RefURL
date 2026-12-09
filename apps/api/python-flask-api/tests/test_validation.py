from __future__ import annotations

import pytest

from refurl.validation import (
    check_email,
    check_password,
    check_redirect_url,
    check_short_code,
)


@pytest.mark.parametrize(
    "value", ["refsi@refsi.si", "admin@url.ref.si", "first.last+tag@example.co.uk"]
)
def test_accepts_ordinary_emails(value: str) -> None:
    assert check_email(value) == value.lower()


def test_lowercases_emails() -> None:
    assert check_email("  Ada@Example.COM ") == "ada@example.com"


@pytest.mark.parametrize(
    "value",
    [
        "",
        "   ",
        "no-at-sign",
        "@example.com",
        "user@",
        "user@localhost",
        "two@at@example.com",
        "user name@example.com",
    ],
)
def test_rejects_malformed_emails(value: str) -> None:
    with pytest.raises(ValueError, match=r"."):
        check_email(value)


@pytest.mark.parametrize(
    "value",
    [
        "javascript:alert(document.domain)",
        "data:text/html;base64,PHNjcmlwdD4=",
        "file:///etc/passwd",
        "ftp://example.com/x",
        "//example.com",
        "/relative",
        "not a url",
        "https://user:secret@example.com",
        "https://",
        "http://example.com:99999",
    ],
)
def test_rejects_unsafe_redirect_targets(value: str) -> None:
    with pytest.raises(ValueError, match=r"."):
        check_redirect_url(value)


@pytest.mark.parametrize(
    "value",
    ["https://ref.si", "http://example.com/a?b=c#d", "HTTPS://EXAMPLE.COM", "https://[::1]:8443/"],
)
def test_accepts_http_and_https(value: str) -> None:
    assert check_redirect_url(value) == value


def test_limits_url_length() -> None:
    with pytest.raises(ValueError, match="at most 30"):
        check_redirect_url("https://example.com/" + "a" * 20, max_len=30)


@pytest.mark.parametrize("value", ["abcd", "A1_-", "abcdefghij"])
def test_accepts_short_codes(value: str) -> None:
    assert check_short_code(value) == value


@pytest.mark.parametrize(
    "value", ["abc", "abcdefghijk", "a/b/c", "a.bcd", "héllo", "health", "API"]
)
def test_rejects_short_codes(value: str) -> None:
    with pytest.raises(ValueError, match=r"."):
        check_short_code(value)


def test_password_length_is_the_rule() -> None:
    assert check_password("x" * 12)
    with pytest.raises(ValueError, match="at least 12"):
        check_password("x" * 11)
    with pytest.raises(ValueError, match="at most 256"):
        check_password("x" * 257)
