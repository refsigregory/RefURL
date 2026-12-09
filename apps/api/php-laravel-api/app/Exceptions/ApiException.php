<?php

namespace App\Exceptions;

use RuntimeException;

/**
 * An error with an HTTP status and a stable `code`. Services throw it, and
 * bootstrap/app.php renders it in the shared error envelope.
 */
class ApiException extends RuntimeException
{
    /**
     * @param  list<array{field: string, message: string}>|null  $details
     */
    public function __construct(
        public readonly int $status,
        public readonly string $errorCode,
        string $message,
        public readonly ?array $details = null,
    ) {
        parent::__construct($message);
    }

    public static function badRequest(string $message): self
    {
        return new self(400, 'bad_request', $message);
    }

    public static function unauthorized(string $message): self
    {
        return new self(401, 'unauthorized', $message);
    }

    public static function notFound(string $message): self
    {
        return new self(404, 'not_found', $message);
    }

    public static function conflict(string $message): self
    {
        return new self(409, 'conflict', $message);
    }
}
