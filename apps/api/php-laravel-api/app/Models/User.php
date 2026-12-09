<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Attributes\Hidden;
use Illuminate\Foundation\Auth\User as Authenticatable;

/**
 * A row of `users` in the shared schema.
 *
 * @property int $id
 * @property string $email
 * @property string $password An Argon2id or bcrypt hash; never serialised.
 * @property string $name
 */
#[Hidden(['password'])]
class User extends Authenticatable
{
    protected $table = 'users';

    protected $fillable = ['name', 'email', 'password'];

    protected function casts(): array
    {
        return [
            'id' => 'integer',
        ];
    }
}
