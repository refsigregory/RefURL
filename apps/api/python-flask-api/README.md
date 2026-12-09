# Python Flask Backend

RefURL's Python backend: Flask with an application factory and blueprints,
SQLAlchemy 2 over psycopg 3 against the shared Postgres schema, Pydantic for
request validation, Argon2id for passwords and JWT bearer tokens, served by
Gunicorn. It serves the shared API contract
([`shared/contract/openapi.yaml`](../../../shared/contract/openapi.yaml)), so
the React app works against it with no change beyond `VITE_API_URL`.

## Prerequisites

- Python 3.12 or later
- PostgreSQL
- Atlas CLI, for the shared migrations

## Setup

1. Install into a virtualenv. `requirements.txt` pins every runtime
   dependency; `requirements-dev.txt` adds the test and lint tools:

   ```bash
   make install
   ```

2. Configure the environment. The variables are read from the process
   environment, so export the root `.env` or this backend's own:

   ```bash
   cp env.example .env
   set -a; source .env; set +a
   ```

3. Create the database and apply the shared migrations and seeds, from the
   repository root:

   ```bash
   bash shared/scripts/init-db.sh
   ```

4. Run it:

   ```bash
   make dev    # Flask's reloading development server
   make run    # Gunicorn, as in production
   ```

   The server listens on `PORT` (8080 by default) and mounts the API under
   `API_PREFIX` (`/api`).

The seeded users have no usable password: the seed stores the literal string
`dummypassword`, which is not a valid hash, so no one can sign in as them.
Register through `POST /api/auth/register` instead.

## Commands

| Command | What it does |
| --- | --- |
| `make install` | Virtualenv with the pinned dependencies, package installed editable |
| `make dev` | Development server with reload |
| `make run` | Gunicorn with `gunicorn.conf.py` |
| `make test` | Unit and HTTP tests (pytest, in-memory SQLite) |
| `make lint` / `make fmt` | Ruff lint, or format and fix |
| `make typecheck` | mypy in strict mode |
| `make audit` | `pip-audit` against `requirements.txt` |
| `make check` | Format check, lint, type check and tests: what CI runs |

## API

Everything below is relative to `API_PREFIX`.

| Method | Path | Auth | Purpose |
| --- | --- | --- | --- |
| `GET` | `/health` | — | Liveness and readiness; `503` when the database is unreachable |
| `GET` | `/health/detailed` | — | Adds link counters and the stored `configs` settings |
| `POST` | `/auth/register` | — | Create an account, returns a token |
| `POST` | `/auth/login` | — | Sign in, returns a token |
| `POST` | `/urls/shorten` | optional | Create a link; attributed to the caller when a valid token is sent |
| `POST` | `/urls` | required | Create a link owned by the caller |
| `GET` | `/urls` | required | The caller's links, newest first |
| `GET` | `/urls/{id}` | required | One of the caller's links |
| `PUT` | `/urls/{id}` | required | Update `original_url`, `title` or `short_code` |
| `DELETE` | `/urls/{id}` | required | Delete one of the caller's links |
| `GET` | `/urls/go/{short_code}` | — | Record a click and redirect (`302`) |

Errors use the shared envelope, with a stable `code` and, for a failed
validation, every offending field:

```json
{
  "success": false,
  "message": "request body is invalid",
  "error": {
    "message": "request body is invalid",
    "code": "validation_error",
    "details": [{ "field": "original_url", "message": "scheme 'ftp' is not allowed, use http or https" }]
  }
}
```

## Configuration

Every variable has a development default; the shared `DB_*` names are read
when `DATABASE_URL` is unset. See [`env.example`](./env.example).

| Variable | Default | Notes |
| --- | --- | --- |
| `APP_ENV` | `development` | `development`, `test` or `production` |
| `PORT` / `APP_PORT` | `8080` | |
| `API_PREFIX` | `/api` | |
| `PUBLIC_BASE_URL` | `http://localhost:$PORT` | Used to build `short_url` |
| `DATABASE_URL` | built from `DB_*` | `postgres://` URLs are accepted |
| `DB_MAX_CONNECTIONS` | `10` | Pool size per worker process |
| `DB_STATEMENT_TIMEOUT_SECONDS` | `10` | Applied to every connection |
| `JWT_SECRET` | dev-only fallback | **Required** in production, 32 bytes or more |
| `JWT_EXPIRES_IN` | `24h` | Accepts `3600`, `45s`, `30m`, `24h`, `7d` |
| `CORS_ALLOWED_ORIGINS` | the local dev origins | Comma-separated; a wildcard is refused in production |
| `RATE_LIMIT_PER_MINUTE` | `120` | Per client IP |
| `RATE_LIMIT_AUTH_PER_MINUTE` | `10` | Per client IP, for `/auth/*` |
| `RATE_LIMIT_STORAGE_URI` | `memory://` | Use `redis://…` (and `pip install redis`) to share one budget across workers |
| `TRUST_PROXY` | `false` | Honour `X-Forwarded-*`; only behind a proxy that overwrites them |
| `MAX_BODY_BYTES` | `65536` | Larger bodies answer `413` |
| `SHORT_CODE_LENGTH` | `6` | 4 to 10, the column's width |
| `MAX_URL_LENGTH` | `2048` | |
| `WEB_CONCURRENCY` / `GUNICORN_THREADS` | CPUs×2+1 (max 8) / `2` | Gunicorn sizing |
| `REQUEST_TIMEOUT_SECONDS` | `15` | Gunicorn worker timeout |
| `LOG_LEVEL` | `INFO` | |
| `LOG_FORMAT_JSON` | on in production | One JSON object per line, with the request id |

## Layout

```
src/refurl/
├── __init__.py        # create_app: the application factory
├── config.py          # environment parsing, with production guard rails
├── extensions.py      # SQLAlchemy and the rate limiter
├── models.py          # ORM mappings onto the shared schema
├── validation.py      # request models and the input rules
├── security.py        # Argon2id, JWT, short-code generation
├── auth.py            # require_auth / optional_auth decorators
├── errors.py          # the error type and the error envelope
├── middleware.py      # request ids, access log, security headers
├── services/          # the product's rules: auth, urls, health
└── api/               # blueprints: health, auth, urls
tests/                 # pytest over the real app and an in-memory SQLite
gunicorn.conf.py       # production server settings
```

## Design notes

- **Separation.** A view parses the body into a Pydantic model, calls one
  service function and wraps the result. Every decision — who may see a link,
  what a password must be, how a code is chosen — lives in `services/`.
- **Authorisation by construction.** `require_auth` hands the signed-in user's
  id to the view as an argument, and every owner-scoped query takes it, so a
  link belonging to someone else answers `404`, never `403`.
- **Passwords.** Argon2id at the OWASP baseline (19 MiB, two passes), with
  rehash on sign-in when the parameters change. bcrypt hashes written by the
  Go, Express and Java backends are verified and kept as they are, so an
  account made there signs in here too. An unknown email is verified
  against a decoy hash, so timing does not reveal who is registered, and both
  failures return one message.
- **Tokens.** HS256 with `sub`, `iss`, `aud`, `iat`, `exp` and `jti`, all
  required and verified; the algorithm is pinned, so `alg: none` is refused.
  Production refuses to start without a real `JWT_SECRET`.
- **Redirects.** Only `http` and `https` URLs without embedded credentials can
  be stored, and a stored URL is checked again on the way out, because rows
  written by a seed or another backend have not been through these rules. The
  click is counted in one `UPDATE … RETURNING`, so concurrent clicks are never
  lost. Redirects are `302` with `no-store` and `no-referrer`.
- **Everything else.** Per-IP rate limiting with a tighter budget on `/auth/*`,
  a body cap, a statement timeout on every connection, a CORS allowlist,
  closed security headers, a request id in every response and log line, and
  internals never leaking into a `500`.

## Testing

```bash
make test
```

87 tests cover configuration, validation, hashing and tokens, and drive the
assembled application over an in-memory SQLite database: status codes, the
envelope, ownership boundaries, the redirect's headers, CORS, the body cap and
the rate limiter. The shared contract runs against Postgres from the
repository root:

```bash
bash shared/scripts/conformance.sh flask
```
