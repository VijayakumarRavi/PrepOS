import assert from 'node:assert/strict';
import { getPlatformProxy } from 'wrangler';

const origin = new URL(process.env.APP_URL!);
assert.equal(origin.protocol, 'https:');

type Get = (url: string, init?: RequestInit) => Promise<Response>;
const direct: Get = (url, init) => fetch(url, { ...init, redirect: 'error', signal: AbortSignal.timeout(15000) });

async function check(get: Get, health: Response) {
  assert.equal(health.status, 200, 'Health endpoint unavailable');
  assert.equal((await health.json()).database, true, 'Database unavailable');
  const menu = await get(new URL('/api/v1/menu', origin).href);
  assert.equal(menu.status, 200, 'Menu unavailable');
  assert.ok(Array.isArray((await menu.json()).items), 'Invalid menu');
  const home = await get(origin.href);
  assert.equal(home.status, 200, 'Storefront unavailable');
  assert.match(await home.text(), /Meals that/, 'Missing storefront heading');
  // Empty input must reach validation through the real Redis limiter without sending mail.
  const registration = await get(new URL('/api/v1/auth/register', origin).href, {
    method: 'POST', headers: { Origin: origin.origin, 'Content-Type': 'application/json' }, body: '{}'
  });
  assert.equal(registration.status, 400, 'Registration did not reach validation');
  assert.equal((await registration.json()).error?.code, 'AUTH_ERROR');
  const profile = await get(new URL('/api/v1/profile', origin).href);
  assert.equal(profile.status, 401, 'Profile must require authentication');
}

const healthUrl = new URL('/api/v1/health', origin).href;
const health = await direct(healthUrl);
if (health.status === 403 && health.headers.has('cf-ray')) {
  // The zone restricts external traffic by IP and country. Keep the same checks
  // against the deployed storefront through a runner-only service binding.
  console.warn('::warning::Cloudflare denied runner HTTPS access. Checking deployed Worker via service binding.');
  await health.body?.cancel();
  const proxy = await getPlatformProxy<{ STOREFRONT: { fetch: Get } }>({
    configPath: 'scripts/smoke.jsonc', persist: false, envFiles: [], remoteBindings: true
  });
  try {
    // Miniflare requires a loopback Origin. The binding still targets the deployed Worker.
    const internal: Get = (url, init) => proxy.env.STOREFRONT.fetch('https://localhost' + new URL(url).pathname, {
      ...init, headers: { ...init?.headers, Origin: 'https://localhost', 'CF-Connecting-IP': '192.0.2.42' }
    });
    await check(internal, await internal(healthUrl));
  } finally {
    await proxy.dispose();
  }
} else {
  await check(direct, health);
}
console.log('Database, menu, landing page and profile access checks passed.');
