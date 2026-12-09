import assert from 'node:assert/strict';
import { before, describe, it } from 'node:test';
import { STRONG_PASSWORD, registerUser, request, unique } from '../lib/client.mjs';
import { assertConforms } from '../lib/contract.mjs';

describe('auth', () => {
  let account;

  before(async () => {
    account = await registerUser('auth');
  });

  it('POST /auth/register creates an account and returns a token', async () => {
    const email = `${unique('reg')}@example.com`;
    const response = await request('POST', '/auth/register', {
      body: { name: 'Ada Lovelace', email, password: STRONG_PASSWORD },
    });
    assertConforms('register', response);
    assert.equal(response.status, 201);
    assert.equal(response.json.data.user.email, email);
    assert.equal(response.json.data.user.name, 'Ada Lovelace');
  });

  it('POST /auth/register refuses an email that is already registered with 409', async () => {
    const response = await request('POST', '/auth/register', {
      body: { name: 'Someone else', email: account.email, password: STRONG_PASSWORD },
    });
    assertConforms('register', response);
    assert.equal(response.status, 409);
  });

  it('POST /auth/register rejects an invalid email', async () => {
    const response = await request('POST', '/auth/register', {
      body: { name: 'Nobody', email: 'not-an-email', password: STRONG_PASSWORD },
    });
    assertConforms('register', response);
    assert.ok([400, 422].includes(response.status), `expected 400 or 422, got ${response.status}`);
  });

  it('POST /auth/login returns a token that authenticates', async () => {
    const response = await request('POST', '/auth/login', {
      body: { email: account.email, password: account.password },
    });
    assertConforms('login', response);
    assert.equal(response.status, 200);
    assert.equal(response.json.data.user.email, account.email);

    const list = await request('GET', '/urls', { token: response.json.data.token });
    assertConforms('listUrls', list);
    assert.equal(list.status, 200);
  });

  it('POST /auth/login answers 401 with one message for a wrong password and an unknown email', async () => {
    const wrongPassword = await request('POST', '/auth/login', {
      body: { email: account.email, password: 'Wrong-password-123!' },
    });
    assertConforms('login', wrongPassword);
    assert.equal(wrongPassword.status, 401);

    const unknownEmail = await request('POST', '/auth/login', {
      body: { email: `${unique('ghost')}@example.com`, password: STRONG_PASSWORD },
    });
    assertConforms('login', unknownEmail);
    assert.equal(unknownEmail.status, 401);

    assert.equal(
      unknownEmail.json.error.message,
      wrongPassword.json.error.message,
      'the two failures must not reveal which emails are registered',
    );
  });
});
