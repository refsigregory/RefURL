using System.Security.Cryptography;
using Isopoh.Cryptography.Argon2;

namespace RefUrl.Api.Security;

/// <summary>
/// New passwords are hashed with Argon2id at the OWASP baseline (19 MiB, two
/// passes, one lane), the format the Rust and Flask backends write. bcrypt
/// hashes written by the Go, Express and Java backends are verified too and
/// left as they are, so an account keeps working on every backend that shares
/// the database.
/// </summary>
public sealed class PasswordHasher
{
    private const int TimeCost = 2;
    private const int MemoryCostKiB = 19 * 1024;
    private const int Parallelism = 1;

    // Verified when an email is unknown, so a failed sign-in costs the same
    // either way and timing does not reveal who is registered.
    private readonly Lazy<string> _decoy = new(() => Hash(Convert.ToBase64String(RandomNumberGenerator.GetBytes(24))));

    public static string Hash(string password) =>
        Argon2.Hash(password, TimeCost, MemoryCostKiB, Parallelism, Argon2Type.HybridAddressing, 32);

    /// <summary>
    /// True when <paramref name="password"/> matches. A missing hash is checked
    /// against the decoy, and malformed stored values, such as the seed's
    /// placeholder, never match and never throw.
    /// </summary>
    public bool Verify(string? storedHash, string password)
    {
        if (storedHash is null)
        {
            _ = Argon2.Verify(_decoy.Value, password);
            return false;
        }

        try
        {
            if (IsBcrypt(storedHash))
            {
                return BCrypt.Net.BCrypt.Verify(password, storedHash);
            }
            return storedHash.StartsWith("$argon2", StringComparison.Ordinal) && Argon2.Verify(storedHash, password);
        }
        catch (Exception ex) when (ex is FormatException or ArgumentException or BCrypt.Net.SaltParseException)
        {
            return false;
        }
    }

    /// <summary>True for an Argon2 hash made with other parameters. bcrypt is kept.</summary>
    public static bool NeedsRehash(string storedHash)
    {
        if (IsBcrypt(storedHash))
        {
            return false;
        }
        return !storedHash.StartsWith(
            $"$argon2id$v=19$m={MemoryCostKiB},t={TimeCost},p={Parallelism}$", StringComparison.Ordinal);
    }

    private static bool IsBcrypt(string hash) =>
        hash.StartsWith("$2a$", StringComparison.Ordinal)
        || hash.StartsWith("$2b$", StringComparison.Ordinal)
        || hash.StartsWith("$2y$", StringComparison.Ordinal);
}
