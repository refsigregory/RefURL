// Keeps the suite and the contract in step: every operation the OpenAPI
// document declares must be exercised by at least one test.

import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { describe, it } from 'node:test';
import { listOperations } from '../lib/contract.mjs';

const dir = new URL('./', import.meta.url);
const sources = readdirSync(dir)
  .filter((name) => name.endsWith('.test.mjs') && name !== 'contract.test.mjs')
  .map((name) => readFileSync(new URL(name, dir), 'utf8'))
  .join('\n');

describe('contract coverage', () => {
  for (const { operationId, method, path } of listOperations()) {
    it(`${method} ${path} (${operationId}) has a conformance test`, () => {
      assert.ok(
        sources.includes(`assertConforms('${operationId}'`),
        `no test calls assertConforms('${operationId}', …)`,
      );
    });
  }
});
