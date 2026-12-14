import { z } from 'zod';
import type { Client, QueryResultRow } from 'pg';
import { type App, fail, input, transaction } from './core.ts';
import { lockMenu, syncIngredients } from './inventory.ts';
import { drainMail } from './mail.ts';

const uuid = z.guid().toLowerCase();
const channels = ['direct_online', 'walk_in', 'swiggy', 'zomato', 'ubereats'] as const;
const commission = { direct_online: 2, walk_in: 0, swiggy: 24, zomato: 22, ubereats: 25 };
const checkout = z.object({
  fulfillment_type: z.enum(['delivery', 'pickup']).default('delivery'),
  delivery_address: z.string().trim().max(1000).default(''),
  address_details: z.string().trim().max(1000).default(''),
  delivery_lat: z.number().min(-90).max(90).nullish(),
  delivery_lng: z.number().min(-180).max(180).nullish(),
  kitchen_notes: z.string().trim().max(2000).default(''),
  payment_method: z.enum(['cash', 'online']).default('online'),
  customer_name: z.string().trim().max(150).nullish(),
  customer_phone: z.string().trim().max(40).nullish(),
  expected_total_cents: z.int().nonnegative().nullish(),
  items: z
    .array(
      z.object({
        menu_item_id: uuid,
        variant_id: uuid,
        quantity: z.int().min(1).max(50),
        addon_ids: z.array(uuid).max(100).default([]),
      }),
    )
    .min(1)
    .max(100),
});
const partner = checkout.omit({ payment_method: true, expected_total_cents: true }).extend({
  channel: z.enum(channels),
  customer_name: z.string().trim().min(1).max(150),
  discount_cents: z.int().nonnegative().default(0),
  platform_commission_pct: z.number().min(0).max(100).nullish(),
});
type Checkout = z.output<typeof checkout>;
type Partner = z.output<typeof partner>;
type User = { id: string; role: string };
type Ingredient = {
  track_stock: boolean;
  id: string;
  name: string;
  current_stock: number;
  storage_cost_per_unit_cents: number;
  is_available: boolean;
};
type Recipe = { ingredient_id: string; quantity_required: number; is_essential: boolean };
type Addon = {
  id: string;
  name: string;
  menu_item_id: string;
  ingredient_id: string | null;
  quantity_required: number;
  price_cents: number;
  calculated_cogs_cents: number;
  is_available: boolean;
};
type Variant = {
  id: string;
  menu_item_id: string;
  item_name: string;
  variant_name: string;
  is_active: boolean;
  is_available: boolean;
  prep_time_minutes: number;
  price_direct_cents: number;
  price_aggregator_cents: number;
  recipe: Recipe[];
};

async function resolveCart(db: Client, items: Checkout['items'], aggregator: boolean) {
  const variants = await db.query<Variant>(
    `
    SELECT v.*, m.name AS item_name, v.name AS variant_name, m.is_active, m.is_available, m.prep_time_minutes,
      ARRAY(SELECT to_jsonb(r) FROM variant_recipes r WHERE r.variant_id=v.id ORDER BY ingredient_id) AS recipe
    FROM menu_variants v JOIN menu_items m ON m.id=v.menu_item_id WHERE v.id=ANY($1::uuid[])`,
    [items.map((i) => i.variant_id)],
  );
  const addons = await db.query<Addon>('SELECT * FROM menu_addons WHERE id=ANY($1::uuid[])', [
    items.flatMap((i) => i.addon_ids),
  ]);
  const needed = new Map<string, number>();
  function reserve(id: string, amount: number) {
    needed.set(id, (needed.get(id) ?? 0) + amount);
  }
  const lines = items.map((item) => {
    const variant = variants.rows.find(
      (v) => v.id === item.variant_id && v.menu_item_id === item.menu_item_id,
    );
    if (!variant) fail(404, 'Requested menu item or variant not found');
    if (!variant.is_active || !variant.is_available) fail(400, variant.item_name + ' is unavailable');
    for (const r of variant.recipe)
      reserve(r.ingredient_id, r.is_essential ? r.quantity_required * item.quantity : 0);
    const snapshots = item.addon_ids.map((id) => {
      const addon = addons.rows.find((a) => a.id === id && a.menu_item_id === item.menu_item_id);
      if (!addon?.is_available) fail(400, 'Invalid or unavailable add-on');
      if (addon.ingredient_id) reserve(addon.ingredient_id, addon.quantity_required * item.quantity);
      return {
        addon_id: id,
        name: addon.name,
        price_cents: addon.price_cents,
        cogs_cents: addon.calculated_cogs_cents,
      };
    });
    return { variant, quantity: item.quantity, snapshots };
  });

  // Reserve every essential ingredient before allocating optional portions.
  const stock = await db.query<Ingredient>(
    'SELECT * FROM ingredients WHERE id=ANY($1::uuid[]) ORDER BY id FOR UPDATE',
    [[...needed.keys()]],
  );
  const ingredients = new Map(stock.rows.map((i) => [i.id, i]));
  for (const [id, amount] of needed) {
    const ing = ingredients.get(id);
    if (!ing || (amount > 0 && (!ing.is_available || (ing.track_stock && amount > ing.current_stock + 1e-6)))) {
      fail(400, 'Insufficient stock for ' + (ing?.name ?? 'ingredient'));
    }
  }
  const omitted: string[] = [];
  const payload = lines.map(({ variant: v, quantity, snapshots }) => {
    let recipeCost = 0;
    for (const r of v.recipe) {
      const ing = ingredients.get(r.ingredient_id)!;
      if (!r.is_essential) {
        const extra = r.quantity_required * quantity;
        if (!ing.is_available || (ing.track_stock && needed.get(ing.id)! + extra > ing.current_stock + 1e-6)) {
          omitted.push(ing.name + ' (' + quantity + ' × ' + v.item_name + ')');
          continue;
        }
        reserve(ing.id, extra);
      }
      recipeCost += r.quantity_required * ing.storage_cost_per_unit_cents;
    }
    const price = aggregator ? v.price_aggregator_cents : v.price_direct_cents;
    return {
      menu_item_id: v.menu_item_id,
      variant_id: v.id,
      item_name: v.item_name,
      variant_name: v.variant_name,
      quantity,
      unit_price_cents: price,
      addons_json: snapshots,
      line_total_cents: quantity * snapshots.reduce((sum, a) => sum + a.price_cents, price),
      line_cogs_cents: quantity * snapshots.reduce((sum, a) => sum + a.cogs_cents, Math.round(recipeCost)),
    };
  });
  const deductions = [...needed]
    .filter(([id, qty]) => qty > 0 && ingredients.get(id)!.track_stock)
    .map(([id, qty]) => ({ id, qty: Math.min(qty, ingredients.get(id)!.current_stock) }));
  return { payload, deductions, omitted, prep: Math.max(...variants.rows.map((v) => v.prep_time_minutes)) };
}

async function createOrder(db: Client, user: User, body: Checkout | Partner, key?: string) {
  const partnerOrder = 'channel' in body ? body : null;
  const channel = partnerOrder?.channel ?? 'direct_online';
  const aggregator = ['swiggy', 'zomato', 'ubereats'].includes(channel);
  if (key) {
    const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(JSON.stringify(body)));
    const params = [user.id, key, new Uint8Array(digest)];
    const claim = await db.query(
      `INSERT INTO order_checkout_keys(customer_id,key,request_hash)
      VALUES ($1,$2,$3) ON CONFLICT DO NOTHING`,
      params,
    );
    if (!claim.rowCount) {
      const {
        rows: [existing],
      } = await db.query(
        `SELECT order_id,request_hash=$3 AS matches
        FROM order_checkout_keys WHERE customer_id=$1 AND key=$2`,
        params,
      );
      if (!existing?.matches) fail(409, 'Checkout key already used for a different order');
      return detail(db, user, existing.order_id);
    }
  }

  let name = body.customer_name,
    phone = body.customer_phone,
    email = '';
  let address = body.delivery_address,
    details = body.address_details;
  let lat = body.delivery_lat,
    lng = body.delivery_lng;
  if (!partnerOrder) {
    const {
      rows: [profile],
    } = await db.query(
      `SELECT u.full_name,u.email,u.phone,
      coalesce(a.map_address,u.default_address) AS address, coalesce(a.address_details,u.address_details) AS details,
      CASE WHEN a.id IS NULL THEN u.default_lat ELSE a.lat END AS lat,
      CASE WHEN a.id IS NULL THEN u.default_lng ELSE a.lng END AS lng
      FROM users u LEFT JOIN customer_addresses a ON a.user_id=u.id AND a.is_default WHERE u.id=$1`,
      [user.id],
    );
    name ||= profile.full_name;
    phone ||= profile.phone;
    email = profile.email;
    if (body.fulfillment_type === 'pickup') address = 'Self-Pickup at Cloud Kitchen Counter';
    else if (!address) {
      address = profile.address.trim();
      details ||= profile.details;
      lat = profile.lat;
      lng = profile.lng;
      if (!address) fail(400, 'Delivery address is required');
    }
  }
  await lockMenu(db);
  const {
    rows: [settings],
  } = await db.query('SELECT * FROM kitchen_settings WHERE id=1 FOR SHARE');
  if (!settings.is_accepting_orders && channel === 'direct_online') fail(400, 'Kitchen is currently paused');
  const cart = await resolveCart(db, body.items, aggregator);
  const subtotal = cart.payload.reduce((sum, line) => sum + line.line_total_cents, 0);
  const cost = cart.payload.reduce((sum, line) => sum + line.line_cogs_cents, 0);
  const discount = Math.min(partnerOrder?.discount_cents ?? 0, subtotal);
  const billable = subtotal - discount;
  const packaging = channel === 'walk_in' ? 0 : settings.packaging_fee_cents;
  const delivery =
    channel === 'direct_online' && body.fulfillment_type === 'delivery' ? settings.delivery_fee_cents : 0;
  const tax = Number((BigInt(billable) * BigInt(settings.tax_rate_bps)) / 10000n);
  const total = billable + packaging + delivery + tax;
  const percent = partnerOrder?.platform_commission_pct ?? commission[channel];
  const fee = Math.round(billable * (percent / 100));
  const payout = total - fee - tax;
  if (![subtotal, total, cost, payout, payout - cost].every(Number.isSafeInteger))
    fail(400, 'Order exceeds supported amount');
  if (
    'expected_total_cents' in body &&
    body.expected_total_cents != null &&
    body.expected_total_cents !== total
  ) {
    fail(409, 'Prices changed. Review your order and try again.', 'CHECKOUT_PRICE_CHANGED');
  }
  const payment =
    'payment_method' in body ? body.payment_method : aggregator ? 'aggregator_settled' : 'online';
  const notes = [
    body.kitchen_notes,
    cart.omitted.length ? 'Optional ingredients unavailable: ' + cart.omitted.join(', ') : '',
  ]
    .filter(Boolean)
    .join('\n');
  const {
    rows: [order],
  } = await db.query(
    `INSERT INTO orders(order_number,customer_id,customer_name,customer_email,
    customer_phone,fulfillment_type,delivery_address,address_details,delivery_lat,delivery_lng,kitchen_notes,
    channel,payment_method,payment_status,subtotal_cents,discount_cents,packaging_fee_cents,delivery_fee_cents,
    tax_cents,total_cents,platform_commission_pct,platform_commission_cents,net_payout_cents,total_cogs_cents,
    net_profit_cents,estimated_prep_minutes)
    VALUES ('KTC-'||nextval('order_number_seq'),$1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,
      $17,$18,$19,$20,$21,$22,$23,$24,$25) RETURNING *`,
    [
      partnerOrder ? null : user.id,
      name,
      email,
      phone ?? '',
      body.fulfillment_type,
      address,
      details,
      lat,
      lng,
      notes,
      channel,
      payment,
      payment === 'cash' ? 'pending' : 'paid',
      subtotal,
      discount,
      packaging,
      delivery,
      tax,
      total,
      percent,
      fee,
      payout,
      cost,
      payout - cost,
      Math.max(settings.default_prep_minutes, cart.prep),
    ],
  );
  await db.query(
    `INSERT INTO order_items(order_id,menu_item_id,variant_id,item_name,variant_name,quantity,
    unit_price_cents,addons_json,line_total_cents,line_cogs_cents)
    SELECT $1,l.* FROM jsonb_to_recordset($2) AS l(menu_item_id uuid,variant_id uuid,item_name text,variant_name text,
      quantity int,unit_price_cents bigint,addons_json jsonb,line_total_cents bigint,line_cogs_cents bigint)`,
    [order.id, JSON.stringify(cart.payload)],
  );
  await db.query(
    `WITH used AS (
    UPDATE ingredients i SET current_stock=current_stock-x.qty,updated_at=now()
    FROM jsonb_to_recordset($1) AS x(id uuid,qty float8) WHERE i.id=x.id
    RETURNING i.id,x.qty,i.storage_unit,i.storage_cost_per_unit_cents)
    INSERT INTO inventory_transactions(ingredient_id,actor_user_id,order_id,transaction_type,quantity_delta,unit,cost_impact_cents,notes)
    SELECT id,$2,$3,'order_deduction',-qty,storage_unit,-round((qty*storage_cost_per_unit_cents)::numeric),$4 FROM used`,
    [JSON.stringify(cart.deductions), user.id, order.id, 'Deducted for order ' + order.order_number],
  );
  await db.query(
    `INSERT INTO order_status_events(order_id,status,title,description,actor_user_id)
    VALUES ($1,'pending','Order Placed',$2,$3)`,
    [order.id, 'Order ' + order.order_number + ' received by the kitchen.', user.id],
  );
  if (key)
    await db.query('UPDATE order_checkout_keys SET order_id=$1 WHERE customer_id=$2 AND key=$3', [
      order.id,
      user.id,
      key,
    ]);
  await syncIngredients(
    db,
    cart.deductions.map((i) => i.id),
  );
  return (await hydrate(db, [order], !!partnerOrder))[0];
}

async function hydrate(db: Client, rows: QueryResultRow[], staff: boolean) {
  if (!rows.length) return [];
  const ids = rows.map((o) => o.id);
  const items = (
    await db.query(
      `SELECT id,order_id,menu_item_id,variant_id,item_name,variant_name,
    quantity,unit_price_cents,addons_json AS add_ons,line_total_cents,line_cogs_cents
    FROM order_items WHERE order_id=ANY($1::uuid[]) ORDER BY id`,
      [ids],
    )
  ).rows;
  const events = (
    await db.query(
      `SELECT id,order_id,status,title,description,created_at FROM order_status_events
    WHERE order_id=ANY($1::uuid[]) ORDER BY created_at,id`,
      [ids],
    )
  ).rows;
  if (!staff) {
    for (const order of rows) {
      for (const key of [
        'platform_commission_pct',
        'platform_commission_cents',
        'net_payout_cents',
        'total_cogs_cents',
        'net_profit_cents',
      ])
        delete order[key];
    }
    for (const item of items) {
      delete item.line_cogs_cents;
      for (const addon of item.add_ons) delete addon.cogs_cents;
    }
  }
  return rows.map((o) => ({
    ...o,
    items: items.filter((i) => i.order_id === o.id),
    timeline: events.filter((e) => e.order_id === o.id),
  }));
}

async function authorized(db: Client, user: User, id: string, lock = false) {
  const {
    rows: [order],
  } = await db.query('SELECT * FROM orders WHERE id=$1' + (lock ? ' FOR UPDATE' : ''), [id]);
  if (!order) fail(404, 'Order not found');
  if (user.role === 'customer' && order.customer_id !== user.id)
    fail(403, 'Order belongs to a different customer');
  return order;
}

async function detail(db: Client, user: User, id: string) {
  const order = await authorized(db, user, id);
  return (await hydrate(db, [order], user.role !== 'customer'))[0];
}

const transitions = {
  accepted: ['pending'],
  preparing: ['pending', 'accepted'],
  ready: ['preparing'],
  out_for_delivery: ['ready'],
  delivered: ['ready', 'out_for_delivery'],
  cancelled: ['pending', 'accepted', 'preparing', 'ready', 'out_for_delivery'],
};
const statusBody = z.object({
  status: z.enum(['accepted', 'preparing', 'ready', 'out_for_delivery', 'delivered', 'cancelled']),
  note: z.string().trim().max(1000).nullish(),
});
const descriptions = {
  accepted: ['Order Accepted', 'Kitchen confirmed your order.'],
  preparing: ['Preparing Your Meal', 'The kitchen started cooking your meal.'],
  ready: ['Packed & Quality Checked', 'Your order is ready for handoff.'],
  out_for_delivery: ['Out for Delivery', 'The rider picked up your order.'],
  delivered: ['Delivered', 'Your order was handed over.'],
  cancelled: ['Order Cancelled', 'Cancelled by kitchen'],
};

async function change(db: Client, user: User, id: string, { status, note }: z.output<typeof statusBody>) {
  if (status === 'cancelled') await lockMenu(db);
  const current = await authorized(db, user, id, true);
  if (!transitions[status].includes(current.status))
    fail(400, 'Invalid transition from ' + current.status + ' to ' + status);
  const [title, description] = descriptions[status];
  const message = note || description;
  if (status === 'cancelled') {
    if (user.role === 'customer' && !['pending', 'accepted'].includes(current.status))
      fail(400, 'The kitchen is already preparing this order');
    const restored = await db.query(
      `WITH restored AS (
        INSERT INTO inventory_transactions(ingredient_id,actor_user_id,order_id,transaction_type,quantity_delta,unit,cost_impact_cents,notes)
        SELECT ingredient_id,$2,order_id,'order_restore',-quantity_delta,unit,-cost_impact_cents,$3
        FROM inventory_transactions WHERE order_id=$1 AND transaction_type='order_deduction'
        RETURNING ingredient_id,quantity_delta
      ) UPDATE ingredients i SET current_stock=i.current_stock+r.qty,updated_at=now()
      FROM (SELECT ingredient_id,sum(quantity_delta) AS qty FROM restored GROUP BY ingredient_id) r
      WHERE i.id=r.ingredient_id RETURNING i.id`,
      [id, user.id, 'Restored on cancellation of ' + current.order_number],
    );
    await syncIngredients(
      db,
      restored.rows.map((i) => i.id),
    );
  }
  const {
    rows: [updated],
  } = await db.query(
    `UPDATE orders SET status=$1,updated_at=now(),
      payment_status=CASE WHEN $1='delivered' THEN 'paid' WHEN $1='cancelled' AND payment_status='paid' THEN 'refunded' ELSE payment_status END,
      cancellation_reason=CASE WHEN $1='cancelled' THEN $2 ELSE cancellation_reason END,
      accepted_at=CASE WHEN $1 IN ('accepted','preparing') THEN coalesce(accepted_at,now()) ELSE accepted_at END,
      preparing_at=CASE WHEN $1='preparing' THEN now() ELSE preparing_at END,
      ready_at=CASE WHEN $1='ready' THEN now() ELSE ready_at END,
      dispatched_at=CASE WHEN $1='out_for_delivery' THEN now() ELSE dispatched_at END,
      delivered_at=CASE WHEN $1='delivered' THEN now() ELSE delivered_at END,
      cancelled_at=CASE WHEN $1='cancelled' THEN now() ELSE cancelled_at END
      WHERE id=$3 RETURNING *`,
    [status, message, id],
  );
  await db.query(
    `INSERT INTO order_status_events(order_id,status,title,description,actor_user_id)
    VALUES($1,$2,$3,$4,$5)`,
    [id, status, title, message, user.id],
  );
  if (status === 'delivered' && updated.customer_email) {
    await db.query('INSERT INTO mail_outbox(payload) VALUES($1)', [{ invoice_order_id: id }]);
  }
  return (await hydrate(db, [updated], user.role !== 'customer'))[0];
}

const historyQuery = z.object({
  from: z.iso.datetime({ offset: true }).optional(),
  status: z.enum(['all', 'active', 'delivered', 'cancelled']).default('all'),
  q: z.string().trim().default(''),
  offset: z.coerce.number().int().nonnegative().default(0),
  limit: z.coerce.number().int().min(1).max(100).default(30),
  format: z.string().optional(),
});
async function history(db: Client, query: z.output<typeof historyQuery>) {
  const csv = query.format === 'csv';
  const fields = csv
    ? 'o.order_number,o.created_at,o.status,o.channel,o.customer_name,o.fulfillment_type,o.subtotal_cents,o.tax_cents,o.total_cents'
    : 'o.*';
  const result = await db.query(
    `SELECT ${fields} FROM orders o
    WHERE ($1='all' OR o.status=$1 OR ($1='active' AND o.status NOT IN ('delivered','cancelled')))
      AND ($2::timestamptz IS NULL OR o.created_at >= $2)
      AND ($3='' OR strpos(lower(o.order_number),$3)>0 OR strpos(lower(o.customer_name),$3)>0
        OR strpos(o.customer_phone,$3)>0 OR strpos(o.id::text,$3)>0 OR EXISTS
        (SELECT 1 FROM order_items i WHERE i.order_id=o.id AND strpos(lower(i.item_name),$3)>0))
    ORDER BY o.created_at DESC,o.id DESC LIMIT $4 OFFSET $5`,
    [
      query.status,
      query.from,
      query.q.slice(0, 200).toLowerCase(),
      csv ? 5000 : query.limit + 1,
      csv ? 0 : query.offset,
    ],
  );
  if (!csv)
    return Response.json({
      orders: await hydrate(db, result.rows.slice(0, query.limit), true),
      has_more: result.rows.length > query.limit,
    });
  function escape(value: string) {
    const safe = /^\s*[=+@\-＝＋＠－]|^[\t\r\n]/u.test(value) ? "'" + value : value;
    return '"' + safe.replaceAll('"', '""') + '"';
  }
  const rows = result.rows.map((r) =>
    [
      r.order_number,
      r.created_at.toISOString(),
      r.status,
      r.channel,
      r.customer_name,
      r.fulfillment_type,
      ...[r.subtotal_cents, r.tax_cents, r.total_cents].map((v) => (v / 100).toFixed(2)),
    ]
      .map(escape)
      .join(','),
  );
  rows.unshift('Order Number,Created At,Status,Channel,Customer,Fulfillment,Subtotal,Tax,Total');
  return new Response(rows.join('\r\n') + '\r\n', {
    headers: {
      'Content-Type': 'text/csv; charset=utf-8',
      'Content-Disposition': 'attachment; filename="prepos-order-history.csv"',
    },
  });
}

function polling() {
  return new Response('retry: 10000\n: workers-stateless\n\n', {
    headers: {
      'Content-Type': 'text/event-stream',
      'Cache-Control': 'no-cache',
      'X-Accel-Buffering': 'no',
    },
  });
}

const settingsSchema = z
  .object({
    kitchen_name: z.string().trim().min(1).max(150),
    is_accepting_orders: z.boolean(),
    default_prep_minutes: z.int().min(5).max(1440),
    packaging_fee_cents: z.int().nonnegative(),
    delivery_fee_cents: z.int().nonnegative(),
    tax_rate_bps: z.int().min(0).max(3000),
  })
  .partial();

export function orders(app: App) {
  app.post('/api/v1/orders', async (c) => {
    const { db, user } = c.var;
    if (user.role !== 'customer') fail(403, 'Use the partner console for staff orders');
    const key = uuid.optional().parse(c.req.header('Idempotency-Key'));
    const body = await input(c, checkout);
    return c.json(await transaction(db, () => createOrder(db, user, body, key)), 201);
  });
  app.get('/api/v1/orders', async (c) => {
    const { db, user } = c.var;
    if (user.role !== 'customer') fail(403, 'Use the partner console for staff orders');
    const { rows } = await db.query(
      'SELECT * FROM orders WHERE customer_id=$1 ORDER BY created_at DESC LIMIT 50',
      [user.id],
    );
    return c.json({ orders: await hydrate(db, rows, false) });
  });
  app.get('/api/v1/orders/:id', async (c) =>
    c.json(await detail(c.var.db, c.var.user, uuid.parse(c.req.param('id')))),
  );
  app.get('/api/v1/orders/:id/stream', async (c) => {
    await authorized(c.var.db, c.var.user, uuid.parse(c.req.param('id')));
    return polling();
  });
  app.post('/api/v1/orders/:id/cancel', async (c) => {
    const { db, user } = c.var;
    const id = uuid.parse(c.req.param('id'));
    const body = c.req.raw.body
      ? await input(c, z.object({ reason: z.string().trim().max(1000).nullish() }))
      : {};
    const note = body.reason || (user.role === 'customer' ? 'Cancelled by customer' : 'Cancelled by kitchen');
    return c.json(await transaction(db, () => change(db, user, id, { status: 'cancelled', note })));
  });
  app.get('/api/v1/kitchen/orders', async (c) => {
    const db = c.var.db;
    const status = c.req.query('status');
    const list =
      status && status !== 'all'
        ? await db.query('SELECT * FROM orders WHERE status=$1 ORDER BY created_at LIMIT 100', [status])
        : await db.query(
            "SELECT * FROM orders ORDER BY status IN ('delivered','cancelled'),created_at DESC LIMIT 120",
          );
    const batch = await db.query(`SELECT i.item_name,i.variant_name,sum(i.quantity) AS total_quantity,
      count(DISTINCT i.order_id) AS order_count FROM order_items i JOIN orders o ON i.order_id=o.id
      WHERE o.status IN ('pending','accepted','preparing') GROUP BY i.item_name,i.variant_name ORDER BY total_quantity DESC,i.item_name`);
    const settings = await db.query('SELECT * FROM kitchen_settings WHERE id=1');
    return c.json({
      orders: await hydrate(db, list.rows, true),
      batch_summary: batch.rows,
      settings: settings.rows[0],
    });
  });
  app.post('/api/v1/kitchen/orders', async (c) => {
    const { db, user } = c.var;
    const body = await input(c, partner);
    return c.json(await transaction(db, () => createOrder(db, user, body)), 201);
  });
  app.patch('/api/v1/kitchen/orders/:id/status', async (c) => {
    const { db, user } = c.var;
    const id = uuid.parse(c.req.param('id'));
    const body = await input(c, statusBody);
    const result = await transaction(db, () => change(db, user, id, body));
    if (body.status === 'delivered' && c.env.SMTP_FROM) c.executionCtx.waitUntil(drainMail(c.env));
    return c.json(result);
  });
  app.get('/api/v1/kitchen/stream', () => polling());
  app.get('/api/v1/kitchen/order-history', async (c) => history(c.var.db, historyQuery.parse(c.req.query())));
  app.get('/api/v1/kitchen/settings', async (c) =>
    c.json((await c.var.db.query('SELECT * FROM kitchen_settings WHERE id=1')).rows[0]),
  );
  app.patch('/api/v1/kitchen/settings', async (c) => {
    const s = await input(c, settingsSchema);
    const result = await c.var.db.query(
      `UPDATE kitchen_settings SET kitchen_name=coalesce($1,kitchen_name),
      is_accepting_orders=coalesce($2,is_accepting_orders),default_prep_minutes=coalesce($3,default_prep_minutes),
      packaging_fee_cents=coalesce($4,packaging_fee_cents),delivery_fee_cents=coalesce($5,delivery_fee_cents),
      tax_rate_bps=coalesce($6,tax_rate_bps),updated_at=now() WHERE id=1 RETURNING *`,
      [
        s.kitchen_name,
        s.is_accepting_orders,
        s.default_prep_minutes,
        s.packaging_fee_cents,
        s.delivery_fee_cents,
        s.tax_rate_bps,
      ],
    );
    return c.json(result.rows[0]);
  });
}
