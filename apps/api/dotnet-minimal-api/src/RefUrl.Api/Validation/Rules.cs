using System.Text.RegularExpressions;

namespace RefUrl.Api.Validation;

/// <summary>
/// The input rules. Each returns null when the value passes, or the message
/// for <c>error.details</c>.
/// </summary>
public static partial class Rules
{
    public const int VarcharMax = 255;
    public const int PasswordMin = 12;
    /// <summary>Argon2 reads the whole password, so an unbounded one burns CPU for free.</summary>
    public const int PasswordMax = 256;
    public const int ShortCodeMin = 4;
    /// <summary><c>urls.short_code</c> is <c>varchar(10)</c>.</summary>
    public const int ShortCodeMax = 10;

    /// <summary>Codes the frontend and the API route to something else.</summary>
    private static readonly HashSet<string> ReservedShortCodes = new(StringComparer.OrdinalIgnoreCase)
    {
        "admin", "api", "assets", "auth", "dashboard", "docs", "go", "health",
        "login", "logout", "register", "static", "urls",
    };

    // Letters, digits, - and _. No . or /, so a code can never change the
    // shape of the path it is substituted into.
    [GeneratedRegex("^[A-Za-z0-9_-]+$")]
    private static partial Regex ShortCodePattern();

    public static string? Text(string value, bool required, int maxLength = VarcharMax)
    {
        if (required && value.Length == 0)
        {
            return "must not be empty";
        }
        if (value.Length > maxLength)
        {
            return $"must be at most {maxLength} characters long";
        }
        return value.Any(char.IsControl) ? "must not contain control characters" : null;
    }

    /// <summary>
    /// One @, something either side, a dot in the domain, no whitespace.
    /// Stricter grammars reject addresses that work; the only real proof of an
    /// address is a delivered message.
    /// </summary>
    public static string? Email(string value)
    {
        if (value.Length == 0)
        {
            return "must not be empty";
        }
        if (value.Length > VarcharMax)
        {
            return $"must be at most {VarcharMax} characters long";
        }
        if (value.Any(char.IsWhiteSpace))
        {
            return "must not contain whitespace";
        }
        var parts = value.Split('@');
        if (parts.Length != 2)
        {
            return "must contain exactly one @";
        }
        if (parts[0].Length == 0)
        {
            return "must have a local part before the @";
        }
        var domain = parts[1];
        if (domain.Length < 3 || !domain.Contains('.', StringComparison.Ordinal) || domain.StartsWith('.') || domain.EndsWith('.'))
        {
            return "must have a valid domain after the @";
        }
        return null;
    }

    /// <summary>
    /// Length is the only rule worth enforcing: composition rules push people
    /// towards predictable substitutions.
    /// </summary>
    public static string? Password(string value) => value.Length switch
    {
        < PasswordMin => $"must be at least {PasswordMin} characters long",
        > PasswordMax => $"must be at most {PasswordMax} characters long",
        _ => null,
    };

    /// <summary>
    /// Only absolute http(s) URLs with a host and no credentials. A stored
    /// <c>javascript:</c> or <c>data:</c> URL would turn every short link into a
    /// cross-site scripting vector, and <c>file:</c> into a local file probe.
    /// </summary>
    public static string? RedirectUrl(string value, int maxLength)
    {
        if (value.Length == 0)
        {
            return "must not be empty";
        }
        if (value.Length > maxLength)
        {
            return $"must be at most {maxLength} characters long";
        }
        if (value.Any(c => char.IsWhiteSpace(c) || char.IsControl(c)))
        {
            return "must not contain whitespace or control characters";
        }
        if (!Uri.TryCreate(value, UriKind.Absolute, out var uri) || value.StartsWith('/'))
        {
            return "must be an absolute URL";
        }
        if (uri.Scheme != Uri.UriSchemeHttp && uri.Scheme != Uri.UriSchemeHttps)
        {
            return $"scheme '{uri.Scheme}' is not allowed, use http or https";
        }
        if (string.IsNullOrEmpty(uri.Host))
        {
            return "must include a host";
        }
        return uri.UserInfo.Length > 0 ? "must not embed credentials" : null;
    }

    public static string? ShortCode(string value)
    {
        if (value.Length is < ShortCodeMin or > ShortCodeMax)
        {
            return $"must be between {ShortCodeMin} and {ShortCodeMax} characters long";
        }
        if (!ShortCodePattern().IsMatch(value))
        {
            return "may only contain letters, digits, - and _";
        }
        return ReservedShortCodes.Contains(value) ? "is reserved" : null;
    }
}
