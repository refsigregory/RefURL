.PHONY: install run dev test lint fmt fmt-check typecheck audit check clean

BIN := .venv/bin

# Create the virtualenv and install the pinned dependencies
install:
	python3 -m venv .venv
	$(BIN)/pip install -r requirements-dev.txt
	$(BIN)/pip install --no-deps -e .

# Production server
run:
	$(BIN)/gunicorn -c gunicorn.conf.py "refurl:create_app()"

# Development server with reload
dev:
	$(BIN)/flask --app "refurl:create_app()" run --debug --port $${PORT:-8080}

test:
	$(BIN)/pytest

lint:
	$(BIN)/ruff check .

fmt:
	$(BIN)/ruff format .
	$(BIN)/ruff check --fix .

fmt-check:
	$(BIN)/ruff format --check .

typecheck:
	$(BIN)/mypy

# Known vulnerabilities in the pinned dependencies (pip install pip-audit)
audit:
	$(BIN)/pip-audit -r requirements.txt

# What CI runs
check: fmt-check lint typecheck test

clean:
	rm -rf .venv .pytest_cache .mypy_cache .ruff_cache build dist src/refurl_flask_api.egg-info
