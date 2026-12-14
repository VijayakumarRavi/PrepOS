import assert from 'node:assert/strict';
import { storefront } from './probe.ts';

const origin = new URL(process.env.APP_URL!);
assert.equal(origin.protocol, 'https:');
const direct = await fetch(new URL('/api/v1/health', origin), { redirect: 'error', signal: AbortSignal.timeout(15000) });
assert.equal(direct.status, 403, 'Public health endpoint must reject direct access');
await direct.body?.cancel();

const app = await storefront();
try {
  const health = await app.request('health');
  assert.equal(health.status, 200, 'Health endpoint unavailable');
  assert.equal((await health.json()).database, true, 'Database unavailable');
  const menu = await app.request('menu');
  assert.equal(menu.status, 200, 'Menu unavailable');
  assert.ok(Array.isArray((await menu.json()).items), 'Invalid menu');
  const registration = await app.request('auth/register', {
    method: 'POST', headers: { 'Content-Type': 'application/json' }, body: '{}'
  });
  assert.equal(registration.status, 400, 'Registration did not reach validation');
  assert.equal((await registration.json()).error?.code, 'AUTH_ERROR');
  assert.equal((await app.request('profile')).status, 401, 'Profile must require authentication');
  console.log('Database, menu, landing page and profile access checks passed.');
} finally {
  await app.dispose();
}
