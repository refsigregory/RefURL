from __future__ import annotations

import pytest

from refurl.config import ConfigError, Settings, parse_duration


def test_defaults_work_for_development() -> None:
    settings = Settings.from_env({})
    assert settings.environment == "development"
    assert settings.port == 8080
    assert settings.api_prefix == "/api"
    assert settings.database_url.startswith("postgresql+psycopg://postgres:")


def test_assembles_the_shared_db_variables() -> None:
    settings = Settings.from_env(
        {
            "DB_HOST": "db",
            "DB_PORT": "6543",
            "DB_NAME": "refurl",
            "DB_USER": "app",
            "DB_PASSWORD": "p@ss:word",
            "DB_SSL_MODE": "require",
        }
    )
    assert settings.database_url == (
        "postgresql+psycopg://app:p%40ss%3Aword@db:6543/refurl?sslmode=require"
    )


def test_accepts_a_libpq_database_url() -> None:
    settings = Settings.from_env({"DATABASE_URL": "postgres://u:p@h:5432/d"})
    assert settings.database_url == "postgresql+psycopg://u:p@h:5432/d"


def test_redacts_the_database_password() -> None:
    settings = Settings.from_env({"DATABASE_URL": "postgres://u:s3cret@h:5432/d"})
    assert "s3cret" not in settings.redacted_database_url
    assert "******" in settings.redacted_database_url


def test_production_requires_a_real_secret() -> None:
    with pytest.raises(ConfigError, match="JWT_SECRET is required"):
        Settings.from_env({"APP_ENV": "production"})
    with pytest.raises(ConfigError, match="at least 32 bytes"):
        Settings.from_env({"APP_ENV": "production", "JWT_SECRET": "short"})


def test_production_refuses_a_wildcard_origin() -> None:
    with pytest.raises(ConfigError, match="wildcard"):
        Settings.from_env({"APP_ENV": "prod", "JWT_SECRET": "x" * 48, "CORS_ALLOWED_ORIGINS": "*"})


def test_rejects_nonsense() -> None:
    with pytest.raises(ConfigError):
        Settings.from_env({"APP_ENV": "staging"})
    with pytest.raises(ConfigError):
        Settings.from_env({"PORT": "eighty"})
    with pytest.raises(ConfigError):
        Settings.from_env({"SHORT_CODE_LENGTH": "11"})
    with pytest.raises(ConfigError):
        Settings.from_env({"DB_DRIVER": "mysql"})


@pytest.mark.parametrize(
    ("raw", "seconds"), [("45s", 45), ("30m", 1800), ("24h", 86400), ("7d", 604800), ("3600", 3600)]
)
def test_parses_durations(raw: str, seconds: int) -> None:
    assert parse_duration(raw) == seconds


@pytest.mark.parametrize("raw", ["", "soon", "-1h", "0"])
def test_rejects_bad_durations(raw: str) -> None:
    with pytest.raises(ConfigError):
        parse_duration(raw)


def test_normalises_the_prefix() -> None:
    assert Settings.from_env({"API_PREFIX": "v1/"}).api_prefix == "/v1"
    assert Settings.from_env({"API_PREFIX": "/"}).api_prefix == ""
