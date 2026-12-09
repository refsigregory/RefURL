"""Process configuration, read once from the environment at start-up.

Every value has a safe default for local development, and loading refuses to
start a production process that still relies on a development secret. The
shared ``DB_*`` variables from the repository's root ``.env`` work unchanged.
"""

from __future__ import annotations

import builtins
import os
import re
from collections.abc import Mapping
from dataclasses import dataclass
from urllib.parse import quote, urlsplit, urlunsplit

DEV_JWT_SECRET = "development-only-insecure-secret"  # noqa: S105 - refused outside development
MIN_PRODUCTION_SECRET_LEN = 32
ENVIRONMENTS = {
    "development": "development",
    "dev": "development",
    "local": "development",
    "test": "test",
    "testing": "test",
    "production": "production",
    "prod": "production",
}
_DURATION = re.compile(r"^(\d+)\s*([smhd]?)$")
_UNITS = {"": 1, "s": 1, "m": 60, "h": 3600, "d": 86400}


class ConfigError(ValueError):
    """A variable is missing or malformed. The process should not start."""


@dataclass(frozen=True)
class Settings:
    environment: str = "development"
    host: str = "0.0.0.0"  # noqa: S104 - a container listens on every interface
    port: int = 8080
    api_prefix: str = "/api"
    public_base_url: str = "http://localhost:8080"
    database_url: str = "postgresql+psycopg://postgres:password@localhost:5432/refurl"
    db_pool_size: int = 10
    db_pool_timeout: int = 5
    db_statement_timeout_ms: int = 10_000
    jwt_secret: str = DEV_JWT_SECRET
    jwt_ttl_seconds: int = 24 * 3600
    jwt_issuer: str = "refurl"
    jwt_audience: str = "refurl-api"
    cors_allowed_origins: tuple[str, ...] = (
        "http://localhost:3000",
        "http://localhost:3001",
        "http://localhost:5173",
    )
    rate_limit_enabled: bool = True
    rate_limit_per_minute: int = 120
    rate_limit_auth_per_minute: int = 10
    rate_limit_storage_uri: str = "memory://"
    trust_proxy: bool = False
    max_body_bytes: int = 64 * 1024
    short_code_length: int = 6
    max_url_length: int = 2048
    log_level: str = "INFO"
    log_json: bool = False

    @property
    def is_production(self) -> bool:
        return self.environment == "production"

    @property
    def redacted_database_url(self) -> str:
        parts = urlsplit(self.database_url)
        if parts.password is None:
            return self.database_url
        netloc = parts.netloc.replace(f":{parts.password}@", ":******@", 1)
        return urlunsplit(parts._replace(netloc=netloc))

    @classmethod
    def from_env(cls, env: Mapping[str, str] | None = None) -> Settings:
        source = os.environ if env is None else env
        reader = _Reader(source)

        environment_raw = reader.str("APP_ENV") or reader.str("FLASK_ENV") or "development"
        environment = ENVIRONMENTS.get(environment_raw.strip().lower())
        if environment is None:
            raise ConfigError(
                f"APP_ENV must be development, test or production, got {environment_raw!r}"
            )
        production = environment == "production"

        port = reader.int("PORT") or reader.int("APP_PORT") or 8080

        secret = reader.str("JWT_SECRET")
        if not secret:
            if production:
                raise ConfigError("JWT_SECRET is required when APP_ENV=production")
            secret = DEV_JWT_SECRET
        if production and len(secret.encode()) < MIN_PRODUCTION_SECRET_LEN:
            raise ConfigError(f"JWT_SECRET must be at least {MIN_PRODUCTION_SECRET_LEN} bytes")

        origins_raw = reader.str("CORS_ALLOWED_ORIGINS")
        if origins_raw is None:
            origins = ("https://url.ref.si",) if production else cls.cors_allowed_origins
        else:
            origins = tuple(o.strip() for o in origins_raw.split(",") if o.strip())
        if production and "*" in origins:
            raise ConfigError("CORS_ALLOWED_ORIGINS must not be a wildcard in production")

        short_code_length = reader.int("SHORT_CODE_LENGTH") or 6
        if not 4 <= short_code_length <= 10:
            raise ConfigError("SHORT_CODE_LENGTH must be between 4 and 10")

        return cls(
            environment=environment,
            host=reader.str("HOST") or cls.host,
            port=port,
            api_prefix=_normalise_prefix(reader.str("API_PREFIX") or "/api"),
            public_base_url=(reader.str("PUBLIC_BASE_URL") or f"http://localhost:{port}").rstrip(
                "/"
            ),
            database_url=_database_url(reader),
            db_pool_size=reader.int("DB_MAX_CONNECTIONS") or 10,
            db_pool_timeout=reader.int("DB_ACQUIRE_TIMEOUT_SECONDS") or 5,
            db_statement_timeout_ms=(reader.int("DB_STATEMENT_TIMEOUT_SECONDS") or 10) * 1000,
            jwt_secret=secret,
            jwt_ttl_seconds=reader.duration("JWT_EXPIRES_IN") or 24 * 3600,
            jwt_issuer=reader.str("JWT_ISSUER") or "refurl",
            jwt_audience=reader.str("JWT_AUDIENCE") or "refurl-api",
            cors_allowed_origins=origins,
            rate_limit_enabled=reader.bool("RATE_LIMIT_ENABLED", default=True),
            rate_limit_per_minute=reader.int("RATE_LIMIT_PER_MINUTE") or 120,
            rate_limit_auth_per_minute=reader.int("RATE_LIMIT_AUTH_PER_MINUTE") or 10,
            rate_limit_storage_uri=reader.str("RATE_LIMIT_STORAGE_URI") or "memory://",
            trust_proxy=reader.bool("TRUST_PROXY", default=False),
            max_body_bytes=reader.int("MAX_BODY_BYTES") or 64 * 1024,
            short_code_length=short_code_length,
            max_url_length=reader.int("MAX_URL_LENGTH") or 2048,
            log_level=(reader.str("LOG_LEVEL") or "INFO").upper(),
            log_json=reader.bool("LOG_FORMAT_JSON", default=production),
        )


class _Reader:
    # Methods named str/int/bool shadow the builtins inside the class body, so
    # annotations below spell the builtins out.
    def __init__(self, source: Mapping[str, str]) -> None:
        self._source = source

    def str(self, name: builtins.str) -> builtins.str | None:
        value = self._source.get(name)
        if value is None or not value.strip():
            return None
        return value.strip()

    def int(self, name: builtins.str) -> builtins.int | None:
        raw = self.str(name)
        if raw is None:
            return None
        try:
            value = int(raw)
        except ValueError as exc:
            raise ConfigError(f"{name} must be a whole number, got {raw!r}") from exc
        if value < 0:
            raise ConfigError(f"{name} must not be negative")
        return value

    def bool(self, name: builtins.str, *, default: builtins.bool) -> builtins.bool:
        raw = self.str(name)
        if raw is None:
            return default
        lowered = raw.lower()
        if lowered in {"1", "true", "yes", "on"}:
            return True
        if lowered in {"0", "false", "no", "off"}:
            return False
        raise ConfigError(f"{name} must be true or false, got {raw!r}")

    def duration(self, name: builtins.str) -> builtins.int | None:
        raw = self.str(name)
        if raw is None:
            return None
        return parse_duration(raw, name)


def parse_duration(raw: str, name: str = "duration") -> int:
    """Seconds from ``3600``, ``45s``, ``30m``, ``24h`` or ``7d``."""
    match = _DURATION.match(raw.strip())
    if not match or int(match.group(1)) == 0:
        raise ConfigError(f"{name} must look like 3600, 45s, 30m, 24h or 7d, got {raw!r}")
    return int(match.group(1)) * _UNITS[match.group(2)]


def _normalise_prefix(prefix: str) -> str:
    trimmed = prefix.strip().rstrip("/")
    if not trimmed:
        return ""
    return trimmed if trimmed.startswith("/") else f"/{trimmed}"


def _database_url(reader: _Reader) -> str:
    """Prefers DATABASE_URL, otherwise assembles the shared DB_* parts."""
    explicit = reader.str("DATABASE_URL")
    if explicit:
        # SQLAlchemy needs the driver named; accept the libpq spelling too.
        for prefix in ("postgres://", "postgresql://"):
            if explicit.startswith(prefix):
                return "postgresql+psycopg://" + explicit[len(prefix) :]
        return explicit

    driver = reader.str("DB_DRIVER") or "postgres"
    if driver not in {"postgres", "postgresql"}:
        raise ConfigError(f"DB_DRIVER={driver} is not supported by this backend; use postgres")

    user = quote(reader.str("DB_USER") or "postgres", safe="")
    password = quote(reader.str("DB_PASSWORD") or "password", safe="")
    host = reader.str("DB_HOST") or "localhost"
    port = reader.int("DB_PORT") or 5432
    name = quote(reader.str("DB_NAME") or "refurl", safe="")
    ssl_mode = quote(reader.str("DB_SSL_MODE") or "disable", safe="")
    return f"postgresql+psycopg://{user}:{password}@{host}:{port}/{name}?sslmode={ssl_mode}"
