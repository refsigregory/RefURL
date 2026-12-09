using System.Security.Claims;
using System.Text;
using Microsoft.IdentityModel.JsonWebTokens;
using Microsoft.IdentityModel.Tokens;
using RefUrl.Api.Configuration;

namespace RefUrl.Api.Security;

/// <summary>
/// HS256 bearer tokens carrying <c>sub</c>, <c>iss</c>, <c>aud</c>, <c>iat</c>,
/// <c>exp</c> and <c>jti</c>. Issuing lives here; checking is the JwtBearer
/// handler's, configured by <see cref="ValidationParameters"/>.
/// </summary>
public sealed class TokenService(AppSettings settings, TimeProvider clock)
{
    private readonly SymmetricSecurityKey _key = new(Encoding.UTF8.GetBytes(settings.JwtSecret));
    private readonly JsonWebTokenHandler _handler = new();

    public string Issue(long userId)
    {
        var now = clock.GetUtcNow().UtcDateTime;
        return _handler.CreateToken(new SecurityTokenDescriptor
        {
            Subject = new ClaimsIdentity(
            [
                new Claim(JwtRegisteredClaimNames.Sub, userId.ToString(System.Globalization.CultureInfo.InvariantCulture)),
                new Claim(JwtRegisteredClaimNames.Jti, Guid.NewGuid().ToString("N")),
            ]),
            Issuer = settings.JwtIssuer,
            Audience = settings.JwtAudience,
            IssuedAt = now,
            NotBefore = now,
            Expires = now + settings.JwtLifetime,
            SigningCredentials = new SigningCredentials(_key, SecurityAlgorithms.HmacSha256),
        });
    }

    public TokenValidationParameters ValidationParameters() => new()
    {
        ValidateIssuer = true,
        ValidIssuer = settings.JwtIssuer,
        ValidateAudience = true,
        ValidAudience = settings.JwtAudience,
        ValidateLifetime = true,
        RequireExpirationTime = true,
        RequireSignedTokens = true,
        ValidateIssuerSigningKey = true,
        IssuerSigningKey = _key,
        // Pinning the algorithm refuses alg=none and key confusion.
        ValidAlgorithms = [SecurityAlgorithms.HmacSha256],
        ClockSkew = TimeSpan.FromSeconds(30),
        NameClaimType = JwtRegisteredClaimNames.Sub,
    };

    /// <summary>The user id of a validated principal, or null.</summary>
    public static long? UserId(ClaimsPrincipal principal)
    {
        if (principal.Identity?.IsAuthenticated != true)
        {
            return null;
        }
        var sub = principal.FindFirstValue(JwtRegisteredClaimNames.Sub);
        return long.TryParse(sub, System.Globalization.NumberStyles.None, System.Globalization.CultureInfo.InvariantCulture, out var id) && id > 0
            ? id
            : null;
    }
}
