using Microsoft.EntityFrameworkCore;
using RefUrl.Api.Configuration;
using RefUrl.Api.Data;
using RefUrl.Api.Http;
using RefUrl.Api.Security;
using RefUrl.Api.Validation;

namespace RefUrl.Api.Features.Urls;

public sealed record UrlResponse(
    long Id,
    string OriginalUrl,
    string ShortCode,
    string ShortUrl,
    string? Title,
    long Clicks,
    DateTime CreatedAt,
    DateTime ClicksAt);

/// <summary>
/// Short links. Every owner-scoped query takes the owner, so a link that
/// belongs to someone else is indistinguishable from one that does not exist.
/// </summary>
public sealed partial class UrlService(RefUrlDbContext db, AppSettings settings, ILogger<UrlService> logger)
{
    private const int MaxGenerationAttempts = 8;
    private const string CodeTaken = "That short code is already taken";
    private const string NotFound = "URL not found";

    public async Task<UrlResponse> CreateAsync(long? owner, NewLink link, CancellationToken ct)
    {
        string code;
        if (link.ShortCode is not null)
        {
            if (await CodeExistsAsync(link.ShortCode, ct))
            {
                throw ApiException.Conflict(CodeTaken);
            }
            code = link.ShortCode;
        }
        else
        {
            code = await FreeCodeAsync(ct);
        }

        var url = new Url { Owner = owner, OriginalUrl = link.OriginalUrl, ShortCode = code, Title = link.Title };
        db.Urls.Add(url);
        await SaveAsync(ct);
        LogCreated(logger, url.Id);
        return ToResponse(url);
    }

    public async Task<IReadOnlyList<UrlResponse>> ListAsync(long owner, CancellationToken ct)
    {
        var urls = await db.Urls.AsNoTracking()
            .Where(u => u.Owner == owner)
            .OrderByDescending(u => u.CreatedAt).ThenByDescending(u => u.Id)
            .ToListAsync(ct);
        return urls.ConvertAll(ToResponse);
    }

    public async Task<UrlResponse> GetAsync(long owner, long id, CancellationToken ct) =>
        ToResponse(await FindOwnedAsync(owner, id, ct));

    public async Task<UrlResponse> UpdateAsync(long owner, long id, LinkChanges changes, CancellationToken ct)
    {
        var url = await FindOwnedAsync(owner, id, ct);
        if (changes.ShortCode is { } code && code != url.ShortCode && await CodeExistsAsync(code, ct))
        {
            throw ApiException.Conflict(CodeTaken);
        }

        url.OriginalUrl = changes.OriginalUrl ?? url.OriginalUrl;
        url.ShortCode = changes.ShortCode ?? url.ShortCode;
        if (changes.Title is not null)
        {
            url.Title = changes.Title;
        }
        await SaveAsync(ct);
        LogUpdated(logger, url.Id);
        return ToResponse(url);
    }

    public async Task DeleteAsync(long owner, long id, CancellationToken ct)
    {
        var deleted = await db.Urls.Where(u => u.Id == id && u.Owner == owner).ExecuteDeleteAsync(ct);
        if (deleted == 0)
        {
            throw ApiException.NotFound(NotFound);
        }
        LogDeleted(logger, id);
    }

    /// <summary>Counts a click and returns where to send the browser.</summary>
    public async Task<string> FollowAsync(string code, CancellationToken ct)
    {
        if (Rules.ShortCode(code) is not null)
        {
            throw ApiException.NotFound(NotFound);
        }

        // One statement, so concurrent clicks are never lost to a read-modify-write.
        var target = await db.Database
            .SqlQuery<string>($"""
                UPDATE urls SET clicks = clicks + 1, clicks_at = CURRENT_TIMESTAMP
                WHERE short_code = {code}
                RETURNING original_url AS "Value"
                """)
            .ToListAsync(ct);
        if (target.Count == 0)
        {
            throw ApiException.NotFound(NotFound);
        }

        // Rows written by a seed or another backend have not been through these
        // rules, so the target is checked again on the way out.
        if (Rules.RedirectUrl(target[0], settings.MaxUrlLength) is not null)
        {
            LogUnsafeRedirect(logger, code);
            throw ApiException.BadRequest("This link points somewhere that cannot be followed safely");
        }
        return target[0];
    }

    private async Task<Url> FindOwnedAsync(long owner, long id, CancellationToken ct) =>
        await db.Urls.SingleOrDefaultAsync(u => u.Id == id && u.Owner == owner, ct)
        ?? throw ApiException.NotFound(NotFound);

    private Task<bool> CodeExistsAsync(string code, CancellationToken ct) =>
        db.Urls.AnyAsync(u => u.ShortCode == code, ct);

    private async Task<string> FreeCodeAsync(CancellationToken ct)
    {
        for (var attempt = 0; attempt < MaxGenerationAttempts; attempt++)
        {
            var candidate = ShortCodeGenerator.Generate(settings.ShortCodeLength);
            // Never hand out a reserved word.
            if (Rules.ShortCode(candidate) is null && !await CodeExistsAsync(candidate, ct))
            {
                return candidate;
            }
            LogCollision(logger);
        }
        throw new InvalidOperationException($"No free short code in {MaxGenerationAttempts} attempts");
    }

    private async Task SaveAsync(CancellationToken ct)
    {
        try
        {
            await db.SaveChangesAsync(ct);
        }
        catch (DbUpdateException ex) when (Database.IsUniqueViolation(ex, "short_code"))
        {
            throw ApiException.Conflict(CodeTaken);
        }
    }

    private UrlResponse ToResponse(Url url) => new(
        url.Id,
        url.OriginalUrl,
        url.ShortCode,
        $"{settings.PublicBaseUrl}{settings.ApiPrefix}/urls/go/{url.ShortCode}",
        url.Title,
        url.Clicks,
        url.CreatedAt,
        url.ClicksAt);

    [LoggerMessage(Level = LogLevel.Information, Message = "Created short link {UrlId}")]
    private static partial void LogCreated(ILogger logger, long urlId);

    [LoggerMessage(Level = LogLevel.Information, Message = "Updated short link {UrlId}")]
    private static partial void LogUpdated(ILogger logger, long urlId);

    [LoggerMessage(Level = LogLevel.Information, Message = "Deleted short link {UrlId}")]
    private static partial void LogDeleted(ILogger logger, long urlId);

    [LoggerMessage(Level = LogLevel.Warning, Message = "Refused to redirect {ShortCode} to an unsafe stored URL")]
    private static partial void LogUnsafeRedirect(ILogger logger, string shortCode);

    [LoggerMessage(Level = LogLevel.Warning, Message = "Generated short code collided, retrying")]
    private static partial void LogCollision(ILogger logger);
}
