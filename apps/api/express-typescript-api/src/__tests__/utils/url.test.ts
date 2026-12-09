import { isSafeRedirectUrl } from '../../utils/url';

describe('isSafeRedirectUrl', () => {
  it.each([
    'https://example.com',
    'http://example.com/a?b=c#d',
    'https://sub.example.co.id:8443/x',
  ])('accepts %s', (value) => {
    expect(isSafeRedirectUrl(value)).toBe(true);
  });

  it.each([
    '',
    'javascript:alert(1)',
    'data:text/html,hi',
    'ftp://example.com',
    'file:///etc/passwd',
    'example.com',
    'https://user:pw@example.com',
    'https://exa mple.com',
    `https://example.com/${'a'.repeat(2048)}`,
  ])('rejects %s', (value) => {
    expect(isSafeRedirectUrl(value)).toBe(false);
  });
});
