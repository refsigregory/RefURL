from __future__ import annotations

from flask import Blueprint, Response, current_app

from ..auth import optional_auth, require_auth
from ..responses import success
from ..services import urls as service
from ..services.urls import LinkSettings
from ..validation import CreateUrlRequest, UpdateUrlRequest, parse_body

bp = Blueprint("urls", __name__, url_prefix="/urls")


def _settings() -> LinkSettings:
    settings: LinkSettings = current_app.extensions["refurl.links"]
    return settings


def _created(user_id: int | None) -> tuple[Response, int]:
    settings = _settings()
    data = parse_body(CreateUrlRequest, max_url_length=settings.max_url_length)
    url = service.create(user_id, data, settings)
    return success(service.serialize(url, settings), "URL created successfully", 201)


@bp.post("/shorten")
@optional_auth
def shorten_url(user_id: int | None) -> tuple[Response, int]:
    return _created(user_id)


@bp.post("")
@require_auth
def create_url(user_id: int) -> tuple[Response, int]:
    return _created(user_id)


@bp.get("")
@require_auth
def list_urls(user_id: int) -> tuple[Response, int]:
    settings = _settings()
    urls = service.list_for_owner(user_id)
    return success([service.serialize(url, settings) for url in urls])


@bp.get("/<int:url_id>")
@require_auth
def get_url(url_id: int, user_id: int) -> tuple[Response, int]:
    url = service.get_for_owner(user_id, url_id)
    return success(service.serialize(url, _settings()))


@bp.put("/<int:url_id>")
@require_auth
def update_url(url_id: int, user_id: int) -> tuple[Response, int]:
    settings = _settings()
    data = parse_body(UpdateUrlRequest, max_url_length=settings.max_url_length)
    url = service.update_for_owner(user_id, url_id, data)
    return success(service.serialize(url, settings), "URL updated successfully")


@bp.delete("/<int:url_id>")
@require_auth
def delete_url(url_id: int, user_id: int) -> tuple[Response, int]:
    service.delete_for_owner(user_id, url_id)
    return success(message="URL deleted successfully")


@bp.get("/go/<string:short_code>")
def follow_url(short_code: str) -> Response:
    location = service.follow(short_code, _settings().max_url_length)
    # 302, not 301: a permanent redirect is cached, after which clicks stop
    # counting and an edited link no longer takes effect.
    response = Response(status=302)
    response.headers["Location"] = location
    response.headers["Cache-Control"] = "no-store"
    # The destination does not learn the short code.
    response.headers["Referrer-Policy"] = "no-referrer"
    return response
