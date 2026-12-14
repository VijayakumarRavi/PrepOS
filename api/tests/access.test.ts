import test from 'node:test';
import assert from 'node:assert/strict';
import worker from '../index.ts';
import type { Env } from '../core.ts';

test('the API rejects external hosts, missing configuration and unauthorized Workers before database access', async () => {
  for (const [host, key, provided] of [
    ['public.example', 'secret', 'secret'],
    ['prepos-api.internal', 'secret', 'wrong'],
    ['prepos-api.internal', '', ''],
  ]) {
    const req = new Request('https://' + host + '/api/v1/health', { headers: { 'x-prepos-service': provided } });
    assert.equal((await worker.fetch(req, { STOREFRONT_KEY: key } as Env, {} as ExecutionContext)).status, 403);
  }
});
