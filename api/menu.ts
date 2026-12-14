import type { Client } from 'pg';
import { z } from 'zod';
import { type App, fail, input, transaction, upload } from './core.ts';
import { lockMenu, syncMenu } from './inventory.ts';

const name = z.string().trim().min(1);
const category = z.object({ name, slug: name.nullish(), sort_order: z.int32().default(0) });
const recipe = z.object({
  ingredient_id: z.uuid(),
  quantity_required: z.number().positive(),
  is_essential: z.boolean().default(true),
});
const variant = z.object({
  id: z.uuid().nullish(),
  name,
  price_direct_cents: z.int().nonnegative(),
  price_aggregator_cents: z.int().nonnegative(),
  is_default: z.boolean().default(false),
  recipe: z.array(recipe).default([]),
});
const addon = z.object({
  id: z.uuid().nullish(),
  name,
  price_cents: z.int().nonnegative(),
  ingredient_id: z.uuid().nullish(),
  quantity_required: z.number().nonnegative().default(0),
});
const dish = z.object({
  category_id: z.uuid(),
  name,
  description: z.string().trim(),
  dietary_tags: z.array(z.string()),
  prep_time_minutes: z.int32().positive(),
  is_veg: z.boolean(),
  is_active: z.boolean(),
  variants: z.array(variant).min(1),
  add_ons: z.array(addon),
});
const createDish = dish.extend({
  description: dish.shape.description.default(''),
  dietary_tags: dish.shape.dietary_tags.default([]),
  prep_time_minutes: dish.shape.prep_time_minutes.default(15),
  is_veg: z.boolean().default(true),
  is_active: z.boolean().default(true),
  add_ons: dish.shape.add_ons.default([]),
});

async function categories(db: Client) {
  return (await db.query('SELECT id, name, slug, sort_order FROM menu_categories ORDER BY sort_order, name'))
    .rows;
}

// Read the dish, variants and add-ons in one snapshot. Limit recipes and costs to admins.
async function items(db: Client, admin: boolean, id?: string) {
  const { rows } = await db.query(
    `
    SELECT m.id, m.category_id, c.name AS category_name, c.slug AS category_slug,
      m.name, m.description, COALESCE('/api/v1/media/' || m.image_r2_key,m.bundled_image) AS image_url, m.dietary_tags,
      m.prep_time_minutes, m.is_veg, m.is_active, m.is_available, m.unavailable_reason,
      ARRAY(
        SELECT jsonb_build_object('id',v.id, 'menu_item_id',v.menu_item_id, 'name',v.name,
          'price_direct_cents',v.price_direct_cents, 'price_aggregator_cents',v.price_aggregator_cents,
          'is_default',v.is_default,
          'ingredients',ARRAY(SELECT i.name FROM variant_recipes r JOIN ingredients i ON i.id=r.ingredient_id
            WHERE r.variant_id=v.id AND i.item_type='ingredient' ORDER BY r.quantity_required DESC,i.name),
          'nutrition', (SELECT CASE WHEN bool_and(i.nutrients IS NOT NULL) THEN
            ARRAY[sum(i.nutrients[1]*portion),sum(i.nutrients[2]*portion),sum(i.nutrients[3]*portion),sum(i.nutrients[4]*portion)] END
            FROM variant_recipes r JOIN ingredients i ON i.id=r.ingredient_id
            CROSS JOIN LATERAL (SELECT r.quantity_required / CASE WHEN i.storage_unit='pc' THEN 1 ELSE 100 END AS portion) p
            WHERE r.variant_id=v.id AND i.item_type='ingredient'))
          || CASE WHEN $1 THEN jsonb_build_object('calculated_cogs_cents',v.calculated_cogs_cents,
            'recipe', ARRAY(
              SELECT jsonb_build_object('ingredient_id',r.ingredient_id, 'ingredient_name',i.name,
                'storage_unit',i.storage_unit, 'quantity_required',r.quantity_required,
                'is_essential',r.is_essential, 'current_stock',i.current_stock, 'is_available',i.is_available)
              FROM variant_recipes r JOIN ingredients i ON i.id=r.ingredient_id
              WHERE r.variant_id=v.id ORDER BY i.name
            )) ELSE '{}'::jsonb END
        FROM menu_variants v WHERE v.menu_item_id=m.id ORDER BY v.is_default DESC,v.price_direct_cents,v.id
      ) AS variants,
      ARRAY(
        SELECT jsonb_build_object('id',a.id, 'menu_item_id',a.menu_item_id, 'name',a.name,
          'nutrition',(SELECT CASE WHEN i.nutrients IS NOT NULL THEN
            ARRAY(SELECT n*a.quantity_required / CASE WHEN i.storage_unit='pc' THEN 1 ELSE 100 END FROM unnest(i.nutrients) n)
            END FROM ingredients i WHERE i.id=a.ingredient_id),
          'group_name',a.group_name, 'price_cents',a.price_cents, 'is_available',a.is_available,
          'ingredient_id',a.ingredient_id, 'quantity_required',a.quantity_required)
          || CASE WHEN $1 THEN jsonb_build_object('calculated_cogs_cents',a.calculated_cogs_cents)
                  ELSE '{}'::jsonb END
        FROM menu_addons a WHERE a.menu_item_id=m.id ORDER BY a.group_name,a.price_cents,a.id
      ) AS add_ons
    FROM menu_items m JOIN menu_categories c ON c.id=m.category_id
    WHERE ($1::boolean OR m.is_active) AND ($2::uuid IS NULL OR m.id=$2)
    ORDER BY c.sort_order,m.name`,
    [admin, id],
  );
  return rows;
}

async function replaceVariants(db: Client, itemId: string, variants: z.infer<typeof variant>[]) {
  const retained = variants.flatMap((v) => (v.id ? [v.id] : []));
  // Free the unique names first so two existing variants can swap names.
  const result = await db.query(
    `UPDATE menu_variants SET name=gen_random_uuid()::text
    WHERE menu_item_id=$1 AND id=ANY($2)`,
    [itemId, retained],
  );
  if (result.rowCount !== retained.length) fail(400, 'Variant IDs must be unique and belong to this item');
  await db.query('DELETE FROM menu_variants WHERE menu_item_id=$1 AND id<>ALL($2)', [itemId, retained]);
  await db.query('DELETE FROM variant_recipes WHERE variant_id=ANY($1)', [retained]);
  const index = Math.max(
    0,
    variants.findIndex((v) => v.is_default),
  );
  const data = variants.map((v, i) => ({ ...v, id: v.id ?? crypto.randomUUID(), is_default: i === index }));
  await db.query(
    `INSERT INTO menu_variants (id,menu_item_id,name,price_direct_cents,price_aggregator_cents,is_default)
    SELECT id,$1,name,price_direct_cents,price_aggregator_cents,is_default
    FROM jsonb_to_recordset($2) AS v(id uuid,name text,price_direct_cents bigint,price_aggregator_cents bigint,is_default boolean)
    ON CONFLICT (id) DO UPDATE SET name=EXCLUDED.name,price_direct_cents=EXCLUDED.price_direct_cents,
      price_aggregator_cents=EXCLUDED.price_aggregator_cents,is_default=EXCLUDED.is_default`,
    [itemId, JSON.stringify(data)],
  );
  const lines = data.flatMap((v) => v.recipe.map((line) => ({ ...line, variant_id: v.id })));
  if (lines.length)
    await db.query(
      `INSERT INTO variant_recipes (variant_id,ingredient_id,quantity_required,is_essential)
    SELECT * FROM jsonb_to_recordset($1) AS r(variant_id uuid,ingredient_id uuid,quantity_required float8,is_essential boolean)`,
      [JSON.stringify(lines)],
    );
}

async function replaceAddons(db: Client, itemId: string, addons: z.infer<typeof addon>[]) {
  const retained = addons.flatMap((a) => (a.id ? [a.id] : []));
  const result = await db.query('SELECT id FROM menu_addons WHERE menu_item_id=$1 AND id=ANY($2)', [
    itemId,
    retained,
  ]);
  if (result.rowCount !== retained.length) fail(400, 'Add-on IDs must be unique and belong to this item');
  await db.query('DELETE FROM menu_addons WHERE menu_item_id=$1 AND id<>ALL($2)', [itemId, retained]);
  if (addons.length)
    await db.query(
      `INSERT INTO menu_addons (id,menu_item_id,name,price_cents,ingredient_id,quantity_required)
    SELECT COALESCE(id,gen_random_uuid()),$1,name,price_cents,ingredient_id,quantity_required
    FROM jsonb_to_recordset($2) AS a(id uuid,name text,price_cents bigint,ingredient_id uuid,quantity_required float8)
    ON CONFLICT (id) DO UPDATE SET name=EXCLUDED.name,price_cents=EXCLUDED.price_cents,
      ingredient_id=EXCLUDED.ingredient_id,quantity_required=EXCLUDED.quantity_required`,
      [itemId, JSON.stringify(addons)],
    );
}

async function save(db: Client, body: Partial<z.infer<typeof dish>>, id?: string) {
  return transaction(db, async () => {
    await lockMenu(db);
    const fields = [
      body.category_id,
      body.name,
      body.description,
      body.dietary_tags,
      body.prep_time_minutes,
      body.is_veg,
      body.is_active,
    ];
    const result = id
      ? await db.query(
          `UPDATE menu_items SET category_id=COALESCE($1,category_id),
      name=COALESCE($2,name),description=COALESCE($3,description),dietary_tags=COALESCE($4,dietary_tags),
      prep_time_minutes=COALESCE($5,prep_time_minutes),is_veg=COALESCE($6,is_veg),
      is_active=COALESCE($7,is_active),updated_at=NOW() WHERE id=$8 RETURNING id`,
          [...fields, id],
        )
      : await db.query(
          `INSERT INTO menu_items (category_id,name,description,dietary_tags,prep_time_minutes,is_veg,is_active)
        VALUES ($1,$2,$3,$4,$5,$6,$7) RETURNING id`,
          fields,
        );
    if (!result.rowCount) fail(404, 'Menu item not found');
    const itemId = result.rows[0].id;
    if (body.variants) await replaceVariants(db, itemId, body.variants);
    if (body.add_ons) await replaceAddons(db, itemId, body.add_ons);
    if (body.variants || body.add_ons) await syncMenu(db, [itemId]);
    return (await items(db, true, itemId))[0];
  });
}

export function menu(app: App) {
  app.get('/api/v1/menu', async (c) => {
    const db = c.var.db;
    const {
      rows: [kitchen],
    } = await db.query(`SELECT kitchen_name AS name,is_accepting_orders,default_prep_minutes,
      packaging_fee_cents,delivery_fee_cents,tax_rate_bps FROM kitchen_settings WHERE id=1`);
    c.header('Cache-Control', 'public, max-age=10, s-maxage=15');
    return c.json({ kitchen, categories: await categories(db), items: await items(db, false) });
  });
  app.get('/api/v1/admin/menu', async (c) =>
    c.json({ categories: await categories(c.var.db), items: await items(c.var.db, true) }),
  );
  app.post('/api/v1/admin/categories', async (c) => {
    const { name, slug, sort_order } = await input(c, category);
    const {
      rows: [row],
    } = await c.var.db.query(
      `INSERT INTO menu_categories (name,slug,sort_order)
      VALUES ($1,$2,$3) RETURNING id,name,slug,sort_order`,
      [name, slug ?? name.toLowerCase().replaceAll(' ', '-'), sort_order],
    );
    return c.json(row, 201);
  });
  app.post('/api/v1/admin/menu', async (c) => c.json(await save(c.var.db, await input(c, createDish)), 201));
  app.patch('/api/v1/admin/menu/bulk', async (c) => {
    const price = z.int().min(0).max(100000000);
    const change = z.strictObject({ id: z.uuid(), name: name.max(150).optional(), price: price.optional(),
      aggregator: price.optional(), group: name.max(80).optional() });
    const { kind, changes } = await input(c, z.strictObject({
      kind: z.enum(['variant','addon']), changes: z.array(change).min(1).max(500)
    }));
    const variant = kind === 'variant';
    if (changes.some(x => (variant ? x.group !== undefined : x.aggregator !== undefined) || Object.keys(x).length < 2))
      fail(400, 'Invalid changes');
    const db = c.var.db;
    return transaction(db, async () => {
      await lockMenu(db);
      const target = variant ? 'menu_variants' : 'menu_addons';
      const fields = variant
        ? 'price_direct_cents=coalesce(x.price,t.price_direct_cents), price_aggregator_cents=coalesce(x.aggregator,t.price_aggregator_cents)'
        : 'price_cents=coalesce(x.price,t.price_cents), group_name=coalesce(x."group",t.group_name)';
      const result = await db.query(
        `UPDATE ${target} t SET name=coalesce(x.name,t.name), ${fields}
         FROM jsonb_to_recordset($1) AS x(id uuid,name text,price bigint,aggregator bigint,"group" text)
         WHERE t.id=x.id`, [JSON.stringify(changes)]);
      if (result.rowCount !== changes.length) fail(409,'Selection changed. Refresh and try again.');
      return c.json({updated:result.rowCount});
    });
  });
  app.patch('/api/v1/admin/menu/:id', async (c) => {
    const id = z.uuid().parse(c.req.param('id'));
    return c.json(await save(c.var.db, await input(c, dish.partial()), id));
  });
  app.post('/api/v1/admin/menu/:id/image', async (c) => {
    const id = z.uuid().parse(c.req.param('id'));
    const db = c.var.db;
    if (!(await db.query('SELECT id FROM menu_items WHERE id=$1', [id])).rowCount)
      fail(404, 'Menu item not found');
    const key = await upload(c, 'menu', id);
    await db.query('UPDATE menu_items SET image_r2_key=$1,updated_at=NOW() WHERE id=$2', [key, id]);
    return c.json((await items(db, true, id))[0]);
  });
}
