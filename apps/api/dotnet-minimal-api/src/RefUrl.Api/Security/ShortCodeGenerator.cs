using System.Security.Cryptography;

namespace RefUrl.Api.Security;

/// <summary>
/// Codes come from the OS random source rather than a counter: a sequential
/// code would let anyone walk every link in the system. Case-sensitive
/// alphanumerics give 62 symbols, so six characters are about 5.7e10
/// possibilities. A vanity code may also use - and _, but generated ones get
/// read aloud.
/// </summary>
public static class ShortCodeGenerator
{
    private const string Alphabet = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

    public static string Generate(int length) => RandomNumberGenerator.GetString(Alphabet, length);
}
