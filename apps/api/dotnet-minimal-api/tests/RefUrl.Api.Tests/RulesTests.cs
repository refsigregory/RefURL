using RefUrl.Api.Validation;

namespace RefUrl.Api.Tests;

public class RulesTests
{
    [Theory]
    [InlineData("refsi@refsi.si")]
    [InlineData("admin@url.ref.si")]
    [InlineData("first.last+tag@example.co.uk")]
    public void Accepts_ordinary_emails(string value) => Assert.Null(Rules.Email(value));

    [Theory]
    [InlineData("")]
    [InlineData("no-at-sign")]
    [InlineData("@example.com")]
    [InlineData("user@")]
    [InlineData("user@localhost")]
    [InlineData("two@at@example.com")]
    [InlineData("user name@example.com")]
    public void Rejects_malformed_emails(string value) => Assert.NotNull(Rules.Email(value));

    [Theory]
    [InlineData("javascript:alert(document.domain)")]
    [InlineData("data:text/html;base64,PHNjcmlwdD4=")]
    [InlineData("file:///etc/passwd")]
    [InlineData("ftp://example.com/x")]
    [InlineData("//example.com")]
    [InlineData("/relative")]
    [InlineData("not a url")]
    [InlineData("https://user:secret@example.com")]
    [InlineData("https://")]
    public void Rejects_unsafe_redirect_targets(string value) => Assert.NotNull(Rules.RedirectUrl(value, 2048));

    [Theory]
    [InlineData("https://ref.si")]
    [InlineData("http://example.com/a?b=c#d")]
    [InlineData("HTTPS://EXAMPLE.COM")]
    [InlineData("https://[::1]:8443/")]
    public void Accepts_http_and_https(string value) => Assert.Null(Rules.RedirectUrl(value, 2048));

    [Fact]
    public void Limits_url_length() =>
        Assert.Equal("must be at most 30 characters long", Rules.RedirectUrl("https://example.com/" + new string('a', 20), 30));

    [Theory]
    [InlineData("abcd")]
    [InlineData("A1_-")]
    [InlineData("abcdefghij")]
    public void Accepts_short_codes(string value) => Assert.Null(Rules.ShortCode(value));

    [Theory]
    [InlineData("abc")]
    [InlineData("abcdefghijk")]
    [InlineData("a/b/c")]
    [InlineData("a.bcd")]
    [InlineData("héllo")]
    [InlineData("health")]
    [InlineData("API")]
    public void Rejects_short_codes(string value) => Assert.NotNull(Rules.ShortCode(value));

    [Fact]
    public void Password_length_is_the_rule()
    {
        Assert.Null(Rules.Password(new string('x', 12)));
        Assert.NotNull(Rules.Password(new string('x', 11)));
        Assert.NotNull(Rules.Password(new string('x', 257)));
    }
}
