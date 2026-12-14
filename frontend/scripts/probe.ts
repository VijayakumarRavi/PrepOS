import assert from 'node:assert/strict';
import { getPlatformProxy } from 'wrangler';

type Service = { fetch(url: string, init: RequestInit): Promise<Response> };

export async function storefront() {
  const proxy = await getPlatformProxy<{ STOREFRONT: Service }>({
    configPath: 'scripts/smoke.jsonc', persist: false, envFiles: [], remoteBindings: true
  });
  const origin = 'https://localhost';
  async function get(path: string, init: RequestInit = {}) {
    const headers = new Headers(init.headers);
    headers.set('CF-Connecting-IP', '192.0.2.41');
    return proxy.env.STOREFRONT.fetch(origin + path, { ...init, headers: Object.fromEntries(headers), redirect: 'manual' });
  }
  try {
    const home = await get('/');
    if (home.status !== 200) {
      const message = await home.text();
      const layer = message.includes('available only in Bengaluru') ? 'public entrypoint' :
        message.includes('Invalid Origin') ? 'origin check' : message.includes('Forbidden') ? 'proxy' :
        message.length === 0 ? 'private route check' : 'upstream';
      throw Error('Storefront unavailable at ' + layer + ' HTTP ' + home.status);
    }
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
