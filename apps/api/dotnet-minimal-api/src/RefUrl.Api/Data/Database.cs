using Microsoft.EntityFrameworkCore;

namespace RefUrl.Api.Data;

internal static class Database
{
    /// <summary>
    /// True when a save failed on a unique index over <paramref name="column"/>:
    /// Postgres names the index (<c>idx_short_code</c>), SQLite the column.
    /// </summary>
    public static bool IsUniqueViolation(DbUpdateException exception, string column)
    {
        var inner = exception.InnerException;
        return inner switch
        {
            Npgsql.PostgresException pg => pg.SqlState == Npgsql.PostgresErrorCodes.UniqueViolation
                && (pg.ConstraintName?.Contains(column, StringComparison.Ordinal) ?? false),
            not null => inner.Message.Contains("UNIQUE", StringComparison.OrdinalIgnoreCase)
                && inner.Message.Contains(column, StringComparison.Ordinal),
            _ => false,
        };
    }
}
