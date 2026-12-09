"""The success half of the shared envelope."""

from __future__ import annotations

from flask import Response, jsonify


def success(
    data: object = None, message: str | None = None, status: int = 200
) -> tuple[Response, int]:
    body: dict[str, object] = {"success": True}
    if message:
        body["message"] = message
    if data is not None:
        body["data"] = data
    return jsonify(body), status
