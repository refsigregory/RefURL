.PHONY: install run test lint fmt audit check

# Dependencies from composer.lock
install:
	composer install

# Development server on PORT (8080)
run:
	php artisan serve --port=$${PORT:-8080}

# Unit and feature tests (PHPUnit, in-memory SQLite)
test:
	vendor/bin/phpunit

# Laravel Pint, the Laravel code style
lint:
	vendor/bin/pint --test

fmt:
	vendor/bin/pint

# Known vulnerabilities in the locked dependencies
audit:
	composer audit

# What CI runs
check: lint test
