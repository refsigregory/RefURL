# RefURL - URL Shortener Service

A URL shortener built with multiple backends that share the same API contract and database. It serves as a starting point for a project in a given language and as a comparison between technologies ([backend comparison](./docs/comparison.md)).

## Features

- URL shortening with custom short codes
- User authentication
- Click analytics
- Shared database schema and migrations (Atlas)
- React web app that works with any backend

## Backends

- [x] Node.js: Express (TypeScript) - [setup](./apps/api/express-typescript-api/README.md)
- [x] Go - [setup](./apps/api/go-api/README.md)
- [x] Java: Spring Boot - [setup](./apps/api/java-spring-boot-api/README.md)
- [x] Rust: Axum - [setup](./apps/api/rust-axum-api/README.md)
- [x] .NET: Minimal API - [setup](./apps/api/dotnet-minimal-api/README.md)
- [x] PHP: Laravel - [setup](./apps/api/php-laravel-api/README.md)
- [x] Python: Flask - [setup](./apps/api/python-flask-api/README.md)

## Frontend

- React (Vite) - [setup](./apps/web/react-web/README.md)

Set `VITE_API_URL` in `apps/web/react-web/.env` to the backend you want to use.

## Quick Start

Requirements: PostgreSQL, Atlas CLI, and the toolchain for the backend you pick.

```bash
git clone https://github.com/refsigregory/refurl.git
cd refurl
cp env.example .env
```

Then follow the setup guide of the backend and frontend you want to run.

## API

- Contract: [`shared/contract/openapi.yaml`](./shared/contract/openapi.yaml), the source of truth every backend serves
- Postman collection: [`shared/postman/refurl.postman_collection.json`](./shared/postman/refurl.postman_collection.json) (import it, set `baseUrl` to any backend), also published at https://www.postman.com/speeding-crescent-956789/refurl/collection/a5xv47z/refurl

## Testing

Each backend has its own unit tests. On top of those, one black-box suite runs
the shared API contract against every backend over HTTP, with no frontend
needed:

```bash
bash shared/scripts/conformance.sh all     # or: express go rust java flask dotnet laravel
```

Each backend has a GitHub Actions workflow that runs its own checks and the
contract, only when that backend, the contract, the schema or the suite
changes. See [tests/conformance](./tests/conformance/README.md).

## Conventions

- Every backend follows the same API contract (`shared/contract/openapi.yaml`), so backends can be swapped. The conformance suite enforces it.
- File and folder names use kebab-case, unless the language has a different standard.
- [FE] Components use PascalCase names inside kebab-case files (`use-login.ts`, `auth-layout.tsx`).
- [FE] `@/` maps to `src/`.
- [FE] New code goes in `features/`. Move it to `components/` or `lib/` only when another feature needs it.

## Project Structure

```
.
├── apps/
│   ├── api/
│   │   ├── dotnet-minimal-api/
│   │   ├── express-typescript-api/
│   │   ├── go-api/
│   │   ├── java-spring-boot-api/
│   │   ├── php-laravel-api/
│   │   ├── python-flask-api/
│   │   └── rust-axum-api/
│   └── web/
│       └── react-web/
├── database/
│   ├── configs/       # Atlas configs (postgres, mysql, sqlite)
│   ├── migrations/
│   ├── schema/        # HCL schema
│   └── seeds/
├── shared/
│   ├── contract/      # OpenAPI contract shared by every backend
│   ├── postman/       # Postman collection for the same API
│   └── scripts/
├── tests/
│   └── conformance/   # black-box API suite, run against each backend
└── docs/
```

## Docs

- [Backend Comparison](./docs/comparison.md)
- [Database Guide](./docs/database.md)

## License

MIT - see [LICENSE](LICENSE).
