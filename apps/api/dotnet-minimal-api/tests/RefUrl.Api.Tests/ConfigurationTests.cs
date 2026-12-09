using Microsoft.Extensions.Configuration;
using RefUrl.Api.Configuration;

namespace RefUrl.Api.Tests;

public class ConfigurationTests
{
    private static AppSettings Load(params (string Key, string Value)[] values) =>
        AppSettings.From(new ConfigurationBuilder()
            .AddInMemoryCollection(values.Select(v => new KeyValuePair<string, string?>(v.Key, v.Value)))
            .Build());

    [Fact]
    public void Defaults_work_for_development()
    {
        var settings = Load();
        Assert.Equal("development", settings.Environment);
        Assert.Equal(8080, settings.Port);
        Assert.Equal("/api", settings.ApiPrefix);
        Assert.Contains("Host=localhost", settings.ConnectionString, StringComparison.Ordinal);
    }

    [Fact]
    public void Assembles_the_shared_db_variables()
    {
        var settings = Load(("DB_HOST", "db"), ("DB_PORT", "6543"), ("DB_USER", "app"), ("DB_PASSWORD", "p;ss"), ("DB_SSL_MODE", "require"));
        var builder = new Npgsql.NpgsqlConnectionStringBuilder(settings.ConnectionString);
        Assert.Equal("db", builder.Host);
        Assert.Equal(6543, builder.Port);
        Assert.Equal("app", builder.Username);
        Assert.Equal("p;ss", builder.Password);
        Assert.Equal(Npgsql.SslMode.Require, builder.SslMode);
    }

    [Fact]
    public void Accepts_a_libpq_database_url()
    {
        var builder = new Npgsql.NpgsqlConnectionStringBuilder(
            Load(("DATABASE_URL", "postgres://u:p%40ss@h:5433/d?sslmode=disable")).ConnectionString);
        Assert.Equal("h", builder.Host);
        Assert.Equal(5433, builder.Port);
        Assert.Equal("d", builder.Database);
        Assert.Equal("p@ss", builder.Password);
    }

    [Fact]
    public void Production_requires_a_real_secret()
    {
        Assert.Throws<ConfigurationException>(() => Load(("APP_ENV", "production")));
        Assert.Throws<ConfigurationException>(() => Load(("APP_ENV", "production"), ("JWT_SECRET", "short")));
        Assert.Equal("production", Load(("APP_ENV", "prod"), ("JWT_SECRET", new string('x', 48))).Environment);
    }

    [Fact]
    public void Production_refuses_a_wildcard_origin() =>
        Assert.Throws<ConfigurationException>(() =>
            Load(("APP_ENV", "production"), ("JWT_SECRET", new string('x', 48)), ("CORS_ALLOWED_ORIGINS", "*")));

    [Theory]
    [InlineData("APP_ENV", "staging")]
    [InlineData("PORT", "eighty")]
    [InlineData("SHORT_CODE_LENGTH", "11")]
    [InlineData("DB_DRIVER", "mysql")]
    [InlineData("TRUST_PROXY", "maybe")]
    public void Rejects_nonsense(string key, string value) =>
        Assert.Throws<ConfigurationException>(() => Load((key, value)));

    [Theory]
    [InlineData("45s", 45)]
    [InlineData("30m", 1800)]
    [InlineData("24h", 86400)]
    [InlineData("7d", 604800)]
    [InlineData("3600", 3600)]
    public void Parses_durations(string raw, int seconds) =>
        Assert.Equal(TimeSpan.FromSeconds(seconds), AppSettings.ParseDuration(raw));

    [Theory]
    [InlineData("")]
    [InlineData("soon")]
    [InlineData("-1h")]
    [InlineData("0")]
    public void Rejects_bad_durations(string raw) =>
        Assert.Throws<ConfigurationException>(() => AppSettings.ParseDuration(raw));

    [Fact]
    public void Normalises_the_prefix()
    {
        Assert.Equal("/v1", Load(("API_PREFIX", "v1/")).ApiPrefix);
        Assert.Equal("", Load(("API_PREFIX", "/")).ApiPrefix);
    }
}
