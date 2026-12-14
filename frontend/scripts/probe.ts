import assert from 'node:assert/strict';
import { getPlatformProxy } from 'wrangler';

type Service = { fetch(url: string, init: RequestInit): Promise<Response> };

export async function storefront() {
  const token = process.env.PROBE_TOKEN;
  if (!token) throw Error('Missing release credential');
  const proxy = await getPlatformProxy<{ STOREFRONT: Service }>({
    configPath: 'scripts/smoke.jsonc', persist: false, envFiles: [], remoteBindings: true
  });
  const origin = 'https://localhost';
  async function get(path: string, init: RequestInit = {}) {
    const headers = new Headers(init.headers);
    headers.set('x-release-check', token!);
    headers.set('Origin', origin);
    headers.set('CF-Connecting-IP', '192.0.2.41');
    headers.set('Sec-Fetch-Site', 'same-origin');
    headers.set('Sec-Fetch-Dest', 'empty');
    return proxy.env.STOREFRONT.fetch(origin + path, { ...init, headers, redirect: 'manual' });
  }
  try {
    const home = await get('/');
    assert.equal(home.status, 200, 'Storefront unavailable');
    assert.match(await home.text(), /Meals that/, 'Missing storefront heading');
    const cookie = home.headers.getSetCookie().find(v => v.startsWith('__Host-prepos-store='))?.split(';')[0];
    if (!cookie) throw Error('Missing storefront cookie');
    const untrusted = await get('/api/v1/menu');
    assert.equal(untrusted.status, 403, 'Direct API request accepted');
    return {
      dispose: () => proxy.dispose(),
      request(path: string, init: RequestInit = {}) {
        const headers = new Headers(init.headers);
        headers.set('cookie', [cookie, headers.get('cookie')].filter(Boolean).join('; '));
        return get('/api/v1/' + path, { ...init, headers });
      }
    };
  } catch (error) {
    await proxy.dispose();
    throw error;
  }
}
