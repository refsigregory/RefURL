# Rust Axum Backend

RefURL's Rust backend: Axum on Tokio, SQLx against the shared Postgres
schema, Argon2id for passwords and JWT bearer tokens. It serves the same API
contract as the Express and Go backends, so the React app works against it
with no change beyond `VITE_API_URL`.

## Prerequisites

- Rust 1.85 or later (`rustup` recommended)
- PostgreSQL
- Atlas CLI, for the shared migrations

## Setup

1. Configure environment variables. The repository's root `.env` works as is:

   ```bash
   cp ../../../env.example ../../../.env
   # or, for the variables this backend adds
   cp env.example .env
   ```

2. Create the database and apply the shared migrations and seeds, from the
   repository root:

   ```bash
   bash shared/scripts/init-db.sh
   ```

3. Run it:

   ```bash
   make run           # cargo run
   make watch         # needs cargo-watch
   ```

   The server listens on `PORT` (8080 by default) and mounts the API under
   `API_PREFIX` (`/api`).

The seeded users have no usable password: the seed stores the literal string
`dummypassword`, which is not a valid hash in any format, so no one can sign
in as them. Register through `POST /api/auth/register` instead.

## Commands

| Command | What it does |
| --- | --- |
| `make build` | Debug build |
| `make release` | Optimised build |
| `make run` | Run the server |
| `make test` | Every test, including the integration suite |
| `make lint` | `cargo clippy --all-targets -- -D warnings` |
| `make fmt` / `make fmt-check` | Format, or check formatting |
| `make audit` | `cargo audit` for advisories in the dependency tree |
| `make check` | Format check, lint and tests: what CI should run |

## API

Everything below is relative to `API_PREFIX`.

| Method | Path | Auth | Purpose |
| --- | --- | --- | --- |
| `GET` | `/health` | — | Liveness and readiness; `503` when the database is unreachable |
| `GET` | `/health/detailed` | — | Adds link counters and the stored `configs` settings |
| `POST` | `/auth/register` | — | Create an account, returns a token |
| `POST` | `/auth/login` | — | Sign in, returns a token |
| `POST` | `/urls/shorten` | optional | Create a link; attributed to the caller when a token is sent |
| `POST` | `/urls` | required | Create a link owned by the caller |
| `GET` | `/urls` | required | The caller's links, newest first |
| `GET` | `/urls/{id}` | required | One of the caller's links |
| `PUT` | `/urls/{id}` | required | Update `original_url`, `title` or `short_code` |
| `DELETE` | `/urls/{id}` | required | Delete one of the caller's links |
| `GET` | `/urls/go/{short_code}` | — | Record a click and redirect (`302`) |

Authenticated requests send `Authorization: Bearer <token>`.

Success responses use the shared envelope:

```json
{ "success": true, "message": "URL created successfully", "data": { "...": "..." } }
```

Errors use the matching one, with a stable `code` to branch on and, for a
failed validation, the offending fields:

```json
{
  "success": false,
  "message": "request body is invalid",
  "error": {
    "message": "request body is invalid",
    "code": "validation_error",
    "details": [{ "field": "original_url", "message": "must be an absolute URL" }]
  }
}
```

## Configuration

Every variable has a development default; the shared `DB_*` names are read
when `DATABASE_URL` is unset.

| Variable | Default | Notes |
| --- | --- | --- |
| `APP_ENV` / `NODE_ENV` | `development` | `development`, `test` or `production` |
| `PORT` / `APP_PORT` | `8080` | |
| `HOST` | `0.0.0.0` | |
| `API_PREFIX` | `/api` | |
| `PUBLIC_BASE_URL` | `http://localhost:$PORT` | Used to build `short_url` |
| `DATABASE_URL` | built from `DB_*` | |
| `DB_MAX_CONNECTIONS` | `10` | |
| `DB_STATEMENT_TIMEOUT_SECONDS` | `10` | Applied to every connection |
| `JWT_SECRET` | dev-only fallback | **Required** in production, 32 bytes or more |
| `JWT_EXPIRES_IN` | `24h` | Accepts `3600`, `45s`, `30m`, `24h`, `7d` |
| `CORS_ALLOWED_ORIGINS` | the local dev origins | Comma-separated; a wildcard is refused in production |
| `RATE_LIMIT_PER_MINUTE` | `120` | Per client IP |
| `RATE_LIMIT_AUTH_PER_MINUTE` | `10` | Per client IP, for `/auth/*` |
| `TRUST_PROXY` | `false` | Honour `X-Forwarded-For`; only behind a proxy that overwrites it |
| `MAX_BODY_BYTES` | `65536` | |
| `REQUEST_TIMEOUT_SECONDS` | `15` | |
| `SHORT_CODE_LENGTH` | `6` | 4 to 10, the column's width |
| `MAX_URL_LENGTH` | `2048` | |
| `LOG_LEVEL` | `info` | `RUST_LOG` overrides it |
| `LOG_FORMAT_JSON` | on in production | |

## Layout

```
src/
├── main.rs            # read config, start logging, hand over to the library
├── lib.rs             # start-up, serving, graceful shutdown
├── config.rs          # environment parsing, with production guard rails
├── error.rs           # the one error type and its HTTP shape
├── validation.rs      # the input rules, and their tests
├── telemetry.rs       # tracing setup
├── domain/            # users, urls, health: types that validate themselves
├── repository/        # storage ports, Postgres and in-memory implementations
├── service/           # the product's rules: auth, urls, health
├── security/          # Argon2id hashing, JWT, short-code generation
└── http/              # router, extractors, middleware, handlers
tests/api.rs           # the API contract, end to end over the real router
```

Each layer depends only on the one below it. Services are written against
the repository traits, which is what lets `tests/api.rs` exercise the real
router, middleware and services over an in-memory store, with no database.

## Design notes

- **Separation.** A handler extracts, calls one service method and wraps the
  result. Every decision — who may see a link, what a password must be, how a
  code is chosen — lives in a service, so it is identical however it is
  reached and testable without a server.
- **Authorisation by construction.** Owner-scoped repository methods take the
  owner as an argument, and the signed-in user arrives as the `AuthUser`
  extractor. A handler cannot forget the check: it would not compile. A link
  belonging to someone else answers `404`, not `403`.
- **Passwords.** Argon2id at the OWASP baseline (19 MiB, two passes), hashed
  on the blocking pool so sign-ins cannot starve the runtime. A sign-in for an
  unknown email still performs a verification against a decoy hash, so timing
  does not reveal which emails are registered, and both failures return one
  message. Login also verifies the bcrypt hashes the Go, Express and Java
  backends write, so an account works on every backend; new passwords are
  always stored as Argon2id. The cost read from a stored hash is bounded.
- **Tokens.** HS256 with `sub`, `iss`, `aud`, `exp`, `iat` and `jti`, all
  verified; `alg: none` and a token minted for another audience are both
  rejected. Production refuses to start without a real `JWT_SECRET`.
- **Redirects.** Only `http` and `https` URLs can be stored, and a stored URL
  is checked again on the way out, because rows written by a seed or another
  backend have not been through these rules. Redirects are `302` with
  `no-store`, so clicks keep counting and an edited link takes effect, and
  `no-referrer`, so the destination does not learn the short code.
- **Everything else.** Per-IP rate limiting with a tighter budget on
  `/auth/*`, a request body cap, a request timeout, a CORS allowlist, closed
  security headers, request ids in every response and log line, a redacted
  database URL in health output, and graceful shutdown on `SIGINT`/`SIGTERM`.

Statements are parameterised and checked at runtime rather than with SQLx's
compile-time macros, deliberately: the schema is owned by the shared Atlas
migrations, and building this crate must not require a live database.

## Testing

```bash
cargo test --all-features
```

73 unit tests cover validation, hashing, tokens, the rate limiter and each
service; 25 integration tests in `tests/api.rs` drive the assembled
application and pin down the shared contract — status codes, the envelope,
ownership boundaries, the redirect's headers and the security headers.

A future addition worth having is a suite against a real Postgres (via
Testcontainers) to cover the SQL itself, which the in-memory store mirrors
but does not execute.
