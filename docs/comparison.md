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
| Express | ~1,700 | 40 |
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

## Performance

Measured with [`shared/scripts/benchmark.sh`](../shared/scripts/benchmark.sh),
which builds each backend for release, starts it in production mode against
the same PostgreSQL database, and drives it with
[`hey`](https://github.com/rakyll/hey): 50 concurrent connections for 10
seconds per scenario (login: 200 requests over 10 connections). Rate limiting
is off for the run. Run it yourself with:

```bash
bash shared/scripts/benchmark.sh all      # or: go rust express ...
```

Results from one run on a 4 vCPU, 16 GB Linux VM, December 2026. The load
generator and PostgreSQL ran on the same machine, so the absolute numbers are
low and noisy; read the ratios, not the values.

| Backend | Start-up | Idle memory | Peak memory | Redirect req/s (p99) | Shorten req/s (p99) | Login req/s (p99) | Health req/s |
|---|---:|---:|---:|---:|---:|---:|---:|
| Rust | 77 ms | 7 MiB | 241 MiB | **4,839** (17 ms) | **5,423** (15 ms) | **133** (145 ms) | **16,638** |
| .NET | 1.4 s | 113 MiB | 399 MiB | 3,799 (22 ms) | 2,946 (29 ms) | 22 (863 ms) | 8,893 |
| Java | 6.5 s | 329 MiB | 537 MiB | 1,122 (103 ms) | 3,496 (51 ms) | 10 (3.8 s) | 11,529 |
| Go | 126 ms | 14 MiB | 24 MiB | 1,655 (163 ms) | 2,126 (85 ms) | 48 (275 ms) | 4,442 |
| Express | 674 ms | 86 MiB | 198 MiB | 1,381 (54 ms) | 995 (67 ms) | 14 (833 ms) | 854 |
| Flask | 754 ms | 595 MiB | 799 MiB | 846 (168 ms) | 849 (213 ms) | 73 (224 ms) | 2,111 |
| Laravel | 716 ms | 170 MiB | 446 MiB | 170 (344 ms) | 143 (415 ms) | 59 (472 ms) | 189 |

What each scenario does:

- **Redirect** is `GET /urls/go/{code}` on one link: a lookup plus an atomic
  click-count update. Every request updates the same row, so this is the
  worst case of one very popular link, and row-lock waits in PostgreSQL shape
  it as much as the backend does.
- **Shorten** is an anonymous `POST /urls/shorten`: validation, a random code
  and an insert.
- **Login** is dominated by password hashing, on purpose. The backends do not
  pay the same price: Go uses bcrypt cost 10, Java and Express bcrypt cost 12,
  and the Argon2id backends 19 MiB and two passes. Higher is safer; a
  login rate in the tens per second per core is normal and is what the auth
  rate limit protects.
- **Health** checks the database, but each backend checks a little
  differently, so compare it within a backend more than across them.

How to read it:

- **Rust** is the fastest on every scenario, starts instantly and idles at
  7 MiB. Its peak memory is Argon2id at work: 19 MiB per login in flight.
- **.NET** is the strongest of the managed runtimes on the database paths and
  has the best tail latency after Rust. Its Argon2id implementation is
  managed code, which is why its logins are slower than Rust's.
- **Java** is quick once warm but needs 6.5 seconds and over 300 MiB to start.
  That matters for scale-to-zero and short-lived containers, much less for a
  service that stays up.
- **Go** has the smallest footprint of all (24 MiB under load) and starts in
  0.1 s. Its database paths go through GORM and a request log line, which
  cost it throughput here; plain `database/sql` or `pgx` would likely close
  much of the gap to Rust.
- **Express** runs on one event loop on one core. It scales out with more
  processes (Node's cluster module, PM2 or more containers), which this
  benchmark does not do.
- **Flask** runs eight Gunicorn workers, so it uses all cores but pays for each
  one in memory (about 75 MiB a worker).
- **Laravel** is measured on `php artisan serve` with four workers and OPcache.
  Laravel boots the framework on every request, and this server is not what
  production uses: PHP-FPM behind nginx, or Octane (Swoole, RoadRunner,
  FrankenPHP), which keeps the app in memory and multiplies throughput. Treat
  its numbers as a floor.

## Build output

| Backend | What you deploy | Size |
|---|---|---:|
| Rust | One binary | 5.8 MB |
| .NET | Framework-dependent publish folder (needs the .NET runtime) | 8.3 MB |
| Go | One static binary | 17 MB |
| Java | Executable jar (needs a JRE) | 65 MB |
| Express, Flask, Laravel | Source plus installed dependencies (needs the interpreter) | tens to hundreds of MB |

## Choosing a starter

There is no wrong pick here: all seven pass the same contract with the same
security baseline. What differs is what you pay for, and where.

| If you care most about | Pick | Why | Trade-off |
|---|---|---|---|
| Raw throughput and latency per server | Rust | Fastest on every scenario, tiny idle memory | The most code, and the steepest learning curve |
| Cost on small instances, scale-to-zero | Go or Rust | Start in about 0.1 s, idle under 15 MiB | Go needs a leaner data layer to match Rust's throughput |
| An enterprise platform your team already runs | .NET or Java | DI, configuration and security come from the framework; strong hiring pool | Java's start-up time and memory; both are heavier to run than Go or Rust |
| Speed of building features | Laravel or Flask | Least code for the same behaviour, batteries included | Lowest throughput per core; plan for PHP-FPM or Octane, or more Gunicorn workers |
| One language across frontend and backend | Express | TypeScript end to end, shares types with the React app | One core per process; scale out with more processes |
| Strongest compile-time guarantees | Rust, then .NET and Java | The compiler and Clippy catch the most before runtime | Slower builds |

For most teams the bottleneck will be PostgreSQL long before any of these
backends. Choose the stack your team can maintain, then use the numbers above
to size it.

## How each one is checked

Each backend has its own GitHub Actions workflow in `.github/workflows/`. A
workflow runs only when that backend, the contract, the database schema or the
conformance suite changes. It runs the backend's own checks (the CI checks row
above), then starts the backend and runs the conformance suite against it:

```bash
bash shared/scripts/conformance.sh <stack>   # express go rust java flask dotnet laravel, or all
```
