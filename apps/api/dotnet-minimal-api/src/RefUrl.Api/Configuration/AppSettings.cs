using System.Globalization;
using System.Text.RegularExpressions;

namespace RefUrl.Api.Configuration;

/// <summary>
/// Process configuration, read once at start-up. The names are the shared
/// environment variables every RefURL backend reads (<c>PORT</c>, <c>DB_HOST</c>,
/// <c>JWT_SECRET</c>, ...), so the repository's root <c>.env</c> works unchanged.
/// Every value has a development default, and a production process refuses to
/// start while it still relies on a development secret.
/// </summary>
public sealed record AppSettings
{
    public const string DevJwtSecret = "development-only-insecure-secret";
    public const int MinProductionSecretBytes = 32;

    public string Environment { get; init; } = "development";
    public string Host { get; init; } = "0.0.0.0";
    public int Port { get; init; } = 8080;
    public string ApiPrefix { get; init; } = "/api";
    public string PublicBaseUrl { get; init; } = "http://localhost:8080";
    public string ConnectionString { get; init; } = "";
    public int DbStatementTimeoutSeconds { get; init; } = 10;
    public string JwtSecret { get; init; } = DevJwtSecret;
    public TimeSpan JwtLifetime { get; init; } = TimeSpan.FromHours(24);
    public string JwtIssuer { get; init; } = "refurl";
    public string JwtAudience { get; init; } = "refurl-api";
    public IReadOnlyList<string> CorsAllowedOrigins { get; init; } =
        ["http://localhost:3000", "http://localhost:3001", "http://localhost:5173"];
    public bool RateLimitEnabled { get; init; } = true;
    public int RateLimitPerMinute { get; init; } = 120;
    public int RateLimitAuthPerMinute { get; init; } = 10;
    public bool TrustProxy { get; init; }
    public long MaxBodyBytes { get; init; } = 64 * 1024;
    public TimeSpan RequestTimeout { get; init; } = TimeSpan.FromSeconds(15);
    public int ShortCodeLength { get; init; } = 6;
    public int MaxUrlLength { get; init; } = 2048;
    public bool LogJson { get; init; }

    public bool IsProduction => Environment == "production";

    public static AppSettings From(IConfiguration configuration)
    {
        var reader = new Reader(configuration);

        var environmentRaw = reader.String("APP_ENV") ?? reader.String("ASPNETCORE_ENVIRONMENT") ?? "development";
        var environment = environmentRaw.Trim().ToLowerInvariant() switch
        {
            "development" or "dev" or "local" => "development",
            "test" or "testing" => "test",
            "production" or "prod" => "production",
            _ => throw new ConfigurationException(
                $"APP_ENV must be development, test or production, got '{environmentRaw}'"),
        };
        var production = environment == "production";

        var port = reader.Int("PORT") ?? reader.Int("APP_PORT") ?? 8080;

        var secret = reader.String("JWT_SECRET");
        if (secret is null)
        {
            if (production)
            {
                throw new ConfigurationException("JWT_SECRET is required when APP_ENV=production");
            }
            secret = DevJwtSecret;
        }
        if (production && System.Text.Encoding.UTF8.GetByteCount(secret) < MinProductionSecretBytes)
        {
            throw new ConfigurationException($"JWT_SECRET must be at least {MinProductionSecretBytes} bytes");
        }

        IReadOnlyList<string> origins = reader.String("CORS_ALLOWED_ORIGINS") is { } rawOrigins
            ? rawOrigins.Split(',', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)
            : production ? ["https://url.ref.si"] : new AppSettings().CorsAllowedOrigins;
        if (production && origins.Contains("*"))
        {
            throw new ConfigurationException("CORS_ALLOWED_ORIGINS must not be a wildcard in production");
        }

        var shortCodeLength = reader.Int("SHORT_CODE_LENGTH") ?? 6;
        if (shortCodeLength is < 4 or > 10)
        {
            throw new ConfigurationException("SHORT_CODE_LENGTH must be between 4 and 10");
        }

        return new AppSettings
        {
            Environment = environment,
            Host = reader.String("HOST") ?? "0.0.0.0",
            Port = port,
            ApiPrefix = NormalisePrefix(reader.String("API_PREFIX") ?? "/api"),
            PublicBaseUrl = (reader.String("PUBLIC_BASE_URL") ?? $"http://localhost:{port}").TrimEnd('/'),
            ConnectionString = BuildConnectionString(reader),
            DbStatementTimeoutSeconds = reader.Int("DB_STATEMENT_TIMEOUT_SECONDS") ?? 10,
            JwtSecret = secret,
            JwtLifetime = reader.Duration("JWT_EXPIRES_IN") ?? TimeSpan.FromHours(24),
            JwtIssuer = reader.String("JWT_ISSUER") ?? "refurl",
            JwtAudience = reader.String("JWT_AUDIENCE") ?? "refurl-api",
            CorsAllowedOrigins = origins,
            RateLimitEnabled = reader.Bool("RATE_LIMIT_ENABLED") ?? true,
            RateLimitPerMinute = reader.Int("RATE_LIMIT_PER_MINUTE") ?? 120,
            RateLimitAuthPerMinute = reader.Int("RATE_LIMIT_AUTH_PER_MINUTE") ?? 10,
            TrustProxy = reader.Bool("TRUST_PROXY") ?? false,
            MaxBodyBytes = reader.Int("MAX_BODY_BYTES") ?? 64 * 1024,
            RequestTimeout = TimeSpan.FromSeconds(reader.Int("REQUEST_TIMEOUT_SECONDS") ?? 15),
            ShortCodeLength = shortCodeLength,
            MaxUrlLength = reader.Int("MAX_URL_LENGTH") ?? 2048,
            LogJson = reader.Bool("LOG_FORMAT_JSON") ?? production,
        };
    }

    /// <summary>Seconds from <c>3600</c>, <c>45s</c>, <c>30m</c>, <c>24h</c> or <c>7d</c>.</summary>
    public static TimeSpan ParseDuration(string raw, string name = "duration")
    {
        var match = Regex.Match(raw.Trim(), @"^(\d+)\s*([smhd]?)$", RegexOptions.CultureInvariant);
        if (!match.Success || !long.TryParse(match.Groups[1].Value, CultureInfo.InvariantCulture, out var amount) || amount == 0)
        {
            throw new ConfigurationException($"{name} must look like 3600, 45s, 30m, 24h or 7d, got '{raw}'");
        }
        return match.Groups[2].Value switch
        {
            "m" => TimeSpan.FromMinutes(amount),
            "h" => TimeSpan.FromHours(amount),
            "d" => TimeSpan.FromDays(amount),
            _ => TimeSpan.FromSeconds(amount),
        };
    }

    internal static string NormalisePrefix(string prefix)
    {
        var trimmed = prefix.Trim().TrimEnd('/');
        if (trimmed.Length == 0)
        {
            return "";
        }
        return trimmed.StartsWith('/') ? trimmed : "/" + trimmed;
    }

    /// <summary>Prefers DATABASE_URL, otherwise assembles the shared DB_* parts.</summary>
    private static string BuildConnectionString(Reader reader)
    {
        if (reader.String("DATABASE_URL") is { } url)
        {
            return FromDatabaseUrl(url);
        }

        var driver = reader.String("DB_DRIVER") ?? "postgres";
        if (driver is not ("postgres" or "postgresql"))
        {
            throw new ConfigurationException($"DB_DRIVER={driver} is not supported by this backend; use postgres");
        }

        var builder = new Npgsql.NpgsqlConnectionStringBuilder
        {
            Host = reader.String("DB_HOST") ?? "localhost",
            Port = reader.Int("DB_PORT") ?? 5432,
            Database = reader.String("DB_NAME") ?? "refurl",
            Username = reader.String("DB_USER") ?? "postgres",
            Password = reader.String("DB_PASSWORD") ?? "password",
            SslMode = ParseSslMode(reader.String("DB_SSL_MODE") ?? "disable"),
            MaxPoolSize = reader.Int("DB_MAX_CONNECTIONS") ?? 10,
            Timeout = reader.Int("DB_ACQUIRE_TIMEOUT_SECONDS") ?? 5,
        };
        return builder.ConnectionString;
    }

    internal static string FromDatabaseUrl(string url)
    {
        if (!Uri.TryCreate(url, UriKind.Absolute, out var uri) || uri.Scheme is not ("postgres" or "postgresql"))
        {
            // Already a key=value connection string.
            return url;
        }

        var userInfo = uri.UserInfo.Split(':', 2);
        var builder = new Npgsql.NpgsqlConnectionStringBuilder
        {
            Host = uri.Host,
            Port = uri.IsDefaultPort || uri.Port < 0 ? 5432 : uri.Port,
            Database = Uri.UnescapeDataString(uri.AbsolutePath.TrimStart('/')),
            Username = Uri.UnescapeDataString(userInfo[0]),
        };
        if (userInfo.Length > 1)
        {
            builder.Password = Uri.UnescapeDataString(userInfo[1]);
        }
        foreach (var pair in uri.Query.TrimStart('?').Split('&', StringSplitOptions.RemoveEmptyEntries))
        {
            var parts = pair.Split('=', 2);
            if (parts.Length == 2 && parts[0].Equals("sslmode", StringComparison.OrdinalIgnoreCase))
            {
                builder.SslMode = ParseSslMode(Uri.UnescapeDataString(parts[1]));
            }
        }
        return builder.ConnectionString;
    }

    private static Npgsql.SslMode ParseSslMode(string raw) =>
        raw.Replace("-", "", StringComparison.Ordinal).ToLowerInvariant() switch
        {
            "disable" => Npgsql.SslMode.Disable,
            "allow" => Npgsql.SslMode.Allow,
            "prefer" => Npgsql.SslMode.Prefer,
            "require" => Npgsql.SslMode.Require,
            "verifyca" => Npgsql.SslMode.VerifyCA,
            "verifyfull" => Npgsql.SslMode.VerifyFull,
            _ => throw new ConfigurationException($"DB_SSL_MODE '{raw}' is not a libpq sslmode"),
        };

    private sealed class Reader(IConfiguration configuration)
    {
        public string? String(string name)
        {
            var value = configuration[name];
            return string.IsNullOrWhiteSpace(value) ? null : value.Trim();
        }

        public int? Int(string name)
        {
            var raw = String(name);
            if (raw is null)
            {
                return null;
            }
            if (!int.TryParse(raw, NumberStyles.None, CultureInfo.InvariantCulture, out var value))
            {
                throw new ConfigurationException($"{name} must be a whole number, got '{raw}'");
            }
            return value;
        }

        public bool? Bool(string name) => String(name)?.ToLowerInvariant() switch
        {
            null => null,
            "1" or "true" or "yes" or "on" => true,
            "0" or "false" or "no" or "off" => false,
            var other => throw new ConfigurationException($"{name} must be true or false, got '{other}'"),
        };

        public TimeSpan? Duration(string name) => String(name) is { } raw ? ParseDuration(raw, name) : null;
    }
}

/// <summary>A variable is missing or malformed; the process should not start.</summary>
public sealed class ConfigurationException(string message) : Exception(message);
