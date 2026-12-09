# PHP Laravel Backend

RefURL's PHP backend: Laravel 13 on PHP 8.3, Eloquent against the shared
Postgres schema, form requests for validation, a stateless JWT request guard,
Argon2id passwords and the framework's rate limiter and CORS. It serves the
shared API contract
([`shared/contract/openapi.yaml`](../../../shared/contract/openapi.yaml)), so
the React app works against it with no change beyond `VITE_API_URL`.

## Prerequisites

- PHP 8.3 or later with `pdo_pgsql` and `mbstring` (`pdo_sqlite` for the tests)
- Composer 2
- PostgreSQL
- Atlas CLI, for the shared migrations

## Setup

1. Install the locked dependencies:

   ```bash
   composer install
   ```

2. Configure the environment. The variable names are the ones every RefURL
   backend shares, so the root `.env` works too:

   ```bash
   cp .env.example .env
   ```

3. Create the database and apply the shared migrations and seeds, from the
   repository root. The schema belongs to those Atlas migrations, so this app
   ships none of its own:

   ```bash
   bash shared/scripts/init-db.sh
   ```

4. Run it:

   ```bash
   make run    # php artisan serve on PORT (8080)
   ```

   The API is mounted under `API_PREFIX` (`/api`). In production, serve
   `public/` with PHP-FPM behind nginx (or FrankenPHP / Octane) and run
   `php artisan config:cache route:cache` on deploy.

The seeded users have no usable password: the seed stores the literal string
`dummypassword`, which is not a valid hash, so no one can sign in as them.
Register through `POST /api/auth/register` instead.

## Commands

| Command | What it does |
| --- | --- |
| `make install` | `composer install` from `composer.lock` |
| `make run` | Development server |
| `make test` | Unit and feature tests (PHPUnit, in-memory SQLite) |
| `make lint` / `make fmt` | Laravel Pint, check or fix |
| `make analyse` | PHPStan with Larastan at level 8 |
| `make audit` | `composer audit` against the locked dependencies |
| `make check` | Lint, static analysis and tests: what CI runs |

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

See [`.env.example`](./.env.example). The shared names (`DB_NAME`, `DB_USER`,
`DB_SSL_MODE`, `DATABASE_URL`) come first; Laravel's own (`DB_DATABASE`,
`DB_USERNAME`, `DB_URL`) still work.

| Variable | Default | Notes |
| --- | --- | --- |
| `APP_ENV` | `development` | `development`, `test` or `production` |
| `APP_DEBUG` | `false` | Refused in production |
| `API_PREFIX` | `/api` | |
| `PUBLIC_BASE_URL` | `http://localhost:$PORT` | Used to build `short_url` |
| `DATABASE_URL` | built from `DB_*` | |
| `DB_STATEMENT_TIMEOUT_SECONDS` | `10` | Set on every Postgres connection |
| `JWT_SECRET` | dev-only fallback | 32 bytes or more; **required** in production |
| `JWT_EXPIRES_IN` | `24h` | Accepts `3600`, `45s`, `30m`, `24h`, `7d` |
| `CORS_ALLOWED_ORIGINS` | the local dev origins | Comma-separated; a wildcard is refused in production |
| `RATE_LIMIT_PER_MINUTE` | `120` | Per client IP |
| `RATE_LIMIT_AUTH_PER_MINUTE` | `10` | Per client IP, for `/auth/*` |
| `CACHE_STORE` | `file` | Where rate-limit counters live; `redis` across instances |
| `TRUST_PROXY` | `false` | Honour `X-Forwarded-*`; only behind a proxy that overwrites them |
| `MAX_BODY_BYTES` | `65536` | Larger bodies answer `413` |
| `SHORT_CODE_LENGTH` | `6` | 4 to 10, the column's width |
| `MAX_URL_LENGTH` | `2048` | |
| `LOG_LEVEL` / `LOG_FORMAT_JSON` | `info` / `false` | Logs go to stderr, with the request id |

## Layout

```
app/
├── Exceptions/ApiException.php   # the error type services throw
├── Http/
│   ├── Controllers/              # health, auth, urls: thin, one service call each
│   ├── Middleware/               # security headers + request id, JSON body guard
│   ├── Requests/                 # form requests: the input rules per endpoint
│   └── Resources/                # response shapes (never the password hash)
├── Models/                       # Eloquent over the shared tables
├── Providers/AppServiceProvider  # JWT guard, rate limiters, production guard rails
├── Rules/Rules.php               # the input rules shared by every backend
├── Services/                     # auth, urls, health, hashing, tokens, codes
└── Support/Envelope.php          # the shared response envelope
bootstrap/app.php                 # routing, middleware, exception rendering
config/refurl.php                 # this API's settings, from the shared variables
routes/api.php
tests/                            # PHPUnit: Unit/ and Feature/ over SQLite
```

## Design notes

- **Separation.** A form request validates the body, the controller calls one
  service method and wraps the result in the envelope. Every decision — who
  may see a link, what a password must be, how a code is chosen — lives in a
  service.
- **Authorisation by construction.** Owner routes sit behind `auth:api`, and
  every owner query goes through `Url::ownedBy()`, so a link belonging to
  someone else answers `404`, never `403`.
- **Passwords.** Argon2id at the OWASP baseline (19 MiB, two passes), the
  format the Rust, Flask and .NET backends write. bcrypt hashes written by the
  Go, Express and Java backends are verified and kept as they are, so an
  account made there signs in here too. An unknown email is verified against
  a decoy hash, so timing does not reveal who is registered.
- **Tokens.** HS256 with `sub`, `iss`, `aud`, `iat`, `exp` and `jti`, all
  required; the algorithm is pinned, so `alg: none` and HS512 are refused. The
  guard loads the user, so a deleted account's tokens stop working.
  Production refuses to start without a real `JWT_SECRET` or with debug on.
- **Redirects.** Only `http` and `https` URLs without embedded credentials can
  be stored, and a stored URL is checked again on the way out. The click is
  counted in one `UPDATE … RETURNING`, so concurrent clicks are never lost.
  Redirects are `302` with `no-store` and `no-referrer`.
- **Everything else.** Per-IP rate limiting with a tighter budget on `/auth/*`,
  a body cap, malformed JSON answered `400` rather than read as empty, a
  statement timeout, a CORS allowlist, closed security headers, a request id
  in every response and log line, and internals never leaking into a `500`
  whatever `APP_DEBUG` says.

## Testing

```bash
make test
```

66 tests cover the input rules, tokens and hashing (including hashes written
by the other backends), and drive the application over an in-memory SQLite
database: status codes, the envelope, ownership boundaries, the redirect's
headers, CORS, the body cap and the rate limiter. The shared contract runs
against Postgres from the repository root:

```bash
bash shared/scripts/conformance.sh laravel
```
