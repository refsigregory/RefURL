"""RefURL's Flask backend.

``create_app`` is the application factory: ``gunicorn "refurl:create_app()"``
in production, ``flask --app refurl run`` in development.
"""

from __future__ import annotations

from typing import Any

from flask import Flask
from flask_cors import CORS
from werkzeug.middleware.proxy_fix import ProxyFix

from .api import register_blueprints
from .config import Settings
from .errors import register_error_handlers
from .extensions import db, limiter
from .logging_setup import configure_logging
from .middleware import register_middleware
from .security import TokenIssuer
from .services.urls import LinkSettings

__version__ = "1.0.0"


def create_app(settings: Settings | None = None, **overrides: Any) -> Flask:
    settings = settings or Settings.from_env()
    configure_logging(settings.log_level, settings.log_json)

    app = Flask(__name__)
    postgres = settings.database_url.startswith("postgresql")
    app.config.update(
        VERSION=__version__,
        SQLALCHEMY_DATABASE_URI=settings.database_url,
        SQLALCHEMY_ENGINE_OPTIONS=_engine_options(settings) if postgres else {},
        MAX_CONTENT_LENGTH=settings.max_body_bytes,
        JSON_SORT_KEYS=False,
        RATELIMIT_ENABLED=settings.rate_limit_enabled,
        RATELIMIT_STORAGE_URI=settings.rate_limit_storage_uri,
        RATELIMIT_DEFAULT=f"{settings.rate_limit_per_minute}/minute",
        RATELIMIT_HEADERS_ENABLED=True,
    )
    app.config.update(overrides)
    app.json.sort_keys = False  # type: ignore[attr-defined]
    app.url_map.strict_slashes = False

    if settings.trust_proxy:
        # Only behind a proxy that overwrites X-Forwarded-For; otherwise a
        # client could pick its own address and dodge the rate limiter.
        app.wsgi_app = ProxyFix(app.wsgi_app, x_for=1, x_proto=1, x_host=1)  # type: ignore[method-assign]

    app.extensions["refurl.settings"] = settings
    app.extensions["refurl.tokens"] = TokenIssuer(
        secret=settings.jwt_secret,
        issuer=settings.jwt_issuer,
        audience=settings.jwt_audience,
        ttl_seconds=settings.jwt_ttl_seconds,
    )
    app.extensions["refurl.links"] = LinkSettings(
        public_base_url=settings.public_base_url,
        api_prefix=settings.api_prefix,
        short_code_length=settings.short_code_length,
        max_url_length=settings.max_url_length,
    )

    db.init_app(app)
    limiter.init_app(app)
    CORS(
        app,
        resources={rf"{settings.api_prefix}/*": {"origins": list(settings.cors_allowed_origins)}},
        allow_headers=["Authorization", "Content-Type", "X-Request-ID"],
        expose_headers=["X-Request-ID"],
        max_age=600,
        always_send=False,
    )

    register_middleware(app, production=settings.is_production)
    register_error_handlers(app)
    register_blueprints(app, settings.api_prefix)
    return app


def _engine_options(settings: Settings) -> dict[str, Any]:
    return {
        "pool_size": settings.db_pool_size,
        "max_overflow": 0,
        "pool_timeout": settings.db_pool_timeout,
        "pool_pre_ping": True,
        "pool_recycle": 1800,
        # One slow query cannot hold a pool connection indefinitely.
        "connect_args": {"options": f"-c statement_timeout={settings.db_statement_timeout_ms}"},
    }
