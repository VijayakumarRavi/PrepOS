import { storefront } from './probe.ts';
import assert from 'node:assert/strict';

const email = process.env.BOOTSTRAP_ADMIN_EMAIL;
const password = process.env.BOOTSTRAP_ADMIN_PASSWORD;
if (!email || !password) throw Error('Admin smoke test requires bootstrap credentials');

const app = await storefront();
let cookie = '';
async function request(path: string, body?: object) {
  const response = await app.request(path, {
    method: body ? 'POST' : 'GET',
    redirect: 'manual',
    headers: {
      'Content-Type': 'application/json',
      ...(cookie && { Cookie: cookie })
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
  const signedOut = await app.request('profile', {
    headers: { Cookie: cookie }, redirect: 'manual'
  });
  assert.equal(signedOut.status, 401, 'Logged-out session still active');
  console.log('Admin login, session, restricted menu and logout verified.');
} finally {
  await app.dispose();
}
