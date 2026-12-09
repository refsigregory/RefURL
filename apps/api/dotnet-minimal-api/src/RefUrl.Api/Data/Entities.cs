namespace RefUrl.Api.Data;

/// <summary>A row of <c>users</c>.</summary>
public sealed class User
{
    public long Id { get; set; }
    public required string Email { get; set; }
    /// <summary>An Argon2id or bcrypt hash; never serialised.</summary>
    public required string Password { get; set; }
    public required string Name { get; set; }
    public DateTime CreatedAt { get; set; }
    public DateTime UpdatedAt { get; set; }
}

/// <summary>A row of <c>urls</c>.</summary>
public sealed class Url
{
    public long Id { get; set; }
    /// <summary><c>users.id</c> of the creator, or null for an anonymous link.</summary>
    public long? Owner { get; set; }
    public required string OriginalUrl { get; set; }
    public required string ShortCode { get; set; }
    public string? Title { get; set; }
    public long Clicks { get; set; }
    public DateTime CreatedAt { get; set; }
    /// <summary>When the link was last followed.</summary>
    public DateTime ClicksAt { get; set; }
}

/// <summary>A row of <c>configs</c>: read-only settings seeded for display.</summary>
public sealed class AppConfig
{
    public long Id { get; set; }
    public required string Name { get; set; }
    public required string Value { get; set; }
}
