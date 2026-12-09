using System.Text;
using Microsoft.IdentityModel.JsonWebTokens;
using Microsoft.IdentityModel.Tokens;
using RefUrl.Api.Configuration;
using RefUrl.Api.Security;

namespace RefUrl.Api.Tests;

public class SecurityTests
{
    private const string Password = "Corr3ct-Horse-Battery!";
    private readonly PasswordHasher _hasher = new();

    [Fact]
    public void Hashes_with_argon2id_and_verifies()
    {
        var hash = PasswordHasher.Hash(Password);
        Assert.StartsWith("$argon2id$v=19$m=19456,t=2,p=1$", hash, StringComparison.Ordinal);
        Assert.True(_hasher.Verify(hash, Password));
        Assert.False(_hasher.Verify(hash, "wrong-password-123"));
        Assert.False(PasswordHasher.NeedsRehash(hash));
    }

    [Fact]
    public void Reads_argon2id_hashes_written_by_the_rust_and_flask_backends()
    {
        // argon2-cffi (Flask) with the same parameters, for "Corr3ct-Horse-Battery!".
        const string flask = "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHRzb21lc2FsdA$RIxpfII8fGZEgjfqMrFuYo9dsPmaSTWNC5HN/wptpWw";
        Assert.True(_hasher.Verify(flask, Password));
        Assert.False(_hasher.Verify(flask, "wrong-password-123"));
        Assert.False(PasswordHasher.NeedsRehash(flask));
    }

    [Fact]
    public void Reads_bcrypt_hashes_written_by_the_other_backends_and_keeps_them()
    {
        var hash = BCrypt.Net.BCrypt.HashPassword(Password, workFactor: 4);
        var goStyle = "$2a$" + hash[4..];
        foreach (var stored in new[] { hash, goStyle })
        {
            Assert.True(_hasher.Verify(stored, Password));
            Assert.False(_hasher.Verify(stored, "wrong-password-123"));
            Assert.False(PasswordHasher.NeedsRehash(stored));
        }
    }

    [Theory]
    [InlineData("dummypassword")]
    [InlineData("$argon2id$garbage")]
    [InlineData("$2a$garbage")]
    [InlineData(null)]
    public void Never_matches_a_malformed_or_missing_hash(string? stored) =>
        Assert.False(_hasher.Verify(stored, "dummypassword"));

    [Fact]
    public void Generated_codes_are_alphanumeric_and_distinct()
    {
        var codes = Enumerable.Range(0, 1000).Select(_ => ShortCodeGenerator.Generate(6)).ToHashSet();
        Assert.Equal(1000, codes.Count);
        Assert.All(codes, code => Assert.Matches("^[A-Za-z0-9]{6}$", code));
    }

    [Fact]
    public async Task Issues_tokens_the_validator_accepts_and_refuses_others()
    {
        var settings = new AppSettings { JwtSecret = new string('s', 40) };
        var tokens = new TokenService(settings, TimeProvider.System);
        var handler = new JsonWebTokenHandler();

        var valid = await handler.ValidateTokenAsync(tokens.Issue(42), tokens.ValidationParameters());
        Assert.True(valid.IsValid);
        Assert.Equal("42", valid.ClaimsIdentity.FindFirst(JwtRegisteredClaimNames.Sub)?.Value);

        var otherAudience = new TokenService(settings with { JwtAudience = "another-api" }, TimeProvider.System).Issue(1);
        Assert.False((await handler.ValidateTokenAsync(otherAudience, tokens.ValidationParameters())).IsValid);

        var otherKey = new TokenService(settings with { JwtSecret = new string('x', 40) }, TimeProvider.System).Issue(1);
        Assert.False((await handler.ValidateTokenAsync(otherKey, tokens.ValidationParameters())).IsValid);

        var unsigned = handler.CreateToken(new SecurityTokenDescriptor
        {
            Claims = new Dictionary<string, object> { ["sub"] = "1", ["jti"] = "x" },
            Issuer = "refurl",
            Audience = "refurl-api",
            Expires = DateTime.UtcNow.AddMinutes(5),
        });
        Assert.False((await handler.ValidateTokenAsync(unsigned, tokens.ValidationParameters())).IsValid);

        var hs512 = handler.CreateToken(new SecurityTokenDescriptor
        {
            Claims = new Dictionary<string, object> { ["sub"] = "1", ["jti"] = "x" },
            Issuer = "refurl",
            Audience = "refurl-api",
            Expires = DateTime.UtcNow.AddMinutes(5),
            SigningCredentials = new SigningCredentials(
                new SymmetricSecurityKey(Encoding.UTF8.GetBytes(new string('s', 64))), SecurityAlgorithms.HmacSha512),
        });
        Assert.False((await handler.ValidateTokenAsync(hs512, tokens.ValidationParameters())).IsValid);
    }
}
