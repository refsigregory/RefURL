"""Extension instances, bound to an application in ``create_app``."""

from __future__ import annotations

from flask_limiter import Limiter
from flask_limiter.util import get_remote_address
from flask_sqlalchemy import SQLAlchemy
from sqlalchemy.orm import DeclarativeBase


class Base(DeclarativeBase):
    pass


db = SQLAlchemy(model_class=Base)

# Keyed on the client address. Behind a proxy, ProxyFix (TRUST_PROXY=true)
# makes that the forwarded address; otherwise X-Forwarded-For is ignored, so
# a client cannot spoof it to dodge the limit.
limiter = Limiter(key_func=get_remote_address, headers_enabled=True)
