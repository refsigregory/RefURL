"""The HTTP surface end to end: status codes, the envelope, ownership and
the headers every response carries."""

from __future__ import annotations

from dataclasses import replace

from flask.testing import FlaskClient

from refurl import create_app
from refurl.config import Settings
from refurl.extensions import db
from refurl.models import Url

from .conftest import PASSWORD, Api


def test_health_is_unwrapped_and_healthy(api: Api) -> None:
    response = api.call("GET", "/health")
    assert response.status_code == 200
    assert response.json["status"] == "healthy"
    assert response.json["database"]["status"] == "connected"
    assert "success" not in response.json


def test_detailed_health_adds_counters(api: Api) -> None:
    response = api.call("GET", "/health/detailed")
    assert response.status_code == 200
    assert response.json["stats"] == {"users": 0, "urls": 0, "clicks": 0}


def test_register_login_and_no_password_in_responses(api: Api) -> None:
    created = api.call(
        "POST",
        "/auth/register",
        json={"name": "Ada", "email": "Ada@Example.com", "password": PASSWORD},
    )
    assert created.status_code == 201
    user = created.json["data"]["user"]
    assert user == {"id": user["id"], "email": "ada@example.com", "name": "Ada"}

    login = api.call("POST", "/auth/login", json={"email": "ada@example.com", "password": PASSWORD})
    assert login.status_code == 200
    assert "password" not in login.get_data(as_text=True)


def test_register_refuses_a_duplicate_email(api: Api) -> None:
    api.register("dup@example.com")
    response = api.call(
        "POST",
        "/auth/register",
        json={"name": "X", "email": "DUP@example.com", "password": PASSWORD},
    )
    assert response.status_code == 409
    assert response.json["error"]["code"] == "conflict"


def test_register_reports_every_invalid_field(api: Api) -> None:
    response = api.call("POST", "/auth/register", json={"name": "", "email": "x", "password": 1})
    assert response.status_code == 422
    fields = {detail["field"] for detail in response.json["error"]["details"]}
    assert fields == {"name", "email", "password"}


def test_login_failures_share_one_message(api: Api) -> None:
    api.register("known@example.com")
    wrong = api.call("POST", "/auth/login", json={"email": "known@example.com", "password": "nope"})
    unknown = api.call(
        "POST", "/auth/login", json={"email": "ghost@example.com", "password": PASSWORD}
    )
    assert wrong.status_code == unknown.status_code == 401
    assert wrong.json["error"]["message"] == unknown.json["error"]["message"]


def test_urls_need_a_valid_token(api: Api) -> None:
    assert api.call("GET", "/urls").status_code == 401
    assert api.call("GET", "/urls", token="forged.token.value").status_code == 401


def test_creates_lists_updates_and_deletes_a_link(api: Api) -> None:
    token = api.register("owner@example.com")
    created = api.call(
        "POST", "/urls", token=token, json={"original_url": "https://example.com", "title": "Ex"}
    )
    assert created.status_code == 201
    link = created.json["data"]
    assert len(link["short_code"]) == 6
    assert link["short_url"] == f"http://short.test/api/urls/go/{link['short_code']}"
    assert link["clicks"] == 0

    listed = api.call("GET", "/urls", token=token)
    assert [item["id"] for item in listed.json["data"]] == [link["id"]]

    updated = api.call(
        "PUT", f"/urls/{link['id']}", token=token, json={"title": "New", "short_code": "fresh1"}
    )
    assert updated.status_code == 200
    assert updated.json["data"]["title"] == "New"
    assert updated.json["data"]["short_code"] == "fresh1"
    assert updated.json["data"]["original_url"] == "https://example.com"

    assert api.call("DELETE", f"/urls/{link['id']}", token=token).status_code == 200
    assert api.call("GET", f"/urls/{link['id']}", token=token).status_code == 404


def test_update_needs_a_change(api: Api) -> None:
    token = api.register("noop@example.com")
    link = api.call("POST", "/urls", token=token, json={"original_url": "https://a.example"})
    response = api.call("PUT", f"/urls/{link.json['data']['id']}", token=token, json={})
    assert response.status_code == 422


def test_another_users_link_is_not_found(api: Api) -> None:
    alice = api.register("alice@example.com")
    bob = api.register("bob@example.com")
    link_id = api.call(
        "POST", "/urls", token=alice, json={"original_url": "https://a.example"}
    ).json["data"]["id"]

    assert api.call("GET", f"/urls/{link_id}", token=bob).status_code == 404
    hijack = api.call("PUT", f"/urls/{link_id}", token=bob, json={"title": "Hijacked"})
    assert hijack.status_code == 404
    assert api.call("DELETE", f"/urls/{link_id}", token=bob).status_code == 404
    assert api.call("GET", f"/urls/{link_id}", token=alice).json["data"]["title"] is None


def test_huge_ids_are_not_found(api: Api) -> None:
    token = api.register("big@example.com")
    assert api.call("GET", f"/urls/{2**70}", token=token).status_code == 404


def test_short_code_conflicts(api: Api) -> None:
    token = api.register("codes@example.com")
    first = api.call(
        "POST",
        "/urls",
        token=token,
        json={"original_url": "https://a.example", "short_code": "mine"},
    )
    assert first.status_code == 201
    again = api.call(
        "POST", "/urls/shorten", json={"original_url": "https://b.example", "short_code": "mine"}
    )
    assert again.status_code == 409


def test_rejects_unsafe_urls_and_bad_bodies(api: Api) -> None:
    token = api.register("unsafe@example.com")
    for unsafe in ["javascript:alert(1)", "not a url", "ftp://example.com/file"]:
        response = api.call("POST", "/urls", token=token, json={"original_url": unsafe})
        assert response.status_code == 422, unsafe
    broken = api.call(
        "POST",
        "/urls",
        token=token,
        data='{"original_url":',
        content_type="application/json",
    )
    assert broken.status_code == 400
    not_json = api.call("POST", "/urls", token=token, data="original_url=x")
    assert not_json.status_code == 400
    array = api.call("POST", "/urls", token=token, json=["https://a.example"])
    assert array.status_code == 400


def test_public_shortening_is_attributed_when_signed_in(api: Api) -> None:
    anonymous = api.call("POST", "/urls/shorten", json={"original_url": "https://a.example"})
    assert anonymous.status_code == 201

    token = api.register("public@example.com")
    signed_in = api.call(
        "POST", "/urls/shorten", token=token, json={"original_url": "https://b.example"}
    )
    assert signed_in.status_code == 201
    assert [u["id"] for u in api.call("GET", "/urls", token=token).json["data"]] == [
        signed_in.json["data"]["id"]
    ]


def test_redirect_counts_clicks_and_is_not_cached(api: Api) -> None:
    created = api.call(
        "POST",
        "/urls/shorten",
        json={"original_url": "https://example.com/x?y=1", "short_code": "hop1"},
    )
    response = api.call("GET", "/urls/go/hop1")
    assert response.status_code == 302
    assert response.headers["Location"] == "https://example.com/x?y=1"
    assert response.headers["Cache-Control"] == "no-store"
    assert response.headers["Referrer-Policy"] == "no-referrer"
    assert db.session.get(Url, created.json["data"]["id"]).clicks == 1


def test_redirect_refuses_unsafe_stored_urls(api: Api) -> None:
    db.session.add(Url(original_url="javascript:alert(1)", short_code="evil1"))
    db.session.commit()
    assert api.call("GET", "/urls/go/evil1").status_code == 400
    assert api.call("GET", "/urls/go/nope404").status_code == 404
    assert api.call("GET", "/urls/go/..%2F..").status_code == 404


def test_platform_headers_and_errors(client: FlaskClient) -> None:
    missing = client.get("/api/definitely-not-a-route")
    assert missing.status_code == 404
    assert missing.json["success"] is False
    assert missing.headers["X-Content-Type-Options"] == "nosniff"
    assert missing.headers["X-Frame-Options"] == "DENY"
    assert missing.headers["X-Request-ID"]

    wrong_method = client.delete("/api/health")
    assert wrong_method.status_code == 405
    assert wrong_method.json["error"]["code"] == "method_not_allowed"

    echoed = client.get("/api/health", headers={"X-Request-ID": "abc-123"})
    assert echoed.headers["X-Request-ID"] == "abc-123"
    unsafe = client.get("/api/health", headers={"X-Request-ID": "<script>" + "a" * 200})
    assert unsafe.headers["X-Request-ID"].isalnum()


def test_body_size_is_capped(api: Api) -> None:
    response = api.call(
        "POST", "/urls/shorten", json={"original_url": "https://a.example/" + "a" * 70_000}
    )
    assert response.status_code == 413
    assert response.json["error"]["code"] == "payload_too_large"


def test_cors_allows_only_listed_origins(client: FlaskClient) -> None:
    allowed = client.get("/api/health", headers={"Origin": "http://localhost:5173"})
    assert allowed.headers["Access-Control-Allow-Origin"] == "http://localhost:5173"
    denied = client.get("/api/health", headers={"Origin": "https://evil.example"})
    assert "Access-Control-Allow-Origin" not in denied.headers


def test_auth_is_rate_limited(settings: Settings) -> None:
    limited = replace(settings, rate_limit_enabled=True, rate_limit_auth_per_minute=2)
    app = create_app(limited, TESTING=True)
    with app.app_context():
        db.create_all()
        client = app.test_client()
        body = {"email": "x@example.com", "password": "whatever-password"}
        statuses = [client.post("/api/auth/login", json=body).status_code for _ in range(3)]
        assert statuses == [401, 401, 429]
        last = client.post("/api/auth/login", json=body)
        assert last.json["error"]["code"] == "rate_limited"
        assert "Retry-After" in last.headers
        db.drop_all()
