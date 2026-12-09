"""Fixtures: the real application over an in-memory SQLite database, so the
whole HTTP surface can be tested without a server. The conformance suite in
tests/conformance covers the same contract against Postgres."""

from __future__ import annotations

from collections.abc import Iterator
from dataclasses import replace

import pytest
from flask import Flask
from flask.testing import FlaskClient

from refurl import create_app
from refurl.config import Settings
from refurl.extensions import db

PASSWORD = "Corr3ct-Horse-Battery!"


@pytest.fixture
def settings() -> Settings:
    return replace(
        Settings(),
        environment="test",
        database_url="sqlite://",
        jwt_secret="test-secret-that-is-long-enough-for-hs256-x",
        rate_limit_enabled=False,
        public_base_url="http://short.test",
        log_level="WARNING",
    )


@pytest.fixture
def app(settings: Settings) -> Iterator[Flask]:
    application = create_app(settings, TESTING=True)
    with application.app_context():
        db.create_all()
        yield application
        db.session.remove()
        db.drop_all()


@pytest.fixture
def client(app: Flask) -> FlaskClient:
    return app.test_client()


class Api:
    """A small helper around the test client for the JSON API."""

    def __init__(self, client: FlaskClient) -> None:
        self.client = client

    def call(self, method: str, path: str, *, token: str | None = None, **kwargs: object):  # type: ignore[no-untyped-def]
        headers = {"Authorization": f"Bearer {token}"} if token else {}
        return self.client.open(f"/api{path}", method=method, headers=headers, **kwargs)

    def register(self, email: str, name: str = "Test User") -> str:
        response = self.call(
            "POST", "/auth/register", json={"name": name, "email": email, "password": PASSWORD}
        )
        assert response.status_code == 201, response.get_data(as_text=True)
        return str(response.json["data"]["token"])  # type: ignore[index]


@pytest.fixture
def api(client: FlaskClient) -> Api:
    return Api(client)
