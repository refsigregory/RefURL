"""Short links. Every owner-scoped query takes the owner, so a link that
belongs to someone else is indistinguishable from one that does not exist."""

from __future__ import annotations

import logging
from collections.abc import Sequence
from dataclasses import dataclass

from sqlalchemy import delete, exists, func, select, update
from sqlalchemy.exc import IntegrityError

from ..errors import ApiError, BadRequest, Conflict, NotFound
from ..extensions import db
from ..models import Url
from ..security import generate_short_code
from ..validation import CreateUrlRequest, UpdateUrlRequest, check_redirect_url, check_short_code

log = logging.getLogger(__name__)

MAX_GENERATION_ATTEMPTS = 8
# Postgres bigint; a larger id cannot exist and must not reach the driver.
MAX_ID = 2**63 - 1
CODE_TAKEN = "That short code is already taken"


@dataclass(frozen=True)
class LinkSettings:
    public_base_url: str
    api_prefix: str
    short_code_length: int
    max_url_length: int


def serialize(url: Url, settings: LinkSettings) -> dict[str, object]:
    return {
        "id": url.id,
        "original_url": url.original_url,
        "short_code": url.short_code,
        "short_url": f"{settings.public_base_url}{settings.api_prefix}/urls/go/{url.short_code}",
        "title": url.title,
        "clicks": url.clicks,
        "created_at": url.created_at.isoformat(),
        "clicks_at": url.clicks_at.isoformat(),
    }


def create(owner: int | None, data: CreateUrlRequest, settings: LinkSettings) -> Url:
    if data.short_code is not None:
        if _code_exists(data.short_code):
            raise Conflict(CODE_TAKEN)
        code = data.short_code
    else:
        code = _free_code(settings.short_code_length)

    url = Url(owner=owner, original_url=data.original_url, short_code=code, title=data.title)
    db.session.add(url)
    _commit_or_conflict()
    db.session.refresh(url)
    log.info("created a short link", extra={"url_id": url.id, "owner": owner})
    return url


def list_for_owner(owner: int) -> Sequence[Url]:
    return db.session.scalars(
        select(Url).where(Url.owner == owner).order_by(Url.created_at.desc(), Url.id.desc())
    ).all()


def get_for_owner(owner: int, url_id: int) -> Url:
    url: Url | None = None
    if 0 < url_id <= MAX_ID:
        url = db.session.scalar(select(Url).where(Url.id == url_id, Url.owner == owner))
    if url is None:
        raise NotFound("URL not found")
    return url


def update_for_owner(owner: int, url_id: int, data: UpdateUrlRequest) -> Url:
    changes = data.changes()
    if not changes:
        raise ApiError(
            "request body is invalid",
            status=422,
            code="validation_error",
            details=[
                {
                    "field": "body",
                    "message": "must change at least one of original_url, short_code or title",
                }
            ],
        )

    url = get_for_owner(owner, url_id)
    new_code = changes.get("short_code")
    if new_code is not None and new_code != url.short_code and _code_exists(new_code):
        raise Conflict(CODE_TAKEN)

    for field, value in changes.items():
        setattr(url, field, value)
    _commit_or_conflict()
    db.session.refresh(url)
    log.info("updated a short link", extra={"url_id": url.id})
    return url


def delete_for_owner(owner: int, url_id: int) -> None:
    deleted = 0
    if 0 < url_id <= MAX_ID:
        result = db.session.execute(delete(Url).where(Url.id == url_id, Url.owner == owner))
        deleted = result.rowcount  # type: ignore[attr-defined]
        db.session.commit()
    if not deleted:
        raise NotFound("URL not found")
    log.info("deleted a short link", extra={"url_id": url_id})


def follow(code: str, max_url_length: int) -> str:
    """Counts a click and returns where to send the browser."""
    try:
        check_short_code(code)
    except ValueError:
        raise NotFound("URL not found") from None

    # One statement, so concurrent clicks are never lost to a read-modify-write.
    original_url = db.session.execute(
        update(Url)
        .where(Url.short_code == code)
        .values(clicks=Url.clicks + 1, clicks_at=func.now())
        .returning(Url.original_url)
    ).scalar_one_or_none()
    db.session.commit()

    if original_url is None:
        raise NotFound("URL not found")

    # Rows written by a seed or another backend have not been through these
    # rules, so they are checked again on the way out.
    try:
        check_redirect_url(original_url, max_url_length)
    except ValueError:
        log.warning("refused to redirect to an unsafe stored URL", extra={"short_code": code})
        raise BadRequest("This link points somewhere that cannot be followed safely") from None
    return original_url


def _code_exists(code: str) -> bool:
    return bool(db.session.scalar(select(exists().where(Url.short_code == code))))


def _free_code(length: int) -> str:
    for _ in range(MAX_GENERATION_ATTEMPTS):
        candidate = generate_short_code(length)
        try:
            check_short_code(candidate)  # never hand out a reserved word
        except ValueError:
            continue
        if not _code_exists(candidate):
            return candidate
        log.warning("generated short code collided, retrying")
    raise RuntimeError(f"no free short code in {MAX_GENERATION_ATTEMPTS} attempts")


def _commit_or_conflict() -> None:
    try:
        db.session.commit()
    except IntegrityError as exc:
        db.session.rollback()
        if "short_code" in str(exc.orig):
            raise Conflict(CODE_TAKEN) from None
        raise
