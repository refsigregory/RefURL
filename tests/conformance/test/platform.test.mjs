import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { request } from '../lib/client.mjs';

describe('platform', () => {
  it('an unknown route answers 404 in the error envelope', async () => {
    const response = await request('GET', '/definitely-not-a-route');
    assert.equal(response.status, 404);
    assert.equal(response.json?.success, false, `expected the error envelope, got: ${response.text}`);
    assert.equal(typeof response.json.error?.message, 'string');
  });

  for (const path of ['/health', '/urls', '/definitely-not-a-route']) {
    it(`GET ${path} sends X-Content-Type-Options: nosniff`, async () => {
      const response = await request('GET', path);
      assert.equal(response.headers.get('x-content-type-options'), 'nosniff');
    });
  }

  it('JSON responses declare an application/json content type', async () => {
    const response = await request('GET', '/urls');
    assert.match(response.headers.get('content-type') ?? '', /^application\/json/);
  });
});
