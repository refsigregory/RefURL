<?php

namespace App\Services;

use App\Exceptions\ApiException;
use App\Models\User;
use Illuminate\Database\UniqueConstraintViolationException;
use Illuminate\Support\Facades\Log;

/** Accounts: registration and sign-in. */
final class AuthService
{
    /** One message for both failures, so sign-in does not reveal who is registered. */
    public const INVALID_CREDENTIALS = 'Invalid email or password';

    private const EMAIL_TAKEN = 'An account with that email already exists';

    public function __construct(
        private readonly PasswordHasher $passwords,
        private readonly TokenService $tokens,
    ) {}

    /** @return array{user: User, token: string} */
    public function register(string $name, string $email, string $password): array
    {
        if (User::query()->where('email', $email)->exists()) {
            throw ApiException::conflict(self::EMAIL_TAKEN);
        }

        try {
            $user = User::query()->create([
                'name' => $name,
                'email' => $email,
                'password' => $this->passwords->hash($password),
            ]);
        } catch (UniqueConstraintViolationException) {
            // Two registrations raced past the check; the unique index decided.
            throw ApiException::conflict(self::EMAIL_TAKEN);
        }

        Log::info('registered a user', ['user_id' => $user->id]);

        return ['user' => $user, 'token' => $this->tokens->issue($user->id)];
    }

    /** @return array{user: User, token: string} */
    public function login(string $email, string $password): array
    {
        $user = User::query()->where('email', $email)->first();

        // An unknown email is verified against a decoy, so both paths cost the same.
        if (! $this->passwords->verify($user?->password, $password) || $user === null) {
            Log::info('failed sign-in');
            throw ApiException::unauthorized(self::INVALID_CREDENTIALS);
        }

        if ($this->passwords->needsRehash($user->password)) {
            $user->forceFill(['password' => $this->passwords->hash($password)])->save();
        }

        return ['user' => $user, 'token' => $this->tokens->issue($user->id)];
    }
}
