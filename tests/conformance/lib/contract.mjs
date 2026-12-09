// Loads shared/contract/openapi.yaml and checks responses against it.
//
// The OpenAPI document is the single source of truth: a test names the
// operation it called, and the response must use a status the contract
// declares for that operation and match the schema declared for that status.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import Ajv2020 from 'ajv/dist/2020.js';
import addFormats from 'ajv-formats';
import { parse } from 'yaml';

const CONTRACT_PATH = fileURLToPath(
  new URL('../../../shared/contract/openapi.yaml', import.meta.url),
);
const CONTRACT_ID = 'https://refurl.local/contract';

export const spec = parse(readFileSync(CONTRACT_PATH, 'utf8'));

const ajv = new Ajv2020({ allErrors: true, strict: false });
addFormats(ajv);
ajv.addSchema({ $id: CONTRACT_ID, components: spec.components });

const operations = new Map();
for (const [path, item] of Object.entries(spec.paths)) {
  for (const [method, operation] of Object.entries(item)) {
    if (operation && typeof operation === 'object' && operation.operationId) {
      operations.set(operation.operationId, { path, method: method.toUpperCase(), operation });
    }
  }
}

/** Every operation the contract declares, as `{ operationId, method, path }`. */
export function listOperations() {
  return [...operations.entries()].map(([operationId, { method, path }]) => ({
    operationId,
    method,
    path,
  }));
}

function resolveRef(node) {
  let current = node;
  while (current && current.$ref) {
    const pointer = current.$ref.replace(/^#\//, '').split('/');
    current = pointer.reduce((value, key) => value?.[key], spec);
  }
  return current;
}

function schemaFor(operationId, status) {
  const entry = operations.get(operationId);
  if (!entry) {
    throw new Error(`The contract has no operation "${operationId}"`);
  }

  const declared = entry.operation.responses ?? {};
  const response = resolveRef(declared[String(status)]);
  if (!response) {
    return {
      error:
        `${entry.method} ${entry.path} answered ${status}, which the contract does not ` +
        `declare (declared: ${Object.keys(declared).join(', ')})`,
    };
  }

  const ref = response.content?.['application/json']?.schema?.$ref;
  return { ref, headers: response.headers ?? {} };
}

function formatErrors(errors) {
  return errors
    .map((error) => `  ${error.instancePath || '(body)'} ${error.message}`)
    .join('\n');
}

/**
 * Throws unless `response` is a declared outcome of `operationId`: the status
 * is listed for the operation, the JSON body matches its schema and every
 * required header is present.
 */
export function assertConforms(operationId, response) {
  const { error, ref, headers } = schemaFor(operationId, response.status);
  if (error) {
    throw new Error(`${error}\n  body: ${preview(response.text)}`);
  }

  for (const [name, header] of Object.entries(headers)) {
    if (header.required && !response.headers.get(name)) {
      throw new Error(`${operationId} ${response.status} must send the ${name} header`);
    }
  }

  if (!ref) {
    return;
  }

  if (response.json === undefined) {
    throw new Error(
      `${operationId} ${response.status} must answer JSON, got ` +
        `${response.headers.get('content-type') ?? 'no content type'}: ${preview(response.text)}`,
    );
  }

  const validate = ajv.getSchema(`${CONTRACT_ID}${ref}`);
  if (!validate(response.json)) {
    throw new Error(
      `${operationId} ${response.status} body does not match ${ref.split('/').pop()}:\n` +
        `${formatErrors(validate.errors)}\n  body: ${preview(response.text)}`,
    );
  }
}

function preview(text) {
  if (!text) {
    return '(empty)';
  }
  return text.length > 400 ? `${text.slice(0, 400)}…` : text;
}
