using Microsoft.EntityFrameworkCore;
using RefUrl.Api.Data;
using RefUrl.Api.Http;
using RefUrl.Api.Security;
using RefUrl.Api.Validation;

namespace RefUrl.Api.Features.Auth;

public sealed record UserResponse(long Id, string Email, string Name)
{
    // Never the password hash: the contract forbids it in any response.
    public static UserResponse From(User user) => new(user.Id, user.Email, user.Name);
}

public sealed record AuthResponse(UserResponse User, string Token);

public sealed partial class AuthService(
    RefUrlDbContext db, PasswordHasher passwords, TokenService tokens, ILogger<AuthService> logger)
{
    /// <summary>One message for both failures, so sign-in does not reveal who is registered.</summary>
    public const string InvalidCredentials = "Invalid email or password";
    private const string EmailTaken = "An account with that email already exists";

    public async Task<AuthResponse> RegisterAsync(Registration registration, CancellationToken cancellationToken)
    {
        if (await db.Users.AnyAsync(u => u.Email == registration.Email, cancellationToken))
        {
            throw ApiException.Conflict(EmailTaken);
        }

        var user = new User
        {
            Email = registration.Email,
            Name = registration.Name,
            Password = PasswordHasher.Hash(registration.Password),
        };
        db.Users.Add(user);
        try
        {
            await db.SaveChangesAsync(cancellationToken);
        }
        catch (DbUpdateException ex) when (Database.IsUniqueViolation(ex, "email"))
        {
            // Two registrations raced past the check; the unique index decided.
            throw ApiException.Conflict(EmailTaken);
        }

        LogRegistered(logger, user.Id);
        return new AuthResponse(UserResponse.From(user), tokens.Issue(user.Id));
    }

    public async Task<AuthResponse> LoginAsync(Credentials credentials, CancellationToken cancellationToken)
    {
        var user = await db.Users.SingleOrDefaultAsync(u => u.Email == credentials.Email, cancellationToken);

        // An unknown email is verified against a decoy, so both paths cost the same.
        if (!passwords.Verify(user?.Password, credentials.Password) || user is null)
        {
            LogFailedSignIn(logger);
            throw ApiException.Unauthorized(InvalidCredentials);
        }

        if (PasswordHasher.NeedsRehash(user.Password))
        {
            user.Password = PasswordHasher.Hash(credentials.Password);
            await db.SaveChangesAsync(cancellationToken);
        }

        return new AuthResponse(UserResponse.From(user), tokens.Issue(user.Id));
    }

    [LoggerMessage(Level = LogLevel.Information, Message = "Registered user {UserId}")]
    private static partial void LogRegistered(ILogger logger, long userId);

    [LoggerMessage(Level = LogLevel.Information, Message = "Failed sign-in")]
    private static partial void LogFailedSignIn(ILogger logger);
}
