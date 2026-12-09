# Backend Comparison

RefURL ships seven backends. All of them serve the same API contract
([`shared/contract/openapi.yaml`](../shared/contract/openapi.yaml)), use the same
database schema, and pass the same 42-case conformance suite. A client can switch
between them by changing only its base URL. This page compares how each backend
reaches that result.

## At a glance

| | Express | Go | Java | Rust | .NET | Flask | Laravel |
|---|---|---|---|---|---|---|---|
| Language | TypeScript (Node.js) | Go 1.23 | Java 17 | Rust 1.82 (2021 edition) | C# (.NET 10) | Python 3.13 | PHP 8.3 |
| Framework | Express | net/http + gorilla/mux | Spring Boot 4.2 (Web MVC) | Axum 0.8 + Tower | ASP.NET Core Minimal API | Flask 3.1 | Laravel 13 |
| Data access | Sequelize | GORM | Spring Data JPA | SQLx (plain SQL) | EF Core | SQLAlchemy 2 | Eloquent |
| Request validation | express-validator, zod | Hand-written validator package | Bean Validation | Hand-written, typed | Hand-written, typed | Pydantic | Form requests |
| Password hashing | bcrypt | bcrypt | bcrypt | Argon2id | Argon2id (verifies bcrypt) | Argon2id (verifies bcrypt) | Argon2id (verifies bcrypt) |
| JWT library | jsonwebtoken | golang-jwt v5 | jjwt | jsonwebtoken | ASP.NET Core JwtBearer | PyJWT | firebase/php-jwt |
| Rate limiting | express-rate-limit | None | None | governor | Built-in rate limiter | Flask-Limiter | Built-in RateLimiter |
| Production server | Node.js | Built-in | Embedded Tomcat | Tokio (built-in) | Kestrel | Gunicorn | Any PHP-FPM server |
| Unit tests | Jest | `go test` + testify | JUnit (Spring Boot Test) | `cargo test` | xUnit v3 | pytest | PHPUnit |
| CI checks | `tsc`, Jest | gofmt, `go vet`, `go test -race` | `mvn verify` | rustfmt, Clippy (`-D warnings`), `cargo test` | `dotnet format`, build with warnings as errors, xUnit | ruff, mypy (strict), pytest | Pint, PHPUnit |

## Size

These are counts of non-blank lines of application source. Tests are not
included unless the language keeps them in the same file.

| Backend | Source lines | Unit tests |
|---|---:|---:|
| Express | ~1,630 | 22 |
| Go | ~1,480 | 18 test functions |
| Java | ~1,160 | 23 |
| Rust | ~4,040 (includes inline `#[cfg(test)]` modules) | 98 |
| .NET | ~1,400 | 87 |
| Flask | ~1,170 | 87 |
| Laravel | ~1,160 (`app/`) plus routes and config | 66 |

The test counts measure different things in each stack. Go uses table-driven
tests, so one test function covers many cases. The conformance suite is the
shared measure: every backend passes the same 42 cases.

## Sharing one database

Every backend can run against the same PostgreSQL database. Passwords are the
one place where they differ:

- **Express, Go and Java** write and read bcrypt hashes.
- **.NET, Flask and Laravel** write Argon2id hashes (19 MiB, two passes, one
  lane, the OWASP baseline). They also accept bcrypt hashes, so a user
  registered through Express, Go or Java can still log in.
- **Rust** writes and reads only Argon2id. A user registered through Express,
  Go or Java cannot log in through the Rust backend.
- No bcrypt backend can read an Argon2id hash. A user registered through Rust,
  .NET, Flask or Laravel cannot log in through Express, Go or Java.

If you switch between backends on one database, pick backends from the same
group, or register users again.

## Known gaps

- **Go and Java have no rate limiting.** The other five limit requests per
  client IP and give `/auth/*` a tighter budget. Put a limiter in front of these
  two (a reverse proxy or API gateway) before you expose them.
- **Rust cannot verify bcrypt hashes**, as described above.
- **Laravel has no static analysis** beyond Pint formatting. Larastan
  (PHPStan) would be the next addition.

## Choosing a starter

- **Fastest to read and change:** Flask or Laravel. They have the least code
  for the same behaviour, and most of the safety comes from the framework.
- **Strongest compile-time guarantees:** Rust. The type system and Clippy (with warnings
  as errors) catch the most mistakes before the code runs. The cost is the most
  code.
- **Enterprise teams already on the platform:** Java (Spring) or .NET. Both
  bring dependency injection, configuration and security from the framework.
  The .NET backend is the more complete of the two, with Argon2id and rate
  limiting.
- **Small, single-binary services:** Go. It has few dependencies and is quick
  to build, but add rate limiting first.
- **Teams that share code with the React frontend:** Express (TypeScript).

## How each one is checked

Each backend has its own GitHub Actions workflow in `.github/workflows/`. A
workflow runs only when that backend, the contract, the database schema or the
conformance suite changes. It runs the backend's own checks (the CI checks row
above), then starts the backend and runs the conformance suite against it:

```bash
bash shared/scripts/conformance.sh <stack>   # express go rust java flask dotnet laravel, or all
```
