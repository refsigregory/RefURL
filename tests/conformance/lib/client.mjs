// A thin HTTP client for the suite. It never follows redirects, so the
// redirect endpoint's own status and headers can be checked.

import { randomBytes } from 'node:crypto';

const baseUrl = (process.env.REFURL_API_URL ?? 'http://localhost:8080/api').replace(/\/+$/, '');

export const apiUrl = baseUrl;

/**
 * Sends a request relative to `REFURL_API_URL`. Returns the status, headers,
 * raw text and parsed JSON (undefined when the body is not JSON).
 */
export async function request(method, path, { body, token, headers = {} } = {}) {
  const init = {
    method,
    redirect: 'manual',
    headers: { Accept: 'application/json', ...headers },
    signal: AbortSignal.timeout(15_000),
  };

  if (body !== undefined) {
    init.headers['Content-Type'] = 'application/json';
    init.body = typeof body === 'string' ? body : JSON.stringify(body);
  }
  if (token) {
    init.headers.Authorization = `Bearer ${token}`;
  }

  const response = await fetch(`${baseUrl}${path}`, init);
  const text = await response.text();

  let json;
  if ((response.headers.get('content-type') ?? '').includes('json') && text) {
    try {
      json = JSON.parse(text);
    } catch {
      json = undefined;
    }
  }

  return { status: response.status, headers: response.headers, text, json };
}

/** A value unique to this run, safe for emails and short codes. */
export function unique(prefix = 't') {
  return `${prefix}${Date.now().toString(36)}${randomBytes(3).toString('hex')}`;
}

/** A password every backend's policy accepts. */
export const STRONG_PASSWORD = 'Corr3ct-Horse-Battery!';

/** Registers a fresh account and returns `{ user, token, email, password }`. */
export async function registerUser(label = 'user') {
  const email = `${unique(label)}@example.com`;
  const response = await request('POST', '/auth/register', {
    body: { name: `Conformance ${label}`, email, password: STRONG_PASSWORD },
  });
  if (response.status !== 201 || !response.json?.data?.token) {
    throw new Error(`Could not register a test user: ${response.status} ${response.text}`);
  }
  return { ...response.json.data, email, password: STRONG_PASSWORD };
}
