from __future__ import annotations

from flask import Blueprint, Response, current_app, jsonify

from ..extensions import limiter
from ..services import health

bp = Blueprint("health", __name__, url_prefix="/health")


def _respond(body: dict[str, object], healthy: bool) -> tuple[Response, int]:
    # Unwrapped, unlike every other endpoint, so probes can read it directly.
    response = jsonify(body)
    response.headers["Cache-Control"] = "no-store"
    return response, 200 if healthy else 503


@bp.get("")
@limiter.exempt
def get_health() -> tuple[Response, int]:
    return _respond(*health.snapshot())


@bp.get("/detailed")
def get_detailed_health() -> tuple[Response, int]:
    settings = current_app.extensions["refurl.settings"]
    return _respond(*health.detailed(current_app.config["VERSION"], settings.environment))
