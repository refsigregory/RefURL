#!/usr/bin/env bash
# shared/scripts/benchmark.sh - load-test the backends the same way.
#
#   bash shared/scripts/benchmark.sh <stack> [<stack> ...]
#   bash shared/scripts/benchmark.sh all
#
# Stacks: express, go, rust, java, flask, dotnet, laravel. For each one it:
#   1. recreates a throwaway database from the shared migrations,
#   2. builds the backend for release and starts it in production mode,
#   3. records the start-up time and idle memory,
#   4. runs the same four scenarios with `hey`, sampling memory meanwhile.
#
# Results go to tests/benchmark/results/<stack>.txt and a Markdown table is
# printed at the end. Rate limiting is turned off so it does not cap the run.
#
# Needs PostgreSQL (DB_* as for the conformance suite), psql, `hey`
# (go install github.com/rakyll/hey@latest) and each stack's toolchain.
# Tunables: BENCH_CONCURRENCY (50), BENCH_DURATION (10s), BENCH_LOGIN_REQUESTS (200),
# BENCH_SKIP_BUILD=1 to reuse the last build.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="${BENCH_OUT_DIR:-${ROOT}/tests/benchmark/results}"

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
DB_NAME="${BENCH_DB_NAME:-refurl_benchmark}"
PORT="${BENCH_PORT:-18090}"
CONCURRENCY="${BENCH_CONCURRENCY:-50}"
DURATION="${BENCH_DURATION:-10s}"
LOGIN_REQUESTS="${BENCH_LOGIN_REQUESTS:-200}"
JWT_SECRET="benchmark-only-secret-$(date +%s)-padding-to-64-bytes-xxxxxxxxxxxxxxxxx"
BASE="http://localhost:${PORT}/api"
HEY="${HEY:-$(command -v hey || echo "${HOME}/go/bin/hey")}"

ALL_STACKS=(express go rust java flask dotnet laravel)

log() { printf '\n==> %s\n' "$*" >&2; }

psql_admin() {
    PGPASSWORD="${DB_PASSWORD}" psql -h "${DB_HOST}" -p "${DB_PORT}" -U "${DB_USER}" \
        -v ON_ERROR_STOP=1 -q "$@"
}

reset_database() {
    psql_admin -d postgres -c "DROP DATABASE IF EXISTS \"${DB_NAME}\" WITH (FORCE);"
    psql_admin -d postgres -c "CREATE DATABASE \"${DB_NAME}\";"
    local file
    for file in "${ROOT}"/database/migrations/*.sql "${ROOT}"/database/seeds/common/*.sql; do
        psql_admin -d "${DB_NAME}" -f "${file}"
    done
}

# Release builds and production settings, so the numbers mean something.
configure_stack() {
    local stack="$1"
    export PORT APP_PORT="${PORT}" API_PREFIX=/api JWT_SECRET
    export DB_HOST DB_PORT DB_USER DB_PASSWORD DB_NAME DB_DRIVER=postgres DB_SSL_MODE=disable
    export NODE_ENV=production APP_ENV=production APP_DEBUG=false
    export CORS_ALLOWED_ORIGINS=http://localhost:5173
    export RATE_LIMIT_ENABLED=false LOG_LEVEL=warn
    unset DATABASE_URL

    case "${stack}" in
        express)
            STACK_DIR="${ROOT}/apps/api/express-typescript-api"
            build_stack() { npm ci --no-audit --no-fund --silent && npx tsc -p tsconfig.json; }
            start_stack() { exec node dist/server.js; }
            ;;
        go)
            STACK_DIR="${ROOT}/apps/api/go-api"
            build_stack() { go build -trimpath -o bin/api ./cmd/api; }
            start_stack() { exec ./bin/api; }
            ;;
        rust)
            STACK_DIR="${ROOT}/apps/api/rust-axum-api"
            build_stack() { cargo build --release --locked --quiet; }
            start_stack() {
                DATABASE_URL="postgres://${DB_USER}:${DB_PASSWORD}@${DB_HOST}:${DB_PORT}/${DB_NAME}?sslmode=disable" \
                    PUBLIC_BASE_URL="http://localhost:${PORT}" \
                    exec ./target/release/refurl-api
            }
            ;;
        java)
            STACK_DIR="${ROOT}/apps/api/java-spring-boot-api"
            build_stack() { mvn -B -q -DskipTests package; }
            start_stack() { exec java -jar target/java-spring-boot-api-1.0.0.jar; }
            ;;
        flask)
            STACK_DIR="${ROOT}/apps/api/python-flask-api"
            build_stack() {
                [ -x .venv/bin/python ] || python3 -m venv .venv
                .venv/bin/pip install -q --disable-pip-version-check -r requirements.txt \
                    && .venv/bin/pip install -q --disable-pip-version-check --no-deps -e .
            }
            start_stack() { exec .venv/bin/gunicorn -c gunicorn.conf.py "refurl:create_app()"; }
            ;;
        dotnet)
            STACK_DIR="${ROOT}/apps/api/dotnet-minimal-api"
            build_stack() { dotnet publish src/RefUrl.Api -c Release -o out --nologo -v quiet; }
            start_stack() { exec dotnet out/RefUrl.Api.dll; }
            ;;
        laravel)
            STACK_DIR="${ROOT}/apps/api/php-laravel-api"
            build_stack() {
                composer install --no-interaction --no-progress --prefer-dist --quiet \
                    && php artisan config:cache -q && php artisan route:cache -q
            }
            # The built-in server with four workers and OPcache on, as any
            # production PHP has it. Production runs PHP-FPM behind a web
            # server, which this does not measure.
            start_stack() {
                mkdir -p "${OUT_DIR}/php.d"
                printf 'opcache.enable=1\nopcache.enable_cli=1\nopcache.validate_timestamps=0\n' \
                    >"${OUT_DIR}/php.d/zz-benchmark.ini"
                PHP_INI_SCAN_DIR=":${OUT_DIR}/php.d" PHP_CLI_SERVER_WORKERS=4 \
                    exec php artisan serve --no-reload --host=127.0.0.1 --port="${PORT}"
            }
            ;;
        *)
            echo "Unknown stack: ${stack}" >&2
            exit 2
            ;;
    esac
}

SERVER_PID=""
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
trap stop_server EXIT INT TERM

# Resident memory of the whole process group (workers included), in MiB.
rss_mib() {
    ps -o rss= -g "${SERVER_PID}" 2>/dev/null | awk '{s+=$1} END {printf "%d", s/1024}'
}

# Samples memory until the file named by $1 exists, and prints the peak.
peak_rss() {
    local stop_file="$1" peak=0 now
    while [ ! -e "${stop_file}" ]; do
        now="$(rss_mib)"
        [ "${now:-0}" -gt "${peak}" ] && peak="${now}"
        sleep 0.25
    done
    echo "${peak}"
}

# Runs hey and prints "rps p50_ms p99_ms non2xx_or_3xx".
load() {
    local raw
    raw="$("${HEY}" "$@" 2>&1)"
    echo "${raw}" >>"${RESULT_FILE}"
    awk '
        /Requests\/sec:/ { rps = $2 }
        /^ +50%+ in/ { p50 = $3 * 1000 }
        /^ +99%+ in/ { p99 = $3 * 1000 }
        /^ +\[[0-9]+\]/ { code = substr($1, 2, 3); if (code !~ /^[23]/) bad += $2 }
        /^ +\[[0-9]+\]\t/ { }
        /^Error distribution:/ { errors = 1; next }
        errors && /^ +\[[0-9]+\]/ { bad += substr($1, 2) }
        END { printf "%d %.1f %.1f %d\n", rps, p50, p99, bad + 0 }
    ' <<<"${raw}"
}

run_stack() {
    local stack="$1"
    configure_stack "${stack}"
    RESULT_FILE="${OUT_DIR}/${stack}.txt"
    mkdir -p "${OUT_DIR}"
    : >"${RESULT_FILE}"

    log "${stack}: database"
    reset_database >/dev/null
    if [ "${BENCH_SKIP_BUILD:-0}" = 1 ]; then
        log "${stack}: skipping the build (BENCH_SKIP_BUILD=1)"
    else
        log "${stack}: release build"
        (cd "${STACK_DIR}" && build_stack) >&2
    fi

    log "${stack}: start"
    local started
    started="$(date +%s%N)"
    (cd "${STACK_DIR}" && setsid bash -c "$(declare -f start_stack); start_stack") \
        >"${OUT_DIR}/${stack}.log" 2>&1 &
    SERVER_PID=$!
    until curl -fsS -o /dev/null "${BASE}/health" 2>/dev/null; do
        kill -0 "${SERVER_PID}" 2>/dev/null || { tail -n 30 "${OUT_DIR}/${stack}.log" >&2; return 1; }
        sleep 0.05
    done
    local startup_ms=$(( ($(date +%s%N) - started) / 1000000 ))
    sleep 2
    local idle_mib
    idle_mib="$(rss_mib)"

    # Fixtures: one account and one short link.
    curl -fsS -o /dev/null -H 'Content-Type: application/json' \
        -d '{"name":"Bench","email":"bench@example.com","password":"Corr3ct-Horse-Battery!"}' \
        "${BASE}/auth/register"
    curl -fsS -o /dev/null -H 'Content-Type: application/json' \
        -d '{"original_url":"https://example.com/landing","short_code":"bench1"}' \
        "${BASE}/urls/shorten"

    log "${stack}: warm-up"
    "${HEY}" -z 3s -c "${CONCURRENCY}" "${BASE}/health" >/dev/null 2>&1
    "${HEY}" -z 3s -c "${CONCURRENCY}" -disable-redirects "${BASE}/urls/go/bench1" >/dev/null 2>&1

    local stop_file
    stop_file="$(mktemp -u)"
    peak_rss "${stop_file}" >"${stop_file}.peak" &
    local sampler=$!

    log "${stack}: scenarios"
    local health redirect shorten login
    echo "## health" >>"${RESULT_FILE}"
    health="$(load -z "${DURATION}" -c "${CONCURRENCY}" "${BASE}/health")"
    echo "## redirect" >>"${RESULT_FILE}"
    redirect="$(load -z "${DURATION}" -c "${CONCURRENCY}" -disable-redirects "${BASE}/urls/go/bench1")"
    echo "## shorten" >>"${RESULT_FILE}"
    shorten="$(load -z "${DURATION}" -c "${CONCURRENCY}" -m POST -T application/json \
        -d '{"original_url":"https://example.com/a-fairly-ordinary-landing-page"}' "${BASE}/urls/shorten")"
    echo "## login" >>"${RESULT_FILE}"
    login="$(load -n "${LOGIN_REQUESTS}" -c 10 -m POST -T application/json \
        -d '{"email":"bench@example.com","password":"Corr3ct-Horse-Battery!"}' "${BASE}/auth/login")"

    touch "${stop_file}"
    wait "${sampler}" || true
    local peak_mib
    peak_mib="$(cat "${stop_file}.peak")"
    rm -f "${stop_file}" "${stop_file}.peak"
    stop_server

    # stack startup idle peak | rps p50 p99 bad for each scenario
    echo "${stack} ${startup_ms} ${idle_mib} ${peak_mib} | ${health} | ${redirect} | ${shorten} | ${login}"
}

[ "$#" -gt 0 ] || { echo "Usage: $0 <stack>... | all" >&2; exit 2; }
[ "$1" = "all" ] && set -- "${ALL_STACKS[@]}"
[ -x "${HEY}" ] || { echo "hey not found: go install github.com/rakyll/hey@latest" >&2; exit 1; }

rows=()
for stack in "$@"; do
    if row="$(run_stack "${stack}")"; then
        rows+=("${row}")
    else
        echo "${stack} failed; see ${OUT_DIR}/${stack}.log" >&2
        stop_server
    fi
done

{
    echo "| Stack | Start-up | Idle RSS | Peak RSS | Health req/s | Redirect req/s (p99) | Shorten req/s (p99) | Login req/s (p99) | Errors |"
    echo "|---|---:|---:|---:|---:|---:|---:|---:|---:|"
    for row in "${rows[@]}"; do
        read -r stack startup idle peak _ h_rps _ _ h_bad _ r_rps _ r_p99 r_bad _ s_rps _ s_p99 s_bad _ l_rps _ l_p99 l_bad <<<"${row}"
        echo "| ${stack} | ${startup} ms | ${idle} MiB | ${peak} MiB | ${h_rps} | ${r_rps} (${r_p99} ms) | ${s_rps} (${s_p99} ms) | ${l_rps} (${l_p99} ms) | $((h_bad + r_bad + s_bad + l_bad)) |"
    done
} | tee "${OUT_DIR}/summary.md"
