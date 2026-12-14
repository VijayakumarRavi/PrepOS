import { getPlatformProxy } from 'wrangler';
import assert from 'node:assert/strict';

// Match the local Wrangler proxy origin. The service binding selects the deployed Worker.
const origin = new URL('https://localhost');
const email = process.env.BOOTSTRAP_ADMIN_EMAIL;
const password = process.env.BOOTSTRAP_ADMIN_PASSWORD;
if (!email || !password) throw Error('Admin smoke test requires bootstrap credentials');

// Only use the authenticated service binding. Never send credentials through redirects.
type Service = { fetch(url: string, init: RequestInit): Promise<Response> };
const proxy = await getPlatformProxy<{ STOREFRONT: Service }>({
  configPath: 'scripts/smoke.jsonc', persist: false, envFiles: [], remoteBindings: true
});
let cookie = '';
async function request(path: string, body?: object) {
  const response = await proxy.env.STOREFRONT.fetch(new URL('/api/v1/' + path, origin).href, {
    method: body ? 'POST' : 'GET',
    redirect: 'manual',
    headers: {
      Origin: origin.origin, 'Content-Type': 'application/json',
      // Service binding calls have no browser IP. Use a dedicated test bucket.
      'CF-Connecting-IP': '192.0.2.41', ...(cookie && { Cookie: cookie })
    },
    body: body ? JSON.stringify(body) : undefined
  });
  if (response.status !== 200) throw Error(path + ' failed with HTTP ' + response.status);
  return response;
}

try {
  const login = await request('auth/login', { email, password });
  const cookies = login.headers.getSetCookie().filter(value => value.startsWith('__Host-prepos-auth'));
  if (!cookies.length || cookies.some(value => !/;\s*HttpOnly/i.test(value) || !/;\s*Secure/i.test(value))) {
    throw Error('Missing secure admin session cookie');
  }
  cookie = cookies.map(value => value.split(';')[0]).join('; ');
  try {
    assert.ok((await login.json()).user?.role === 'admin', 'Admin login required');
    assert.ok((await (await request('profile')).json()).role === 'admin', 'Admin session required');
    await request('admin/menu');
  } finally {
    await request('auth/logout', {});
  }
  const signedOut = await proxy.env.STOREFRONT.fetch(new URL('/api/v1/profile', origin).href, {
    headers: { Cookie: cookie }, redirect: 'manual'
  });
  assert.equal(signedOut.status, 401, 'Logged-out session still active');
  console.log('Admin login, session, restricted menu and logout verified.');
} finally {
  await proxy.dispose();
}
