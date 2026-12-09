from __future__ import annotations

from flask import Blueprint, Response, current_app

from ..auth import tokens
from ..extensions import limiter
from ..responses import success
from ..services import auth as service
from ..validation import LoginRequest, RegisterRequest, parse_body

bp = Blueprint("auth", __name__, url_prefix="/auth")


def _auth_limit() -> str:
    # The surface worth guessing against gets a tighter budget.
    return f"{current_app.extensions['refurl.settings'].rate_limit_auth_per_minute}/minute"


limiter.limit(_auth_limit)(bp)


@bp.post("/register")
def register() -> tuple[Response, int]:
    data = parse_body(RegisterRequest)
    return success(service.register(data, tokens()), "User registered successfully", 201)


@bp.post("/login")
def login() -> tuple[Response, int]:
    data = parse_body(LoginRequest)
    return success(service.login(data, tokens()), "Login successful")
