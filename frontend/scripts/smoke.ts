import assert from 'node:assert/strict';
import { getPlatformProxy } from 'wrangler';

const origin = new URL(process.env.APP_URL!);
assert.equal(origin.protocol, 'https:');

type Get = (url: string) => Promise<Response>;
const direct: Get = url => fetch(url, { redirect: 'error', signal: AbortSignal.timeout(15000) });

async function check(get: Get, health: Response) {
  assert.equal(health.status, 200, 'Health endpoint unavailable');
  assert.equal((await health.json()).database, true, 'Database unavailable');
  const menu = await get(new URL('/api/v1/menu', origin).href);
  assert.equal(menu.status, 200, 'Menu unavailable');
  assert.ok(Array.isArray((await menu.json()).items), 'Invalid menu');
  const home = await get(origin.href);
  assert.equal(home.status, 200, 'Storefront unavailable');
  assert.match(await home.text(), /Meals that/, 'Missing storefront heading');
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
    const internal: Get = url => proxy.env.STOREFRONT.fetch(url);
    await check(internal, await internal(healthUrl));
  } finally {
    await proxy.dispose();
  }
} else {
  await check(direct, health);
}
console.log('Database, menu, landing page and profile access checks passed.');
