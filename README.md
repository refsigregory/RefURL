# RefURL - URL Shortener Service

A URL shortener built with multiple backends that share the same API contract and database. It serves as a starting point for a project in a given language and as a comparison between technologies.

## Features

- URL shortening with custom short codes
- User authentication
- Click analytics
- Shared database schema and migrations (Atlas)
- React web app that works with any backend

## Backends

- [x] Node.js: Express (TypeScript) - [setup](./apps/api/express-typescript-api/README.md)
- [x] Go - [setup](./apps/api/go-api/README.md)
- [ ] Java: Spring Boot (in progress) - [setup](./apps/api/java-spring-boot-api/README.md)
- [x] Rust: Axum - [setup](./apps/api/rust-axum-api/README.md)
- [ ] .NET: Minimal API
- [ ] PHP: Laravel
- [ ] Python: Flask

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

- Postman collection: https://www.postman.com/speeding-crescent-956789/refurl/collection/a5xv47z/refurl

## Conventions

- Every backend follows the same API contract, so backends can be swapped.
- File and folder names use kebab-case, unless the language has a different standard.
- [FE] Components use PascalCase names inside kebab-case files (`use-login.ts`, `auth-layout.tsx`).
- [FE] `@/` maps to `src/`.
- [FE] New code goes in `features/`. Move it to `components/` or `lib/` only when another feature needs it.

## Project Structure

```
.
├── apps/
│   ├── api/
│   │   ├── express-typescript-api/
│   │   ├── go-api/
│   │   ├── java-spring-boot-api/
│   │   └── rust-axum-api/
│   └── web/
│       └── react-web/
├── database/
│   ├── configs/       # Atlas configs (postgres, mysql, sqlite)
│   ├── migrations/
│   ├── schema/        # HCL schema
│   └── seeds/
├── shared/
│   └── scripts/
└── docs/
```

## Docs

- [Database Guide](./docs/database.md)

## License

MIT - see [LICENSE](LICENSE).
