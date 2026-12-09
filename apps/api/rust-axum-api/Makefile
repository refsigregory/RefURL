.PHONY: build release run watch test test-unit lint fmt fmt-check audit check clean help

# Build the application
build:
	cargo build

# Optimised build
release:
	cargo build --release

# Run the application
run:
	cargo run

# Run with reload on change (cargo install cargo-watch)
watch:
	cargo watch -x run

# Every test, including the integration suite
test:
	cargo test --all-features

# Unit tests only
test-unit:
	cargo test --lib

# Lint, treating warnings as errors
lint:
	cargo clippy --all-features --all-targets -- -D warnings

# Format
fmt:
	cargo fmt

fmt-check:
	cargo fmt --check

# Advisories in the dependency tree (cargo install cargo-audit)
audit:
	cargo audit

# What CI should run
check: fmt-check lint test

clean:
	cargo clean

help:
	@echo "Available commands:"
	@echo "  make build      - Build the application"
	@echo "  make release    - Optimised build"
	@echo "  make run        - Run the application"
	@echo "  make watch      - Run with reload on change"
	@echo "  make test       - Run every test"
	@echo "  make test-unit  - Run the unit tests only"
	@echo "  make lint       - Run clippy with warnings as errors"
	@echo "  make fmt        - Format the code"
	@echo "  make fmt-check  - Check formatting"
	@echo "  make audit      - Check dependencies for advisories"
	@echo "  make check      - Format check, lint and tests"
	@echo "  make clean      - Remove build artifacts"
