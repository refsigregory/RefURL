# Spring Boot Backend

RefURL's Java backend: Spring Boot 4 (Spring MVC on virtual threads), Spring
Data JPA against the shared Postgres schema, Spring Security with stateless
JWT bearer tokens, and bcrypt for passwords (reading Argon2id too). It serves the API contract in
[`shared/contract/openapi.yaml`](../../../shared/contract/openapi.yaml), so the
React app works against it with no change beyond `VITE_API_URL`.

## Prerequisites

- Java 17 or later
- Maven 3.9 or later
- PostgreSQL, with the shared migrations applied

## Setup

1. Configure environment variables. The repository's root `.env` works as is:

   ```bash
   cp ../../../env.example ../../../.env
   ```

2. Create the database and apply the shared migrations and seeds, from the
   repository root:

   ```bash
   bash shared/scripts/init-db.sh
   ```

3. Run it:

   ```bash
   mvn spring-boot:run
   # or
   mvn -DskipTests package && java -jar target/java-spring-boot-api-1.0.0.jar
   ```

   The server listens on `PORT` (8080 by default) and mounts the API under
   `API_PREFIX` (`/api`).

## Commands

| Command | What it does |
| --- | --- |
| `mvn verify` | Compile and run the unit tests |
| `mvn spring-boot:run` | Run the server |
| `bash shared/scripts/conformance.sh java` | Run the shared API contract against it (from the repository root) |

## Configuration

| Variable | Default | Notes |
| --- | --- | --- |
| `APP_ENV` / `NODE_ENV` | `development` | `production` refuses the development JWT secret and a `*` CORS origin |
| `PORT` / `APP_PORT` | `8080` | |
| `API_PREFIX` | `/api` | |
| `DATABASE_URL` | built from `DB_*` | A JDBC URL |
| `DB_HOST`, `DB_PORT`, `DB_NAME`, `DB_USER`, `DB_PASSWORD`, `DB_SSL_MODE` | `localhost`, `5432`, `refurl`, `postgres`, `password`, `disable` | |
| `DB_MAX_CONNECTIONS` | `10` | |
| `JWT_SECRET` | dev-only fallback | **Required** in production, 32 bytes or more |
| `JWT_EXPIRES_IN` | `24h` | A duration such as `30m`, `24h`, `7d` |
| `CORS_ALLOWED_ORIGINS` | the local dev origins | Comma-separated |

## Layout

Packaged by feature:

```
src/main/java/com/refurl/
├── RefUrlApplication.java
├── config/    # settings (AppProperties) and Spring Security
├── common/    # the shared envelopes and the global exception handler
├── auth/      # register, login, JWT issuing and verification, password hashing
├── ratelimit/ # per-IP token buckets
├── user/      # the users table
├── url/       # links: entity, repository, rules, service, controller
└── health/    # /health and /health/detailed
```

## Design notes

- **Schema.** The Atlas migrations own the schema. Hibernate runs with
  `ddl-auto: validate`, so the app refuses to start if an entity drifts from
  the tables, and never changes them.
- **Authorisation.** Owner-scoped repository methods take the owner id
  (`findByIdAndOwnerId`, `deleteByIdAndOwnerId`). A link that belongs to
  someone else answers `404`, never `403`, so ids cannot be probed.
- **Tokens.** HS256 with `sub`, `iss`, `iat`, `exp` and `jti`; signature,
  issuer and expiry are verified and unsigned tokens are rejected. A token
  that is sent but invalid answers `401` even on public routes.
- **Passwords.** New passwords are stored as bcrypt, like the Go and Express
  backends. Login also verifies the Argon2id hashes the Rust, .NET, Flask and
  Laravel backends write (through Spring Security's `Argon2PasswordEncoder`),
  so an account works on every backend. An unknown email still runs a
  comparison against a decoy hash, and both failures return one message.
- **Rate limiting.** A token bucket per client IP: `RATE_LIMIT_PER_MINUTE`
  (default 120, bursts of `RATE_LIMIT_BURST`, default 20), and
  `RATE_LIMIT_AUTH_PER_MINUTE` (default 10) on `/auth/*`. Over the budget the
  API answers `429` with `Retry-After`. `RATE_LIMIT_ENABLED=false` turns it
  off; `TRUST_PROXY=true` reads `X-Forwarded-For`, only behind a proxy that
  overwrites it. The counters live in memory, per instance.
- **Short codes.** Generated from `SecureRandom`; a requested code is checked
  and a taken one answers `409`. The unique index decides, so concurrent
  requests cannot share a code.
- **Redirects.** Only `http` and `https` targets without credentials are
  stored, and a stored target is checked again before redirecting. Redirects
  are `302` with `no-store`, and clicks are counted in one `UPDATE`.
- **Errors.** One `@RestControllerAdvice` writes every error in the shared
  envelope; unexpected exceptions are logged and answered with a generic 500.
