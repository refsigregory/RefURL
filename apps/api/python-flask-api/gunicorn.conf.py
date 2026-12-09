"""Gunicorn settings, read from the same environment as the application.

gunicorn -c gunicorn.conf.py "refurl:create_app()"
"""

import multiprocessing
import os

_host = os.environ.get("HOST", "0.0.0.0")  # noqa: S104 - a container listens on every interface
_port = os.environ.get("PORT") or os.environ.get("APP_PORT") or "8080"

bind = f"{_host}:{_port}"
workers = int(os.environ.get("WEB_CONCURRENCY", min(multiprocessing.cpu_count() * 2 + 1, 8)))
threads = int(os.environ.get("GUNICORN_THREADS", "2"))
timeout = int(os.environ.get("REQUEST_TIMEOUT_SECONDS", "15"))
graceful_timeout = 20
keepalive = 5
# Recycle workers now and then, so a slow leak cannot grow without bound.
max_requests = 2000
max_requests_jitter = 200
# Fail at start-up, in the master, rather than once per worker.
preload_app = True
accesslog = None  # the application logs each request itself
errorlog = "-"
forwarded_allow_ips = os.environ.get("FORWARDED_ALLOW_IPS", "127.0.0.1")
