import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { request } from '../lib/client.mjs';
import { assertConforms } from '../lib/contract.mjs';

describe('health', () => {
  it('GET /health reports a healthy service and a connected database', async () => {
    const response = await request('GET', '/health');
    assertConforms('getHealth', response);
    assert.equal(response.status, 200);
    assert.equal(response.json.status, 'healthy');
    assert.equal(response.json.database.status, 'connected');
  });

  it('GET /health/detailed keeps the same top-level shape', async () => {
    const response = await request('GET', '/health/detailed');
    assertConforms('getDetailedHealth', response);
    assert.equal(response.status, 200);
    assert.equal(response.json.status, 'healthy');
  });
});
