import { after, test } from 'node:test';
import assert from 'node:assert/strict';
import { db, request, ids } from './helper.ts';
import { drainMail } from '../mail.ts';
import type { Env } from '../core.ts';

after(() => db.end());

async function fixture() {
  const tag = crypto.randomUUID();
  const {
    rows: [ingredient],
  } = await db.query(
    `INSERT INTO ingredients(name,category,item_type,purchase_unit,storage_unit,purchase_cost_cents,purchase_to_storage_ratio,storage_cost_per_unit_cents,current_stock)
    VALUES ($1,'produce','ingredient','kg','g',1000,1000,1,6) RETURNING id`,
    [tag],
  );
  const {
    rows: [category],
  } = await db.query('INSERT INTO menu_categories(name,slug) VALUES($1,$1) RETURNING id', [tag]);
  const {
    rows: [dish],
  } = await db.query('INSERT INTO menu_items(name,category_id) VALUES($1,$2) RETURNING id', [
    tag,
    category.id,
  ]);
  const {
    rows: [variant],
  } = await db.query(
    `INSERT INTO menu_variants(menu_item_id,name,price_direct_cents,price_aggregator_cents)
    VALUES($1,'Regular',1000,1500) RETURNING id`,
    [dish.id],
  );
  await db.query('INSERT INTO variant_recipes(variant_id,ingredient_id,quantity_required) VALUES($1,$2,2)', [
    variant.id,
    ingredient.id,
  ]);
  const {
    rows: [addon],
  } = await db.query(
    `INSERT INTO menu_addons(menu_item_id,name,ingredient_id,quantity_required,price_cents,calculated_cogs_cents)
    VALUES($1,'Extra', $2,1,100,1) RETURNING id`,
    [dish.id, ingredient.id],
  );
  const settings = (await db.query('SELECT * FROM kitchen_settings')).rows[0];
  const total = 2200 + settings.packaging_fee_cents + Math.floor((2200 * settings.tax_rate_bps) / 10000);
  const item = { menu_item_id: dish.id, variant_id: variant.id, quantity: 2, addon_ids: [addon.id] };
  const body = { items: [item], fulfillment_type: 'pickup', expected_total_cents: total };
  const stock = async () =>
    (await db.query('SELECT current_stock FROM ingredients WHERE id=$1', [ingredient.id])).rows[0]
      .current_stock;
  return { body, stock, tag };
}

const base = '/api/v1/orders';
const kitchen = '/api/v1/kitchen';
test('a checkout key commits once and cancellation reverses each ingredient exactly once', async () => {
  const { body, stock } = await fixture();
  const headers = { 'Idempotency-Key': crypto.randomUUID() };
  const post = (extra = {}) => request(base, 'customer', 'POST', { ...body, ...extra }, headers);
  const stale = await post({ expected_total_cents: 1 });
  assert.equal(stale.status, 409);
  assert.equal(((await stale.json()) as { error: { code: string } }).error.code, 'CHECKOUT_PRICE_CHANGED');
  assert.equal(await stock(), 6);
  const [first, retry] = await Promise.all([post(), post()]);
  assert.equal(first.status, 201);
  assert.equal(retry.status, 201);
  const order = (await first.json()) as { id: string; items: { add_ons: object[] }[]; customer_id: string };
  assert.equal(((await retry.json()) as { id: string }).id, order.id);
  assert.equal(order.customer_id, ids.customer);
  assert.ok(!('net_profit_cents' in order));
  assert.ok(!('cogs_cents' in order.items[0].add_ons[0]));
  assert.equal(await stock(), 0);
  assert.equal((await post({ kitchen_notes: 'different' })).status, 409);
  const cancel = () => request(base + '/' + order.id + '/cancel', 'customer', 'POST');
  const results = await Promise.all([cancel(), cancel()]);
  assert.deepEqual(results.map((r) => r.status).sort(), [200, 400]);
  assert.equal(await stock(), 6);
  const ledger = await db.query(
    'SELECT quantity_delta FROM inventory_transactions WHERE order_id=$1 ORDER BY quantity_delta',
    [order.id],
  );
  assert.deepEqual(
    ledger.rows.map((r) => r.quantity_delta),
    [-6, 6],
  );
});

test('independent concurrent orders cannot oversell and one invoice survives delivery retries', async () => {
  const { body, stock, tag } = await fixture();
  const post = () =>
    request(base, 'customer', 'POST', { ...body, customer_name: '<User>', payment_method: 'cash' });
  const results = await Promise.all([post(), post()]);
  assert.deepEqual(results.map((r) => r.status).sort(), [201, 400]);
  const { id } = (await results.find((r) => r.ok)!.json()) as { id: string };
  const feed = await request(kitchen + '/orders', 'kitchen_staff');
  const data = (await feed.json()) as {
    batch_summary: { item_name: string; total_quantity: number; order_count: number }[];
  };
  const batch = data.batch_summary.find((row) => row.item_name === tag);
  assert.equal(batch?.total_quantity, 2);
  assert.equal(batch?.order_count, 1);
  const stream = await request(base + '/' + id + '/stream', 'customer');
  assert.equal(stream.headers.get('content-type'), 'text/event-stream');
  assert.match(await stream.text(), /retry: 10000/);
  const advance = (status: string) =>
    request(kitchen + '/orders/' + id + '/status', 'kitchen_staff', 'PATCH', { status });
  assert.equal((await advance('ready')).status, 400);
  assert.equal((await advance('preparing')).status, 200);
  assert.equal((await request(base + '/' + id + '/cancel', 'customer', 'POST')).status, 400);
  assert.equal((await advance('ready')).status, 200);
  assert.equal((await advance('delivered')).status, 200);
  assert.equal((await advance('delivered')).status, 400);
  assert.equal(await stock(), 0);
  const count = async () =>
    (await db.query("SELECT count(*) AS n FROM mail_outbox WHERE payload->>'invoice_order_id'=$1", [id]))
      .rows[0].n;
  assert.equal(await count(), 1);
  const env = {
    DB: { connectionString: process.env.TEST_DATABASE_URL! },
    SMTP_FROM: 'test@example.test',
    RESEND_API_KEY: 'test',
    PUBLIC_APP_URL: 'https://example.test',
  } as Env;
  const original = globalThis.fetch;
  const deliveries: string[] = [];
  try {
    globalThis.fetch = async () => new Response(null, { status: 503 });
    await drainMail(env);
    assert.equal(await count(), 1);
    const retry = await db.query(
      "UPDATE mail_outbox SET available_at=now() WHERE payload->>'invoice_order_id'=$1 AND attempts=1 AND available_at>now()",
      [id],
    );
    assert.equal(retry.rowCount, 1);
    globalThis.fetch = async (_url, options) => {
      deliveries.push(String(options?.body));
      return Response.json({ ok: true });
    };
    await drainMail(env);
  } finally {
    globalThis.fetch = original;
  }
  assert.equal(await count(), 0);
  assert.ok(deliveries.some((html) => html.includes(tag) && html.includes('&lt;User&gt;')));
});

test('partner pricing, customer isolation and safe CSV export', async () => {
  const { body, tag } = await fixture();
  const response = await request(kitchen + '/orders', 'kitchen_staff', 'POST', {
    ...body,
    channel: 'swiggy',
    customer_name: '=DANGER,"Name"',
  });
  assert.equal(response.status, 201);
  const order = (await response.json()) as {
    id: string;
    subtotal_cents: number;
    platform_commission_cents: number;
    total_cogs_cents: number;
  };
  assert.equal(order.subtotal_cents, 3200);
  assert.equal(order.platform_commission_cents, 768);
  assert.equal(order.total_cogs_cents, 6);
  for (const suffix of ['', '/stream', '/cancel']) {
    assert.equal(
      (await request(base + '/' + order.id + suffix, 'customer', suffix === '/cancel' ? 'POST' : 'GET'))
        .status,
      403,
    );
  }
  const history = await request(kitchen + '/order-history?status=active&limit=1&q=' + tag, 'kitchen_staff');
  const page = (await history.json()) as { orders: { id: string }[]; has_more: boolean };
  assert.equal(page.orders[0].id, order.id);
  assert.equal(page.has_more, false);
  const csv = await request(kitchen + '/order-history?format=csv&q=' + tag, 'kitchen_staff');
  assert.match(await csv.text(), /"'=DANGER,""Name"""/);
  assert.equal(
    (await request(kitchen + '/settings', 'kitchen_staff', 'PATCH', { tax_rate_bps: 1 })).status,
    403,
  );
});

test('estimated ingredients cost a real checkout without phantom stock deductions', async () => {
  const {rows:[v]}=await db.query(`SELECT v.*,a.id AS aid,a.price_cents,a.calculated_cogs_cents AS extra
    FROM menu_variants v JOIN menu_items m ON m.id=v.menu_item_id JOIN menu_addons a ON a.menu_item_id=m.id
    WHERE m.name='Oats Banana Smoothie' AND v.is_default LIMIT 1`);
  const {rows:[s]}=await db.query('SELECT * FROM kitchen_settings');
  const amount=Number(v.price_direct_cents)+Number(v.price_cents);
  const response=await request(base,'customer','POST',{items:[{menu_item_id:v.menu_item_id,variant_id:v.id,addon_ids:[v.aid],quantity:1}],
    fulfillment_type:'pickup',expected_total_cents:amount+Number(s.packaging_fee_cents)+Math.floor(amount*s.tax_rate_bps/10000)}, {'Idempotency-Key':crypto.randomUUID()});
  assert.equal(response.status,201);
  const {rows:[order]}=await db.query("SELECT * FROM orders WHERE customer_id=$1 ORDER BY created_at DESC LIMIT 1",[ids.customer]);
  assert.equal(Number(order.total_cogs_cents),Number(v.calculated_cogs_cents)+Number(v.extra));
  assert.equal((await db.query('SELECT id FROM inventory_transactions WHERE order_id=$1',[order.id])).rowCount,0);
});
