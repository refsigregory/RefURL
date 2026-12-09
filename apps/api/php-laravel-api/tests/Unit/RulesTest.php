<?php

namespace Tests\Unit;

use App\Rules\Rules;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

class RulesTest extends TestCase
{
    #[DataProvider('ordinaryEmails')]
    public function test_accepts_ordinary_emails(string $value): void
    {
        $this->assertNull(Rules::email($value));
    }

    /** @return iterable<array{string}> */
    public static function ordinaryEmails(): iterable
    {
        yield ['refsi@refsi.si'];
        yield ['admin@url.ref.si'];
        yield ['first.last+tag@example.co.uk'];
    }

    #[DataProvider('malformedEmails')]
    public function test_rejects_malformed_emails(string $value): void
    {
        $this->assertNotNull(Rules::email($value));
    }

    /** @return iterable<array{string}> */
    public static function malformedEmails(): iterable
    {
        foreach (['', 'no-at-sign', '@example.com', 'user@', 'user@localhost', 'two@at@example.com', 'user name@example.com'] as $value) {
            yield [$value];
        }
    }

    #[DataProvider('unsafeUrls')]
    public function test_rejects_unsafe_redirect_targets(string $value): void
    {
        $this->assertNotNull(Rules::redirectUrl($value, 2048));
    }

    /** @return iterable<array{string}> */
    public static function unsafeUrls(): iterable
    {
        foreach ([
            'javascript:alert(document.domain)',
            'data:text/html;base64,PHNjcmlwdD4=',
            'file:///etc/passwd',
            'ftp://example.com/x',
            '//example.com',
            '/relative',
            'not a url',
            'https://user:secret@example.com',
            'https://',
            'http:example.com',
        ] as $value) {
            yield [$value];
        }
    }

    #[DataProvider('safeUrls')]
    public function test_accepts_http_and_https(string $value): void
    {
        $this->assertNull(Rules::redirectUrl($value, 2048));
    }

    /** @return iterable<array{string}> */
    public static function safeUrls(): iterable
    {
        foreach (['https://ref.si', 'http://example.com/a?b=c#d', 'HTTPS://EXAMPLE.COM', 'https://[::1]:8443/'] as $value) {
            yield [$value];
        }
    }

    public function test_limits_url_length(): void
    {
        $this->assertSame('must be at most 30 characters long', Rules::redirectUrl('https://example.com/'.str_repeat('a', 20), 30));
    }

    public function test_short_codes(): void
    {
        foreach (['abcd', 'A1_-', 'abcdefghij'] as $ok) {
            $this->assertNull(Rules::shortCode($ok), $ok);
        }
        foreach (['abc', 'abcdefghijk', 'a/b/c', 'a.bcd', 'héllo', 'health', 'API'] as $bad) {
            $this->assertNotNull(Rules::shortCode($bad), $bad);
        }
    }

    public function test_password_length_is_the_rule(): void
    {
        $this->assertNull(Rules::password(str_repeat('x', 12)));
        $this->assertNotNull(Rules::password(str_repeat('x', 11)));
        $this->assertNotNull(Rules::password(str_repeat('x', 257)));
    }
}
