import assert from 'node:assert/strict';
import { before, describe, it } from 'node:test';
import { registerUser, request, unique } from '../lib/client.mjs';
import { assertConforms } from '../lib/contract.mjs';

describe('redirect', () => {
  let owner;
  let link;

  before(async () => {
    owner = await registerUser('redirect');
    const created = await request('POST', '/urls', {
      token: owner.token,
      body: { original_url: 'https://example.com/landing?ref=conformance' },
    });
    assertConforms('createUrl', created);
    link = created.json.data;
  });

  it('GET /urls/go/{short_code} redirects with 302 to the original URL', async () => {
    const response = await request('GET', `/urls/go/${link.short_code}`);
    assertConforms('followUrl', response);
    assert.equal(response.status, 302);
    assert.equal(response.headers.get('location'), link.original_url);
  });

  it('following a link counts the click', async () => {
    const before = await request('GET', `/urls/${link.id}`, { token: owner.token });
    await request('GET', `/urls/go/${link.short_code}`);
    const after = await request('GET', `/urls/${link.id}`, { token: owner.token });

    assertConforms('getUrl', after);
    assert.equal(after.json.data.clicks, before.json.data.clicks + 1);
  });

  it('GET /urls/go/{short_code} answers 404 for an unknown code', async () => {
    const response = await request('GET', `/urls/go/${unique('x').slice(0, 10)}`);
    assertConforms('followUrl', response);
    assert.equal(response.status, 404);
  });

  it('links written by the shared seed redirect too', async () => {
    const response = await request('GET', '/urls/go/refsi');
    assertConforms('followUrl', response);
    assert.equal(response.status, 302);
    assert.equal(response.headers.get('location'), 'https://ref.si');
  });
});
