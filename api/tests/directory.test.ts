import { after, test } from 'node:test';
import assert from 'node:assert/strict';
import { db, request, ids } from './helper.ts';

after(async () => {
  await db.end();
});

test('only admins list users and update customer contact numbers', async () => {
  const path = '/api/v1/admin/users';
  const edit = path + '/' + ids.customer + '/phone';
  const phone = '+91 98765 43210';
  assert.equal((await request(path, 'public')).status, 401);
  for (const role of ['customer', 'kitchen_staff'] as const) {
    assert.equal((await request(path, role)).status, 403);
    assert.equal((await request(edit, role, 'PATCH', { phone })).status, 403);
  }
  assert.equal((await request(edit, 'admin', 'PATCH', { phone: 'invalid' })).status, 400);
  assert.equal(
    (
      await request(path + '/' + ids.admin + '/phone', 'admin', 'PATCH', {
        phone,
      })
    ).status,
    404,
  );
  assert.equal((await request(edit, 'admin', 'PATCH', { phone })).status, 200);
  const directory = await (
    await request(path, 'admin')
  ).json<{
    users: { role: string; phone: string; id: string }[];
    customers: number;
    total: number;
  }>();
  assert.ok(directory.total > directory.customers);
  assert.ok(
    directory.users.every(
      (u) => u.role === 'customer' && !('password_hash' in u) && !('default_address' in u),
    ),
  );
  assert.equal(directory.users.find((u) => u.id === ids.customer)?.phone, phone);
  const all = await (await request(path + '?scope=all&page=1', 'admin')).json<{ users: { id: string }[] }>();
  assert.ok(all.users.some((u) => u.id === ids.admin));
  assert.equal((await request('/api/v1/profile', 'customer', 'PATCH', { phone: '123' })).status, 400);
  assert.equal(
    (
      await request('/api/v1/profile', 'customer', 'PATCH', {
        phone: '9876543210',
      })
    ).status,
    200,
  );
});
