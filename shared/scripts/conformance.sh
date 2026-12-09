#!/usr/bin/env bash
# shared/scripts/conformance.sh - run the API contract against a backend.
#
#   bash shared/scripts/conformance.sh <stack> [<stack> ...]
#   bash shared/scripts/conformance.sh all
#
# Stacks: express, go, rust, java, flask, dotnet, laravel. For each one it:
#   1. recreates a throwaway database and applies the shared migrations and seeds,
#   2. builds the backend and starts it on a free port,
#   3. waits for GET /api/health, runs tests/conformance against it, stops it.
#
# Needs a reachable PostgreSQL (DB_HOST, DB_PORT, DB_USER, DB_PASSWORD; the
# root .env is read when present), psql, Node 22+ and the stack's toolchain.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SUITE="${ROOT}/tests/conformance"
LOG_DIR="${CONFORMANCE_LOG_DIR:-${ROOT}/tests/conformance/logs}"

if [ -f "${ROOT}/.env" ]; then
    set -a
    # shellcheck disable=SC1091
    source "${ROOT}/.env"
    set +a
fi

DB_HOST="${DB_HOST:-localhost}"
DB_PORT="${DB_PORT:-5432}"
DB_USER="${DB_USER:-postgres}"
DB_PASSWORD="${DB_PASSWORD:-password}"
DB_NAME="${CONFORMANCE_DB_NAME:-refurl_conformance}"
PORT="${CONFORMANCE_PORT:-18080}"
JWT_SECRET="conformance-only-secret-$(date +%s)-padding-to-64-bytes-xxxxxxxxxxxxxxxx"
STARTUP_TIMEOUT="${CONFORMANCE_STARTUP_TIMEOUT:-180}"

ALL_STACKS=(express go rust java flask dotnet laravel)

usage() {
    echo "Usage: $0 <stack>... | all" >&2
    echo "Stacks: ${ALL_STACKS[*]}" >&2
    exit 2
}

log() { printf '\n==> %s\n' "$*"; }

psql_admin() {
    PGPASSWORD="${DB_PASSWORD}" psql -h "${DB_HOST}" -p "${DB_PORT}" -U "${DB_USER}" \
        -v ON_ERROR_STOP=1 -q "$@"
}

reset_database() {
    log "Recreating database ${DB_NAME}"
    psql_admin -d postgres -c "DROP DATABASE IF EXISTS \"${DB_NAME}\" WITH (FORCE);" || return 1
    psql_admin -d postgres -c "CREATE DATABASE \"${DB_NAME}\";" || return 1

    local file
    for file in "${ROOT}"/database/migrations/*.sql "${ROOT}"/database/seeds/common/*.sql; do
        psql_admin -d "${DB_NAME}" -f "${file}" || return 1
    done
}

# run_stack is called from an `if`, where `set -e` does not apply, so each
# step below checks its own status.

# Sets STACK_DIR, and defines build_stack and start_stack for one backend.
# Every backend gets the same database, port, prefix and JWT secret.
configure_stack() {
    local stack="$1"
    export PORT APP_PORT="${PORT}" API_PREFIX=/api JWT_SECRET
    export DB_HOST DB_PORT DB_USER DB_PASSWORD DB_NAME DB_DRIVER=postgres DB_SSL_MODE=disable
    unset DATABASE_URL

    case "${stack}" in
        express)
            STACK_DIR="${ROOT}/apps/api/express-typescript-api"
            build_stack() { npm ci --no-audit --no-fund; }
            start_stack() {
                NODE_ENV=test RATE_LIMIT_PER_MINUTE=6000 RATE_LIMIT_AUTH_PER_MINUTE=600 \
                    exec npx ts-node --transpile-only src/server.ts
            }
            ;;
        go)
            STACK_DIR="${ROOT}/apps/api/go-api"
            build_stack() { go build -o bin/api ./cmd/api; }
            start_stack() {
                NODE_ENV=test RATE_LIMIT_PER_MINUTE=6000 RATE_LIMIT_BURST=1000 RATE_LIMIT_AUTH_PER_MINUTE=600 \
                    exec ./bin/api
            }
            ;;
        rust)
            STACK_DIR="${ROOT}/apps/api/rust-axum-api"
            build_stack() { cargo build --locked; }
            start_stack() {
                APP_ENV=test \
                    DATABASE_URL="postgres://${DB_USER}:${DB_PASSWORD}@${DB_HOST}:${DB_PORT}/${DB_NAME}?sslmode=disable" \
                    PUBLIC_BASE_URL="http://localhost:${PORT}" \
                    RATE_LIMIT_PER_MINUTE=6000 RATE_LIMIT_BURST=1000 RATE_LIMIT_AUTH_PER_MINUTE=600 \
                    exec ./target/debug/refurl-api
            }
            ;;
        java)
            STACK_DIR="${ROOT}/apps/api/java-spring-boot-api"
            build_stack() { mvn -B -q -DskipTests package; }
            start_stack() {
                APP_ENV=test RATE_LIMIT_PER_MINUTE=6000 RATE_LIMIT_BURST=1000 RATE_LIMIT_AUTH_PER_MINUTE=600 \
                    exec java -jar "target/java-spring-boot-api-1.0.0.jar"
            }
            ;;
        flask)
            STACK_DIR="${ROOT}/apps/api/python-flask-api"
            build_stack() {
                [ -x .venv/bin/python ] || python3 -m venv .venv
                .venv/bin/pip install -q --disable-pip-version-check -r requirements.txt \
                    && .venv/bin/pip install -q --disable-pip-version-check --no-deps -e .
            }
            start_stack() {
                APP_ENV=test WEB_CONCURRENCY=2 \
                    RATE_LIMIT_PER_MINUTE=6000 RATE_LIMIT_AUTH_PER_MINUTE=600 \
                    exec .venv/bin/gunicorn -c gunicorn.conf.py "refurl:create_app()"
            }
            ;;
        dotnet)
            STACK_DIR="${ROOT}/apps/api/dotnet-minimal-api"
            build_stack() { dotnet publish src/RefUrl.Api -c Release -o out --nologo -v quiet; }
            start_stack() {
                APP_ENV=test \
                    RATE_LIMIT_PER_MINUTE=6000 RATE_LIMIT_AUTH_PER_MINUTE=600 \
                    exec dotnet out/RefUrl.Api.dll
            }
            ;;
        laravel)
            STACK_DIR="${ROOT}/apps/api/php-laravel-api"
            build_stack() { composer install --no-interaction --no-progress --prefer-dist --quiet; }
            start_stack() {
                APP_ENV=test PHP_CLI_SERVER_WORKERS=4 \
                    RATE_LIMIT_PER_MINUTE=6000 RATE_LIMIT_AUTH_PER_MINUTE=600 \
                    exec php artisan serve --no-reload --host=127.0.0.1 --port="${PORT}"
            }
            ;;
        *)
            echo "Unknown stack: ${stack}" >&2
            usage
            ;;
    esac
}

SERVER_PID=""

# The server runs in its own process group, so stopping it also stops what a
# launcher such as npx or mvn started underneath.
stop_server() {
    if [ -n "${SERVER_PID}" ] && kill -0 "${SERVER_PID}" 2>/dev/null; then
        kill -TERM -- "-${SERVER_PID}" 2>/dev/null || true
        for _ in $(seq 1 20); do
            kill -0 "${SERVER_PID}" 2>/dev/null || break
            sleep 0.5
        done
        kill -KILL -- "-${SERVER_PID}" 2>/dev/null || true
        wait "${SERVER_PID}" 2>/dev/null || true
    fi
    SERVER_PID=""
}

port_in_use() {
    curl -s -o /dev/null --max-time 2 "http://localhost:${PORT}/" 2>/dev/null
}
trap stop_server EXIT INT TERM

wait_for_health() {
    local stack="$1" url="http://localhost:${PORT}/api/health" waited=0
    log "Waiting for ${url}"
    until curl -fsS -o /dev/null "${url}" 2>/dev/null; do
        if ! kill -0 "${SERVER_PID}" 2>/dev/null; then
            echo "${stack} exited during start-up. Last log lines:" >&2
            tail -n 40 "${LOG_DIR}/${stack}.log" >&2
            return 1
        fi
        if [ "${waited}" -ge "${STARTUP_TIMEOUT}" ]; then
            echo "${stack} did not become healthy within ${STARTUP_TIMEOUT}s. Last log lines:" >&2
            tail -n 40 "${LOG_DIR}/${stack}.log" >&2
            return 1
        fi
        sleep 1
        waited=$((waited + 1))
    done
}

run_stack() {
    local stack="$1"
    configure_stack "${stack}"
    reset_database || { echo "Could not prepare the database" >&2; return 1; }

    log "Building ${stack}"
    (cd "${STACK_DIR}" && build_stack) || { echo "${stack} failed to build" >&2; return 1; }

    if port_in_use; then
        echo "Port ${PORT} is already serving something; stop it or set CONFORMANCE_PORT." >&2
        return 1
    fi

    log "Starting ${stack} on port ${PORT}"
    mkdir -p "${LOG_DIR}"
    (cd "${STACK_DIR}" && setsid bash -c "$(declare -f start_stack); start_stack") \
        >"${LOG_DIR}/${stack}.log" 2>&1 &
    SERVER_PID=$!

    wait_for_health "${stack}" || { stop_server; return 1; }

    log "Running the contract against ${stack}"
    local status=0
    REFURL_API_URL="http://localhost:${PORT}/api" npm --prefix "${SUITE}" test || status=$?
    stop_server
    return "${status}"
}

[ "$#" -gt 0 ] || usage
if [ "$1" = "all" ]; then
    set -- "${ALL_STACKS[@]}"
fi

if [ ! -d "${SUITE}/node_modules" ]; then
    log "Installing the conformance suite"
    npm --prefix "${SUITE}" ci --no-audit --no-fund
fi

failed=()
for stack in "$@"; do
    if ! run_stack "${stack}"; then
        failed+=("${stack}")
    fi
done

echo
if [ "${#failed[@]}" -gt 0 ]; then
    echo "Contract failures: ${failed[*]}"
    exit 1
fi
echo "Every stack conforms: $*"
