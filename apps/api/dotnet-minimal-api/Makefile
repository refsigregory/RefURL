.PHONY: restore build run watch test format format-check audit publish check clean

restore:
	dotnet restore

build:
	dotnet build --no-restore

# Run the API (reads the environment, see env.example)
run:
	dotnet run --project src/RefUrl.Api

# Run with reload on change
watch:
	dotnet watch --project src/RefUrl.Api

# Unit and HTTP tests (xUnit, in-memory SQLite)
test:
	dotnet test

format:
	dotnet format

format-check:
	dotnet format --verify-no-changes

# Known vulnerabilities in the dependency tree, direct and transitive
audit:
	dotnet list package --vulnerable --include-transitive

# Framework-dependent release build in ./out
publish:
	dotnet publish src/RefUrl.Api -c Release -o out

# What CI runs: analyzers as errors, formatting and tests
check: format-check test

clean:
	dotnet clean
	rm -rf out
