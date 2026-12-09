"""HTTP routes, one blueprint per resource."""

from __future__ import annotations

from flask import Flask

from .auth import bp as auth_bp
from .health import bp as health_bp
from .urls import bp as urls_bp


def register_blueprints(app: Flask, prefix: str) -> None:
    for blueprint in (health_bp, auth_bp, urls_bp):
        app.register_blueprint(blueprint, url_prefix=f"{prefix}{blueprint.url_prefix}")
