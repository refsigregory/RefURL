import assert from 'node:assert/strict';
import { before, describe, it } from 'node:test';
import { registerUser, request, unique } from '../lib/client.mjs';
import { assertConforms } from '../lib/contract.mjs';

const FORGED_TOKEN =
  'eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.' +
  'eyJzdWIiOiIxIiwidXNlcklkIjoxLCJ1c2VyX2lkIjoxLCJleHAiOjQxMDI0NDQ4MDB9.' +
  'c2lnbmVkLXdpdGgtdGhlLXdyb25nLWtleS1hbmQtbXVzdC1mYWls';

async function createUrl(token, body) {
  const response = await request('POST', '/urls', { token, body });
  assertConforms('createUrl', response);
  assert.equal(response.status, 201, response.text);
  return response.json.data;
}

describe('urls', () => {
  let alice;
  let bob;

  before(async () => {
    alice = await registerUser('alice');
    bob = await registerUser('bob');
  });

  describe('authentication', () => {
    it('POST /urls without a token answers 401', async () => {
      const response = await request('POST', '/urls', {
        body: { original_url: 'https://example.com' },
      });
      assertConforms('createUrl', response);
      assert.equal(response.status, 401);
    });

    it('GET /urls with a forged token answers 401', async () => {
      const response = await request('GET', '/urls', { token: FORGED_TOKEN });
      assertConforms('listUrls', response);
      assert.equal(response.status, 401);
    });
  });

  describe('create', () => {
    it('POST /urls stores the link with a generated short code', async () => {
      const url = await createUrl(alice.token, {
        original_url: 'https://example.com/docs',
        title: 'Docs',
      });
      assert.equal(url.original_url, 'https://example.com/docs');
      assert.equal(url.title, 'Docs');
      assert.equal(url.clicks, 0);
      assert.ok(url.short_code.length >= 4, 'generated codes are at least 4 characters');
    });

    it('POST /urls honours a requested short code', async () => {
      const shortCode = unique('c').slice(0, 10);
      const url = await createUrl(alice.token, {
        original_url: 'https://example.com/custom',
        short_code: shortCode,
      });
      assert.equal(url.short_code, shortCode);
    });

    it('POST /urls refuses a short code that is taken with 409', async () => {
      const shortCode = unique('d').slice(0, 10);
      await createUrl(alice.token, { original_url: 'https://example.com/a', short_code: shortCode });

      const response = await request('POST', '/urls', {
        token: bob.token,
        body: { original_url: 'https://example.com/b', short_code: shortCode },
      });
      assertConforms('createUrl', response);
      assert.equal(response.status, 409);
    });

    for (const unsafe of ['javascript:alert(1)', 'not a url', 'ftp://example.com/file']) {
      it(`POST /urls rejects ${JSON.stringify(unsafe)}`, async () => {
        const response = await request('POST', '/urls', {
          token: alice.token,
          body: { original_url: unsafe },
        });
        assertConforms('createUrl', response);
        assert.ok([400, 422].includes(response.status), `expected 400 or 422, got ${response.status}`);
      });
    }

    it('POST /urls answers 400 for a body that is not JSON', async () => {
      const response = await request('POST', '/urls', { token: alice.token, body: '{"original_url":' });
      assertConforms('createUrl', response);
      assert.ok([400, 422].includes(response.status), `expected 400 or 422, got ${response.status}`);
    });

    it('POST /urls/shorten works without a token', async () => {
      const response = await request('POST', '/urls/shorten', {
        body: { original_url: 'https://example.com/public', title: 'Public' },
      });
      assertConforms('shortenUrl', response);
      assert.equal(response.status, 201);
      assert.equal(response.json.data.original_url, 'https://example.com/public');
    });
  });

  describe('ownership', () => {
    let link;

    before(async () => {
      link = await createUrl(alice.token, { original_url: 'https://example.com/private', title: 'Mine' });
    });

    it('GET /urls lists only the caller\'s links', async () => {
      const mine = await request('GET', '/urls', { token: alice.token });
      assertConforms('listUrls', mine);
      assert.ok(mine.json.data.some((url) => url.id === link.id));

      const theirs = await request('GET', '/urls', { token: bob.token });
      assertConforms('listUrls', theirs);
      assert.ok(!theirs.json.data.some((url) => url.id === link.id), 'bob must not see alice\'s link');
    });

    it('GET /urls/{id} returns the owner\'s link and 404 for anyone else', async () => {
      const own = await request('GET', `/urls/${link.id}`, { token: alice.token });
      assertConforms('getUrl', own);
      assert.equal(own.status, 200);
      assert.equal(own.json.data.id, link.id);

      const other = await request('GET', `/urls/${link.id}`, { token: bob.token });
      assertConforms('getUrl', other);
      assert.equal(other.status, 404);
    });

    it('PUT /urls/{id} updates the owner\'s link and 404s for anyone else', async () => {
      const other = await request('PUT', `/urls/${link.id}`, {
        token: bob.token,
        body: { original_url: 'https://attacker.example', title: 'Hijacked' },
      });
      assertConforms('updateUrl', other);
      assert.equal(other.status, 404);

      const own = await request('PUT', `/urls/${link.id}`, {
        token: alice.token,
        body: { original_url: 'https://example.com/updated', title: 'Updated' },
      });
      assertConforms('updateUrl', own);
      assert.equal(own.status, 200);
      assert.equal(own.json.data.original_url, 'https://example.com/updated');
      assert.equal(own.json.data.title, 'Updated');
    });

    it('DELETE /urls/{id} removes the owner\'s link and 404s for anyone else', async () => {
      const other = await request('DELETE', `/urls/${link.id}`, { token: bob.token });
      assertConforms('deleteUrl', other);
      assert.equal(other.status, 404);

      const own = await request('DELETE', `/urls/${link.id}`, { token: alice.token });
      assertConforms('deleteUrl', own);
      assert.equal(own.status, 200);

      const gone = await request('GET', `/urls/${link.id}`, { token: alice.token });
      assertConforms('getUrl', gone);
      assert.equal(gone.status, 404);
    });

    it('GET /urls/{id} answers 404 for an id that does not exist', async () => {
      const response = await request('GET', '/urls/999999999', { token: alice.token });
      assertConforms('getUrl', response);
      assert.equal(response.status, 404);
    });
  });
});
