"""Liveness, readiness and a few counters for operators."""

from __future__ import annotations

import logging
import time
from datetime import UTC, datetime

from sqlalchemy import func, select, text
from sqlalchemy.exc import SQLAlchemyError

from ..extensions import db
from ..models import AppConfig, Url, User

log = logging.getLogger(__name__)

_STARTED = time.monotonic()


def _now() -> str:
    return datetime.now(UTC).isoformat().replace("+00:00", "Z")


def _ping() -> tuple[bool, float]:
    started = time.perf_counter()
    try:
        db.session.execute(text("SELECT 1"))
    except SQLAlchemyError:
        log.exception("database health check failed")
        db.session.rollback()
        return False, 0.0
    return True, round((time.perf_counter() - started) * 1000, 2)


def snapshot() -> tuple[dict[str, object], bool]:
    connected, latency_ms = _ping()
    body: dict[str, object] = {
        "status": "healthy" if connected else "unhealthy",
        "timestamp": _now(),
        "uptime_seconds": int(time.monotonic() - _STARTED),
        "database": {
            "status": "connected" if connected else "disconnected",
            "latency_ms": latency_ms,
        },
    }
    return body, connected


def detailed(version: str, environment: str) -> tuple[dict[str, object], bool]:
    body, healthy = snapshot()
    body["version"] = version
    body["environment"] = environment
    if healthy:
        try:
            body["stats"] = {
                "users": db.session.scalar(select(func.count()).select_from(User)),
                "urls": db.session.scalar(select(func.count()).select_from(Url)),
                "clicks": int(
                    db.session.scalar(select(func.coalesce(func.sum(Url.clicks), 0))) or 0
                ),
            }
            body["configs"] = {
                row.name: row.value for row in db.session.scalars(select(AppConfig)).all()
            }
        except SQLAlchemyError:
            log.exception("could not read health counters")
            db.session.rollback()
    return body, healthy
