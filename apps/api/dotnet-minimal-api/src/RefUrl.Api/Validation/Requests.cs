using RefUrl.Api.Http;

namespace RefUrl.Api.Validation;

/// <summary>Collects every failed rule before answering, so a client can fix them all at once.</summary>
internal sealed class Checks
{
    private readonly List<FieldError> _errors = [];

    public string? Required(string field, string? value, Func<string, string?> rule)
    {
        if (value is null)
        {
            _errors.Add(new FieldError(field, "is required"));
            return null;
        }
        return Optional(field, value, rule);
    }

    public string? Optional(string field, string? value, Func<string, string?> rule)
    {
        if (value is null)
        {
            return null;
        }
        if (rule(value) is { } message)
        {
            _errors.Add(new FieldError(field, message));
        }
        return value;
    }

    public void Add(string field, string message) => _errors.Add(new FieldError(field, message));

    public void ThrowIfAny()
    {
        if (_errors.Count > 0)
        {
            throw ApiException.Validation(_errors);
        }
    }
}

// Request bodies as they arrive. Every field is nullable so that a missing
// one is reported by name rather than failing the whole body. Unknown fields
// are ignored, so an older client keeps working when the contract grows.

public sealed record RegisterRequest(string? Name, string? Email, string? Password)
{
    public Registration Validate()
    {
        var checks = new Checks();
        var name = checks.Required("name", Name?.Trim(), v => Rules.Text(v, required: true));
        // Stored lowercased, so one mailbox cannot hold two accounts.
        var email = checks.Required("email", Email?.Trim().ToLowerInvariant(), Rules.Email);
        var password = checks.Required("password", Password, Rules.Password);
        checks.ThrowIfAny();
        return new Registration(name!, email!, password!);
    }
}

public sealed record Registration(string Name, string Email, string Password);

public sealed record LoginRequest(string? Email, string? Password)
{
    public Credentials Validate()
    {
        var checks = new Checks();
        var email = checks.Required("email", Email?.Trim().ToLowerInvariant(), _ => null);
        var password = checks.Required("password", Password, _ => null);
        checks.ThrowIfAny();
        // Truncated to the policy's maximum, so a huge password cannot burn CPU.
        return new Credentials(email!, password!.Length > Rules.PasswordMax ? password[..Rules.PasswordMax] : password);
    }
}

public sealed record Credentials(string Email, string Password);

public sealed record CreateUrlRequest(string? OriginalUrl, string? Title, string? ShortCode)
{
    public NewLink Validate(int maxUrlLength)
    {
        var checks = new Checks();
        var url = checks.Required("original_url", OriginalUrl?.Trim(), v => Rules.RedirectUrl(v, maxUrlLength));
        var title = checks.Optional("title", Title?.Trim(), v => Rules.Text(v, required: false));
        var code = checks.Optional("short_code", ShortCode?.Trim(), Rules.ShortCode);
        checks.ThrowIfAny();
        return new NewLink(url!, string.IsNullOrEmpty(title) ? null : title, code);
    }
}

public sealed record NewLink(string OriginalUrl, string? Title, string? ShortCode);

public sealed record UpdateUrlRequest(string? OriginalUrl, string? Title, string? ShortCode)
{
    public LinkChanges Validate(int maxUrlLength)
    {
        var checks = new Checks();
        var url = checks.Optional("original_url", OriginalUrl?.Trim(), v => Rules.RedirectUrl(v, maxUrlLength));
        var title = checks.Optional("title", Title?.Trim(), v => Rules.Text(v, required: false));
        var code = checks.Optional("short_code", ShortCode?.Trim(), Rules.ShortCode);
        if (url is null && title is null && code is null)
        {
            checks.Add("body", "must change at least one of original_url, short_code or title");
        }
        checks.ThrowIfAny();
        return new LinkChanges(url, title, code);
    }
}

public sealed record LinkChanges(string? OriginalUrl, string? Title, string? ShortCode);
