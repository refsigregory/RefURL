<?php

namespace Tests\Feature;

use App\Services\PasswordHasher;
use Tests\TestCase;

class PasswordHasherTest extends TestCase
{
    private function hasher(): PasswordHasher
    {
        return $this->app->make(PasswordHasher::class);
    }

    public function test_hashes_with_argon2id_at_the_owasp_baseline(): void
    {
        $hash = $this->hasher()->hash(self::PASSWORD);
        $this->assertStringStartsWith('$argon2id$v=19$m=19456,t=2,p=1$', $hash);
        $this->assertTrue($this->hasher()->verify($hash, self::PASSWORD));
        $this->assertFalse($this->hasher()->verify($hash, 'wrong-password-123'));
        $this->assertFalse($this->hasher()->needsRehash($hash));
    }

    public function test_reads_argon2id_hashes_written_by_the_other_backends(): void
    {
        // argon2-cffi (Flask) with the same parameters.
        $flask = '$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHRzb21lc2FsdA$RIxpfII8fGZEgjfqMrFuYo9dsPmaSTWNC5HN/wptpWw';
        $this->assertTrue($this->hasher()->verify($flask, self::PASSWORD));
    }

    public function test_reads_bcrypt_hashes_written_by_the_other_backends_and_keeps_them(): void
    {
        $hash = password_hash(self::PASSWORD, PASSWORD_BCRYPT, ['cost' => 4]);
        foreach ([$hash, '$2a$'.substr($hash, 4)] as $stored) {
            $this->assertTrue($this->hasher()->verify($stored, self::PASSWORD));
            $this->assertFalse($this->hasher()->verify($stored, 'wrong-password-123'));
            $this->assertFalse($this->hasher()->needsRehash($stored));
        }
    }

    public function test_never_matches_a_malformed_or_missing_hash(): void
    {
        foreach (['dummypassword', '$argon2id$garbage', '$2a$garbage', null] as $stored) {
            $this->assertFalse($this->hasher()->verify($stored, 'dummypassword'));
        }
    }
}
