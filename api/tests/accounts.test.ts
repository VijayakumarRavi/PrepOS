import { after, test } from 'node:test';
import assert from 'node:assert/strict';
import { db, request, ids } from './helper.ts';
import { moderation } from '../reviews.ts';
after(async () => {
  await db.end();
});

test('profile ignores privilege changes, checks live session, deactivation and MFA', async () => {
  const path = '/api/v1/profile';
  const response = await request(path, 'customer', 'PATCH', { full_name: 'Test customer', role: 'admin' });
  assert.equal(response.status, 200);
  assert.equal(((await response.json()) as { role: string }).role, 'customer');
  await db.query("INSERT INTO auth.mfa_factors VALUES($1,'verified')", [ids.customer]);
  assert.equal((await request(path, 'customer')).status, 403);
  await db.query('DELETE FROM auth.mfa_factors WHERE user_id=$1', [ids.customer]);
  await db.query('UPDATE users SET is_active=false WHERE id=$1', [ids.customer]);
  assert.equal((await request(path, 'customer')).status, 403);
  await db.query('UPDATE users SET is_active=true WHERE id=$1', [ids.customer]);
  await db.query('DELETE FROM auth.sessions WHERE user_id=$1', [ids.kitchen_staff]);
  assert.equal((await request(path, 'kitchen_staff')).status, 401);
});
test('address defaults survive concurrent writes, cross-user access and deletion', async () => {
  const path = '/api/v1/profile/addresses';
  const add = async (map_address: string) => {
    const res = await request(path, 'customer', 'POST', {
      map_address,
      address_details: 'Flat 1',
      lat: 12,
      lng: 77,
      is_default: true,
    });
    assert.equal(res.status, 201);
    return res.json() as Promise<{ id: string }>;
  };
  const [a, b] = await Promise.all([add('First'), add('Second')]);
  assert.equal((await request(path + '/' + a.id + '/default', 'admin', 'PATCH')).status, 404);
  assert.equal((await request(path + '/' + a.id + '/default', 'customer', 'PATCH')).status, 200);
  assert.equal((await request(path + '/' + a.id, 'customer', 'DELETE')).status, 200);
  const { rows } = await db.query('SELECT id FROM customer_addresses WHERE user_id=$1 AND is_default', [
    ids.customer,
  ]);
  assert.deepEqual(rows, [{ id: b.id }]);
});
test('reviews enforce ownership, report deduplication and moderation', async () => {
  assert.ok(moderation('p0rn'));
  assert.ok(moderation('f*ck'));
  assert.equal(moderation('Tasty lunch'), null);
  const path = '/api/v1/reviews';
  const review = { rating: 5, comment: 'Fresh and hot' };
  assert.equal(
    (await request(path, 'customer', 'POST', { ...review, order_id: crypto.randomUUID() })).status,
    403,
  );
  const res = await request(path, 'customer', 'POST', review);
  assert.equal(res.status, 201);
  const { id } = (await res.json()) as { id: string };
  for (const role of ['admin', 'admin', 'customer'] as const)
    assert.equal((await request(path + '/' + id + '/report', role, 'POST', {})).status, 200);
  const { rows } = await db.query('SELECT report_count,moderation_status FROM reviews WHERE id=$1', [id]);
  assert.deepEqual(rows, [{ report_count: 2, moderation_status: 'flagged_nsfw' }]);
  assert.equal(
    (
      await request('/api/v1/admin/reviews/' + id + '/moderate', 'admin', 'PATCH', {
        moderation_status: 'approved',
      })
    ).status,
    200,
  );
});
