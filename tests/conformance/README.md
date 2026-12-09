# API Conformance Suite

Black-box tests that hold every backend to one API contract. They talk to a
running backend over HTTP only, so they need no frontend and no knowledge of
the stack behind the port.

- The contract: [`shared/contract/openapi.yaml`](../../shared/contract/openapi.yaml)
- The runner: [`shared/scripts/conformance.sh`](../../shared/scripts/conformance.sh)
- CI: one workflow per backend in [`.github/workflows`](../../.github/workflows)

## What it checks

Every response is checked against the OpenAPI document: the status must be one
the contract declares for that operation, and the body must match the schema
declared for that status. On top of that, each test pins down behaviour:

| Area | Checks |
| --- | --- |
| Health | `200`, `status: healthy`, database connected, snapshot unwrapped |
| Auth | Register `201`, duplicate email `409`, bad input `400`/`422`, login `200`, one `401` message for wrong password and unknown email, no password in any response |
| Links | Create `201`, custom short code honoured, taken code `409`, `javascript:`/`ftp:`/garbage URLs rejected, malformed JSON `400`, public `/urls/shorten` without a token |
| Ownership | Missing or forged token `401`; another user's link answers `404` on read, update and delete; lists only show the caller's links |
| Redirect | `302` (not `301`) with the exact `Location`, click counted, unknown code `404`, links written by the shared seed work |
| Platform | Unknown route `404` in the error envelope, `X-Content-Type-Options: nosniff`, JSON content type |
| Coverage | Every operation in the contract is exercised by at least one test |

## Running it

Against every backend (needs a reachable Postgres, `psql`,
Node 22+ and each stack's toolchain):

```bash
bash shared/scripts/conformance.sh all
bash shared/scripts/conformance.sh rust go   # or pick stacks
```

The runner recreates a throwaway `refurl_conformance` database from the shared
migrations and seeds, builds the backend, starts it on port `18080`, waits for
`/api/health`, runs the suite and stops the server. Server output goes to
`tests/conformance/logs/<stack>.log`.

Against a backend you already have running:

```bash
cd tests/conformance
npm ci
REFURL_API_URL=http://localhost:8080/api npm test
```

| Variable | Default | Purpose |
| --- | --- | --- |
| `REFURL_API_URL` | `http://localhost:8080/api` | Base URL the suite calls |
| `DB_HOST`, `DB_PORT`, `DB_USER`, `DB_PASSWORD` | root `.env`, then `localhost:5432` `postgres`/`password` | Where the runner creates its database |
| `CONFORMANCE_DB_NAME` | `refurl_conformance` | The database the runner drops and recreates |
| `CONFORMANCE_PORT` | `18080` | Port the backend is started on |
| `CONFORMANCE_STARTUP_TIMEOUT` | `180` | Seconds to wait for `/api/health` |

## Adding a backend

1. Add a `case` branch to `configure_stack` in `shared/scripts/conformance.sh`
   with its build and start commands, and add the stack to `ALL_STACKS`. It
   receives `PORT`, `API_PREFIX`, `JWT_SECRET` and the `DB_*` variables.
2. Copy `.github/workflows/go.yml`, then change the path filter, the toolchain
   setup and the checks. A workflow only runs when its own paths change, so a
   pull request that touches one backend does not build the others.

Java has no workflow yet: it does not compile. Add one once it does.

## Changing the API

Change `shared/contract/openapi.yaml` first, then the tests here, then every
backend. The coverage test fails when an operation in the contract has no test.
