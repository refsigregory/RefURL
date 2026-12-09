# .NET Minimal API Backend

RefURL's .NET backend: ASP.NET Core Minimal APIs on .NET 10 (LTS), EF Core
with Npgsql against the shared Postgres schema, the built-in JWT bearer
authentication, rate limiter, CORS, health checks and request timeouts. It
serves the shared API contract
([`shared/contract/openapi.yaml`](../../../shared/contract/openapi.yaml)), so
the React app works against it with no change beyond `VITE_API_URL`.

## Prerequisites

- .NET SDK 10.0
- PostgreSQL
- Atlas CLI, for the shared migrations

## Setup

1. Configure the environment. The API reads the same variable names as every
   other backend, from the process environment:

   ```bash
   cp env.example .env
   set -a; source .env; set +a
   ```

2. Create the database and apply the shared migrations and seeds, from the
   repository root:

   ```bash
   bash shared/scripts/init-db.sh
   ```

3. Run it:

   ```bash
   make run      # dotnet run
   make watch    # dotnet watch, reloads on change
   ```

   The server listens on `PORT` (8080 by default) and mounts the API under
   `API_PREFIX` (`/api`).

The seeded users have no usable password: the seed stores the literal string
`dummypassword`, which is not a valid hash, so no one can sign in as them.
Register through `POST /api/auth/register` instead.

## Commands

| Command | What it does |
| --- | --- |
| `make build` | Debug build; analyzer findings fail the build |
| `make run` / `make watch` | Run the API, or run it with reload |
| `make test` | Unit and HTTP tests (xUnit v3, in-memory SQLite) |
| `make format` / `make format-check` | `dotnet format`, or check it |
| `make audit` | Known vulnerabilities, direct and transitive |
| `make publish` | Framework-dependent release build in `./out` |
| `make check` | Format check and tests: what CI runs |

Package versions are pinned once in `Directory.Packages.props` (central
package management) and locked in `packages.lock.json`; CI restores in locked
mode.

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
| `DATABASE_URL` | built from `DB_*` | A `postgres://` URL or a key=value connection string |
| `DB_MAX_CONNECTIONS` | `10` | Pool size |
| `DB_STATEMENT_TIMEOUT_SECONDS` | `10` | Command timeout |
| `JWT_SECRET` | dev-only fallback | **Required** in production, 32 bytes or more |
| `JWT_EXPIRES_IN` | `24h` | Accepts `3600`, `45s`, `30m`, `24h`, `7d` |
| `CORS_ALLOWED_ORIGINS` | the local dev origins | Comma-separated; a wildcard is refused in production |
| `RATE_LIMIT_PER_MINUTE` | `120` | Per client IP |
| `RATE_LIMIT_AUTH_PER_MINUTE` | `10` | Per client IP, for `/auth/*` |
| `TRUST_PROXY` | `false` | Honour `X-Forwarded-For`/`-Proto`; only behind a proxy that overwrites them |
| `MAX_BODY_BYTES` | `65536` | Larger bodies answer `413` |
| `REQUEST_TIMEOUT_SECONDS` | `15` | Answers `408` past it |
| `SHORT_CODE_LENGTH` | `6` | 4 to 10, the column's width |
| `MAX_URL_LENGTH` | `2048` | |
| `LOG_FORMAT_JSON` | on in production | JSON console logs with scopes |

Log levels live in `appsettings.json`, and can be overridden from the
environment the usual way (`Logging__LogLevel__Default=Warning`).

## Layout

```
src/RefUrl.Api/
├── Program.cs              # composition root: services, middleware, routes
├── Configuration/          # environment parsing, with production guard rails
├── Data/                   # EF Core context and entities over the shared schema
├── Security/               # Argon2id/bcrypt, JWT issuing, short-code generation
├── Validation/             # request records and the input rules
├── Http/                   # the envelope, exception handler, security headers
└── Features/               # one folder per resource: endpoints + service
    ├── Auth/
    ├── Urls/
    └── Health/
tests/RefUrl.Api.Tests/     # xUnit over WebApplicationFactory and SQLite
```

## Design notes

- **Separation.** Endpoints bind a request record, call `Validate()` and one
  service method, and wrap the result. Every decision — who may see a link,
  what a password must be, how a code is chosen — lives in a service.
- **Authorisation by construction.** Owner-scoped routes sit in a group that
  requires authorisation, and every owner-scoped query takes the caller's id,
  so a link belonging to someone else answers `404`, never `403`.
- **Passwords.** Argon2id at the OWASP baseline (19 MiB, two passes), the
  format the Rust and Flask backends write. bcrypt hashes written by the Go,
  Express and Java backends are verified and kept as they are, so an account
  made there signs in here too. An unknown email is verified against a decoy
  hash, so timing does not reveal who is registered.
- **Tokens.** HS256 with `sub`, `iss`, `aud`, `iat`, `exp` and `jti`, all
  required; the algorithm is pinned, so `alg: none` and HS512 are refused.
  Production refuses to start without a real `JWT_SECRET`.
- **Redirects.** Only `http` and `https` URLs without embedded credentials can
  be stored, and a stored URL is checked again on the way out. The click is
  counted in one `UPDATE … RETURNING`, so concurrent clicks are never lost.
  Redirects are `302` with `no-store` and `no-referrer`.
- **Everything else.** Per-IP fixed-window rate limiting with a tighter budget
  on `/auth/*`, a body cap, request and command timeouts, a CORS allowlist,
  closed security headers, a request id in every response, and internals
  never leaking into a `500`. Unknown routes and wrong methods answer in the
  error envelope too.

## Testing

```bash
make test
```

87 tests cover configuration, validation, hashing (including hashes written
by the other backends) and tokens, and drive the assembled application
through `WebApplicationFactory` over an in-memory SQLite database: status
codes, the envelope, ownership boundaries, the redirect's headers, CORS and
the rate limiter. The shared contract runs against Postgres from the
repository root:

```bash
bash shared/scripts/conformance.sh dotnet
```
