# Backend Comparison

RefURL ships seven backends. All of them serve the same API contract
([`shared/contract/openapi.yaml`](../shared/contract/openapi.yaml)), use the same
database schema, and pass the same 42-case conformance suite. A client can switch
between them by changing only its base URL. This page compares how each backend
reaches that result.

## At a glance

| | Express | Go | Java | Rust | .NET | Flask | Laravel |
|---|---|---|---|---|---|---|---|
| Language | TypeScript (Node.js) | Go 1.23 | Java 17 | Rust 1.85 (2021 edition) | C# (.NET 10) | Python 3.13 | PHP 8.3 |
| Framework | Express | net/http + gorilla/mux | Spring Boot 4.2 (Web MVC) | Axum 0.8 + Tower | ASP.NET Core Minimal API | Flask 3.1 | Laravel 13 |
| Data access | Sequelize | GORM | Spring Data JPA | SQLx (plain SQL) | EF Core | SQLAlchemy 2 | Eloquent |
| Request validation | express-validator, zod | Hand-written validator package | Bean Validation | Hand-written, typed | Hand-written, typed | Pydantic | Form requests |
| Password hashing (writes) | bcrypt | bcrypt | bcrypt | Argon2id | Argon2id | Argon2id | Argon2id |
| Password hashing (also reads) | Argon2id | Argon2id | Argon2id | bcrypt | bcrypt | bcrypt | bcrypt |
| JWT library | jsonwebtoken | golang-jwt v5 | jjwt | jsonwebtoken | ASP.NET Core JwtBearer | PyJWT | firebase/php-jwt |
| Rate limiting | express-rate-limit (one-minute window) | Token bucket middleware (stdlib) | Token bucket filter in the Spring Security chain | governor | Built-in rate limiter | Flask-Limiter | Built-in RateLimiter |
| Production server | Node.js | Built-in | Embedded Tomcat | Tokio (built-in) | Kestrel | Gunicorn | Any PHP-FPM server |
| Unit tests | Jest | `go test` + testify | JUnit (Spring Boot Test) | `cargo test` | xUnit v3 | pytest | PHPUnit |
| CI checks | `tsc`, Jest | gofmt, `go vet`, `go test -race` | `mvn verify` | rustfmt, Clippy (`-D warnings`), `cargo test` | `dotnet format`, build with warnings as errors, xUnit | ruff, mypy (strict), pytest | Pint, PHPStan with Larastan (level 8), PHPUnit |

## Size

These are counts of non-blank lines of application source. Tests are not
included unless the language keeps them in the same file.

| Backend | Source lines | Unit tests |
|---|---:|---:|
| Express | ~1,710 | 39 |
| Go | ~1,720 | 25 test functions (40 with subtests) |
| Java | ~1,370 | 52 |
| Rust | ~4,110 (includes inline `#[cfg(test)]` modules) | 100 |
| .NET | ~1,400 | 87 |
| Flask | ~1,170 | 87 |
| Laravel | ~1,160 (`app/`) plus routes and config | 66 |

The test counts measure different things in each stack. Go uses table-driven
tests, so one test function covers many cases. The conformance suite is the
shared measure: every backend passes the same 42 cases.

## Sharing one database

Every backend can run against the same PostgreSQL database, and an account
works on all of them:

- **Express, Go and Java** store new passwords as bcrypt.
- **Rust, .NET, Flask and Laravel** store new passwords as Argon2id (19 MiB,
  two passes, one lane, the OWASP baseline).
- **Every backend verifies both formats.** A user registered through any
  backend can log in through any other. Each backend bounds the Argon2id cost
  it reads from a stored hash, so a tampered row cannot make one login use
  gigabytes of memory.

## Rate limiting

All seven backends limit requests per client IP, with the same settings:

| Variable | Default | Meaning |
|---|---|---|
| `RATE_LIMIT_ENABLED` | `true` | Turn the limiter off, for example behind a gateway that limits already |
| `RATE_LIMIT_PER_MINUTE` | `120` | Requests a minute per client IP |
| `RATE_LIMIT_AUTH_PER_MINUTE` | `10` | Requests a minute per client IP to `/auth/*` |
| `TRUST_PROXY` | `false` | Read the client IP from `X-Forwarded-For`; only behind a proxy that overwrites it |

Over the budget a backend answers `429` with `Retry-After`, in the shared error
envelope. The counters live in memory (Flask can use Redis through
`RATE_LIMIT_STORAGE_URI`), so each instance counts on its own. Run a shared
limiter in front when you scale out.

## Choosing a starter

- **Fastest to read and change:** Flask or Laravel. They have the least code
  for the same behaviour, and most of the safety comes from the framework.
- **Strongest compile-time guarantees:** Rust. The type system and Clippy (with warnings
  as errors) catch the most mistakes before the code runs. The cost is the most
  code.
- **Enterprise teams already on the platform:** Java (Spring) or .NET. Both
  bring dependency injection, configuration and security from the framework.
- **Small, single-binary services:** Go. It has few dependencies and is quick
  to build.
- **Teams that share code with the React frontend:** Express (TypeScript).

## How each one is checked

Each backend has its own GitHub Actions workflow in `.github/workflows/`. A
workflow runs only when that backend, the contract, the database schema or the
conformance suite changes. It runs the backend's own checks (the CI checks row
above), then starts the backend and runs the conformance suite against it:

```bash
bash shared/scripts/conformance.sh <stack>   # express go rust java flask dotnet laravel, or all
```
