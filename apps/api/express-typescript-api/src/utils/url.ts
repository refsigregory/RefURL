/**
 * Whether a URL is safe to redirect a browser to: an absolute http or https
 * URL with a host and no embedded credentials. A stored javascript: or data:
 * URL would turn a short link into an XSS vector.
 */
export const isSafeRedirectUrl = (value: string): boolean => {
  if (!value || value.length > 2048 || /[\s\p{Cc}]/u.test(value)) {
    return false;
  }
  try {
    const url = new URL(value);
    return (
      (url.protocol === 'http:' || url.protocol === 'https:') &&
      url.hostname !== '' &&
      url.username === '' &&
      url.password === ''
    );
  } catch {
    return false;
  }
};
