"""ORM mappings onto the shared schema.

The schema belongs to the Atlas migrations in ``database/``; these classes
describe it and never create or alter it in a real database. Identifiers are
``bigint`` in Postgres and fall back to ``INTEGER`` on SQLite, where only that
type auto-increments, so the unit tests can run without a server.
"""

from __future__ import annotations

from datetime import datetime

from sqlalchemy import BigInteger, DateTime, ForeignKey, Integer, String, Text, func
from sqlalchemy.orm import Mapped, mapped_column

from .extensions import db

BigId = BigInteger().with_variant(Integer(), "sqlite")


class User(db.Model):  # type: ignore[name-defined,misc]
    __tablename__ = "users"

    id: Mapped[int] = mapped_column(BigId, primary_key=True)
    email: Mapped[str] = mapped_column(String(255), unique=True)
    password: Mapped[str] = mapped_column(String(255))
    name: Mapped[str] = mapped_column(String(255))
    created_at: Mapped[datetime] = mapped_column(DateTime, server_default=func.now())
    updated_at: Mapped[datetime] = mapped_column(
        DateTime, server_default=func.now(), onupdate=func.now()
    )

    def to_dict(self) -> dict[str, object]:
        # Never the password hash: the contract forbids it in any response.
        return {"id": self.id, "email": self.email, "name": self.name}


class Url(db.Model):  # type: ignore[name-defined,misc]
    __tablename__ = "urls"

    id: Mapped[int] = mapped_column(BigId, primary_key=True)
    owner: Mapped[int | None] = mapped_column(
        BigId, ForeignKey("users.id", ondelete="SET NULL"), nullable=True
    )
    original_url: Mapped[str] = mapped_column(Text)
    short_code: Mapped[str] = mapped_column(String(10), unique=True)
    title: Mapped[str | None] = mapped_column(String(255), nullable=True)
    clicks: Mapped[int] = mapped_column(BigInteger, default=0, server_default="0")
    created_at: Mapped[datetime] = mapped_column(DateTime, server_default=func.now())
    clicks_at: Mapped[datetime] = mapped_column(DateTime, server_default=func.now())


class AppConfig(db.Model):  # type: ignore[name-defined,misc]
    """The ``configs`` table: read-only settings seeded for display."""

    __tablename__ = "configs"

    id: Mapped[int] = mapped_column(BigId, primary_key=True)
    name: Mapped[str] = mapped_column("CONFIG_NAME", String(255), unique=True)
    value: Mapped[str] = mapped_column("CONFIG_VALUE", String(255))
