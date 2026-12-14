import type { Client } from 'pg';
import { z } from 'zod';
import { type App, transaction, fail, input } from './core.ts';

const ingredient = z.object({
  name: z.string().trim().min(1),
  category: z.string().trim(),
  item_type: z.enum(['ingredient', 'packaging']),
  purchase_unit: z.string().trim().min(1),
  storage_unit: z.string().trim().min(1),
  purchase_cost_cents: z.int().nonnegative(),
  purchase_to_storage_ratio: z.number().positive(),
  current_stock: z.number().nonnegative(),
  low_stock_threshold: z.number().nonnegative(),
  is_available: z.boolean(),
});
const createIngredient = ingredient.extend({
  item_type: ingredient.shape.item_type.default('ingredient'),
  is_available: z.boolean().default(true),
});
const stockChange = z.object({
  transaction_type: z.enum(['purchase', 'wastage', 'adjustment']),
  delta: z.number(),
  notes: z.string().trim().default(''),
});

type Ingredient = z.infer<typeof ingredient> & { track_stock: boolean; id: string; storage_cost_per_unit_cents: number };

// Hold this transaction lock across stock, cost and availability changes, including checkout.
export async function lockMenu(db: Client) {
  await db.query("SELECT pg_advisory_xact_lock(hashtextextended('prepos.menu_inventory', 0))");
}

export async function syncIngredients(db: Client, ids: string[]) {
  if (!ids.length) return;
  const affected = await db.query<{ menu_item_id: string }>(
    `SELECT v.menu_item_id
    FROM variant_recipes r
    JOIN menu_variants v ON v.id = r.variant_id
    WHERE r.ingredient_id = ANY($1)
    UNION
    SELECT menu_item_id FROM menu_addons WHERE ingredient_id = ANY($1)`,
    [ids],
  );
  await syncMenu(
    db,
    affected.rows.map((row) => row.menu_item_id),
  );
}

export async function syncMenu(db: Client, ids: string[]) {
  if (!ids.length) return;
  await db.query(
    `WITH addon_state AS (
        SELECT a.id,
               COALESCE(ROUND((a.quantity_required * i.storage_cost_per_unit_cents)::numeric)::bigint, 0) AS cogs,
               COALESCE(i.is_available AND (NOT i.track_stock OR i.current_stock + 1e-6 >= a.quantity_required),
                        a.ingredient_id IS NULL) AS available
        FROM menu_addons a
        LEFT JOIN ingredients i ON i.id = a.ingredient_id
        WHERE a.menu_item_id = ANY($1)
    )
    UPDATE menu_addons a
    SET calculated_cogs_cents = s.cogs, is_available = s.available
    FROM addon_state s
    WHERE a.id = s.id
      AND (a.calculated_cogs_cents, a.is_available) IS DISTINCT FROM (s.cogs, s.available)`,
    [ids],
  );
  await db.query(
    `WITH recipe_state AS (
        SELECT v.id, v.menu_item_id,
               COALESCE(ROUND(SUM(r.quantity_required * i.storage_cost_per_unit_cents)::numeric)::bigint, 0) AS cogs,
               MIN(i.name) FILTER (
                   WHERE r.is_essential
                     AND (NOT i.is_available OR (i.track_stock AND i.current_stock + 1e-6 < r.quantity_required))
               ) AS missing_ingredient
        FROM menu_variants v
        LEFT JOIN variant_recipes r ON r.variant_id = v.id
        LEFT JOIN ingredients i ON i.id = r.ingredient_id
        WHERE v.menu_item_id = ANY($1)
        GROUP BY v.id, v.menu_item_id
    ),
    updated_variants AS (
        UPDATE menu_variants v SET calculated_cogs_cents = r.cogs
        FROM recipe_state r
        WHERE v.id = r.id AND v.calculated_cogs_cents IS DISTINCT FROM r.cogs
    ),
    item_state AS (
        SELECT menu_item_id, BOOL_OR(missing_ingredient IS NULL) AS available,
               CASE WHEN BOOL_AND(missing_ingredient IS NOT NULL)
                    THEN 'Out of stock: ' || MIN(missing_ingredient)
               END AS unavailable_reason
        FROM recipe_state
        GROUP BY menu_item_id
    )
    UPDATE menu_items m
    SET is_available = s.available, unavailable_reason = s.unavailable_reason, updated_at = NOW()
    FROM item_state s
    WHERE m.id = s.menu_item_id
      AND (m.is_available, m.unavailable_reason) IS DISTINCT FROM (s.available, s.unavailable_reason)`,
    [ids],
  );
}

async function getForUpdate(db: Client, id: string) {
  const { rows } = await db.query<Ingredient>('SELECT * FROM ingredients WHERE id = $1 FOR UPDATE', [id]);
  return rows[0] ?? fail(404, 'Ingredient not found');
}

async function record(
  db: Client,
  actor: string,
  item: Ingredient,
  type: string,
  delta: number,
  notes: string,
) {
  await db.query(
    `INSERT INTO inventory_transactions
    (ingredient_id, actor_user_id, transaction_type, quantity_delta, unit, cost_impact_cents, notes)
    VALUES ($1, $2, $3, $4, $5, ROUND(($4::float8 * $6::float8)::numeric)::bigint, $7)`,
    [item.id, actor, type, delta, item.storage_unit, item.storage_cost_per_unit_cents, notes],
  );
}

function values(i: z.infer<typeof ingredient>) {
  const unitCost = i.purchase_cost_cents / i.purchase_to_storage_ratio;
  if (!Number.isFinite(unitCost)) fail(400, 'Invalid unit cost');
  return [
    i.name,
    i.category,
    i.item_type,
    i.purchase_unit,
    i.storage_unit,
    i.purchase_cost_cents,
    i.purchase_to_storage_ratio,
    unitCost,
    i.current_stock,
    i.low_stock_threshold,
    i.is_available,
  ];
}

export function inventory(app: App) {
  app.get('/api/v1/inventory', async (c) => {
    const { rows: ingredients } = await c.var.db.query<Ingredient>(
      'SELECT * FROM ingredients ORDER BY category, name',
    );
    const low_stock = ingredients
      .filter((i) => !i.is_available || (i.track_stock && i.current_stock <= i.low_stock_threshold))
      .sort((a, b) => a.current_stock - b.current_stock);
    return c.json({ ingredients, low_stock });
  });

  app.get('/api/v1/inventory/transactions', async (c) => {
    const id = z
      .uuid()
      .optional()
      .parse(c.req.query('ingredient_id') || undefined);
    const limit = z.coerce
      .number()
      .int()
      .parse(c.req.query('limit') || 80);
    const { rows: transactions } = await c.var.db.query(
      `SELECT t.id, t.ingredient_id, i.name AS ingredient_name,
      t.transaction_type, t.quantity_delta, t.unit, t.cost_impact_cents, t.notes, t.created_at
      FROM inventory_transactions t JOIN ingredients i ON i.id=t.ingredient_id
      WHERE ($1::uuid IS NULL OR t.ingredient_id=$1) ORDER BY t.created_at DESC LIMIT $2`,
      [id, Math.max(1, Math.min(limit, 200))],
    );
    return c.json({ transactions });
  });

  app.post('/api/v1/inventory', async (c) => {
    const body = await input(c, createIngredient);
    const { db, user } = c.var;
    const item = await transaction(db, async () => {
      const {
        rows: [created],
      } = await db.query<Ingredient>(
        `INSERT INTO ingredients
        (name, category, item_type, purchase_unit, storage_unit, purchase_cost_cents, purchase_to_storage_ratio,
         storage_cost_per_unit_cents, current_stock, low_stock_threshold, is_available)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) RETURNING *`,
        values(body),
      );
      if (created.current_stock > 0)
        await record(db, user.id, created, 'purchase', created.current_stock, 'Initial stock setup');
      return created;
    });
    return c.json(item, 201);
  });

  app.patch('/api/v1/inventory/:id', async (c) => {
    const id = z.uuid().parse(c.req.param('id'));
    const body = await input(c, ingredient.partial());
    const { db, user } = c.var;
    return c.json(
      await transaction(db, async () => {
        await lockMenu(db);
        const current = await getForUpdate(db, id);
        const {
          rows: [updated],
        } = await db.query<Ingredient>(
          `UPDATE ingredients SET
        name=$1, category=$2, item_type=$3, purchase_unit=$4, storage_unit=$5,
        purchase_cost_cents=$6, purchase_to_storage_ratio=$7, storage_cost_per_unit_cents=$8,
        track_stock=track_stock OR $9::float8>0, current_stock=$9, low_stock_threshold=$10, is_available=$11, updated_at=NOW()
        WHERE id=$12 RETURNING *`,
          [...values({ ...current, ...body }), id],
        );
        const delta = updated.current_stock - current.current_stock;
        if (delta !== 0) await record(db, user.id, updated, 'adjustment', delta, 'Inventory edited');
        await syncIngredients(db, [id]);
        return updated;
      }),
    );
  });

  app.post('/api/v1/inventory/:id/adjust', async (c) => {
    const id = z.uuid().parse(c.req.param('id'));
    const { delta, transaction_type, notes } = await input(c, stockChange);
    const { db, user } = c.var;
    return c.json(
      await transaction(db, async () => {
        await lockMenu(db);
        const current = await getForUpdate(db, id);
        const change = transaction_type === 'wastage' ? -Math.abs(delta) : delta;
        const stock = Math.max(0, current.current_stock + change);
        if (!Number.isFinite(stock)) fail(400, 'Invalid stock level');
        const {
          rows: [updated],
        } = await db.query<Ingredient>(
          `UPDATE ingredients SET
        track_stock=track_stock OR $1::float8>0, current_stock=$1, updated_at=NOW() WHERE id=$2 RETURNING *`,
          [stock, id],
        );
        await record(db, user.id, updated, transaction_type, stock - current.current_stock, notes);
        await syncIngredients(db, [id]);
        return updated;
      }),
    );
  });
}
