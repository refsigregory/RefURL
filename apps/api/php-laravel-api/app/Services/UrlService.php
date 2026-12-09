<?php

namespace App\Services;

use App\Exceptions\ApiException;
use App\Models\Url;
use App\Rules\Rules;
use Illuminate\Database\Eloquent\Collection;
use Illuminate\Database\UniqueConstraintViolationException;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Log;
use RuntimeException;

/**
 * Short links. Every owner-scoped query takes the owner, so a link that
 * belongs to someone else is indistinguishable from one that does not exist.
 */
final class UrlService
{
    private const MAX_GENERATION_ATTEMPTS = 8;

    private const CODE_TAKEN = 'That short code is already taken';

    private const NOT_FOUND = 'URL not found';

    public function __construct(
        private readonly int $shortCodeLength,
        private readonly int $maxUrlLength,
    ) {}

    /** @param  array{original_url: string, title?: string|null, short_code?: string|null}  $data */
    public function create(?int $owner, array $data): Url
    {
        $code = $data['short_code'] ?? null;
        if ($code !== null) {
            if ($this->codeExists($code)) {
                throw ApiException::conflict(self::CODE_TAKEN);
            }
        } else {
            $code = $this->freeCode();
        }

        $url = new Url([
            'owner' => $owner,
            'original_url' => $data['original_url'],
            'short_code' => $code,
            'title' => $data['title'] ?? null,
        ]);
        $this->save($url);
        Log::info('created a short link', ['url_id' => $url->id, 'owner' => $owner]);

        return $url;
    }

    /** @return Collection<int, Url> */
    public function listFor(int $owner): Collection
    {
        return Url::query()->ownedBy($owner)->orderByDesc('created_at')->orderByDesc('id')->get();
    }

    public function findFor(int $owner, string $id): Url
    {
        // Postgres bigint: a larger id cannot exist and must not reach the driver.
        if (! ctype_digit($id) || strlen($id) > 18) {
            throw ApiException::notFound(self::NOT_FOUND);
        }

        return Url::query()->ownedBy($owner)->whereKey((int) $id)->first()
            ?? throw ApiException::notFound(self::NOT_FOUND);
    }

    /** @param  array{original_url?: string, title?: string|null, short_code?: string}  $changes */
    public function update(int $owner, string $id, array $changes): Url
    {
        $url = $this->findFor($owner, $id);
        $code = $changes['short_code'] ?? null;
        if ($code !== null && $code !== $url->short_code && $this->codeExists($code)) {
            throw ApiException::conflict(self::CODE_TAKEN);
        }

        $url->fill($changes);
        $this->save($url);
        Log::info('updated a short link', ['url_id' => $url->id]);

        return $url;
    }

    public function delete(int $owner, string $id): void
    {
        $this->findFor($owner, $id)->delete();
        Log::info('deleted a short link', ['url_id' => (int) $id]);
    }

    /** Counts a click and returns where to send the browser. */
    public function follow(string $code): string
    {
        if (Rules::shortCode($code) !== null) {
            throw ApiException::notFound(self::NOT_FOUND);
        }

        // One statement, so concurrent clicks are never lost to a read-modify-write.
        $row = DB::selectOne(
            'UPDATE urls SET clicks = clicks + 1, clicks_at = CURRENT_TIMESTAMP WHERE short_code = ? RETURNING original_url',
            [$code],
        );
        if ($row === null) {
            throw ApiException::notFound(self::NOT_FOUND);
        }

        // Rows written by a seed or another backend have not been through these
        // rules, so the target is checked again on the way out.
        if (Rules::redirectUrl($row->original_url, $this->maxUrlLength) !== null) {
            Log::warning('refused to redirect to an unsafe stored URL', ['short_code' => $code]);
            throw ApiException::badRequest('This link points somewhere that cannot be followed safely');
        }

        return $row->original_url;
    }

    private function codeExists(string $code): bool
    {
        return Url::query()->where('short_code', $code)->exists();
    }

    private function freeCode(): string
    {
        for ($attempt = 0; $attempt < self::MAX_GENERATION_ATTEMPTS; $attempt++) {
            $candidate = ShortCodeGenerator::generate($this->shortCodeLength);
            // Never hand out a reserved word.
            if (Rules::shortCode($candidate) === null && ! $this->codeExists($candidate)) {
                return $candidate;
            }
            Log::warning('generated short code collided, retrying');
        }

        throw new RuntimeException('No free short code in '.self::MAX_GENERATION_ATTEMPTS.' attempts');
    }

    private function save(Url $url): void
    {
        try {
            $url->save();
        } catch (UniqueConstraintViolationException) {
            throw ApiException::conflict(self::CODE_TAKEN);
        }
        // Read back what the database filled in, such as clicks_at.
        $url->refresh();
    }
}
