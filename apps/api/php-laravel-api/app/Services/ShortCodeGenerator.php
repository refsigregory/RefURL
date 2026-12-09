<?php

namespace App\Services;

/**
 * Codes come from the OS random source rather than a counter: a sequential
 * code would let anyone walk every link in the system. Case-sensitive
 * alphanumerics give 62 symbols, so six characters are about 5.7e10
 * possibilities. A vanity code may also use - and _, but generated ones get
 * read aloud.
 */
final class ShortCodeGenerator
{
    private const ALPHABET = 'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789';

    public static function generate(int $length): string
    {
        $code = '';
        $max = strlen(self::ALPHABET) - 1;
        for ($i = 0; $i < $length; $i++) {
            $code .= self::ALPHABET[random_int(0, $max)];
        }

        return $code;
    }
}
