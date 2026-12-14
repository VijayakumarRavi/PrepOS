import { z } from 'zod';
import { type App, input } from './core.ts';

const expense = z.object({
  expense_date: z.iso.date(),
  category: z.string().trim(),
  title: z.string().trim().min(1),
  amount_cents: z.int().nonnegative(),
  vendor: z.string().trim().default(''),
  notes: z.string().trim().default(''),
});

// Use the same snapshot and kitchen-local reporting window for every subtotal.
const report = `
WITH dates AS (
  SELECT (NOW() AT TIME ZONE $1::text)::date AS today
), period AS (
  SELECT today, today - $2::int AS first_day FROM dates
), sales AS (
  SELECT id,channel,status,subtotal_cents-discount_cents AS food_sales,total_cents,net_payout_cents,total_cogs_cents,net_profit_cents,
         (created_at AT TIME ZONE $1::text)::date AS day
  FROM orders,period
  WHERE created_at >= (first_day::timestamp AT TIME ZONE $1::text) AND created_at < NOW()
), filled AS (
  SELECT * FROM sales WHERE status <> 'cancelled'
), totals AS (
  SELECT count(*) AS total_orders,
         round(100.0 * sum(total_cogs_cents) / nullif(sum(food_sales),0),1)::float8 AS cogs_pct,
         coalesce(sum(food_sales),0)::bigint AS food_sales_cents,
         ARRAY(SELECT jsonb_build_object('category',category,'amount',sum(amount_cents),'bills',count(*))
           FROM expenses,period WHERE expense_date BETWEEN first_day AND today GROUP BY category ORDER BY category) AS expense_groups,
         count(*) FILTER (WHERE status IN ('pending','accepted','preparing','ready','out_for_delivery')) AS active_orders,
         (SELECT count(*) FROM sales WHERE status='cancelled') AS cancelled_orders,
         coalesce(sum(total_cents),0)::bigint AS gross_sales_cents,
         coalesce(sum(net_payout_cents),0)::bigint AS net_payout_cents,
         coalesce(sum(total_cogs_cents),0)::bigint AS total_cogs_cents,
         (SELECT coalesce(sum(amount_cents),0)::bigint FROM expenses,period WHERE expense_date BETWEEN first_day AND today) AS total_expenses_cents
  FROM filled
), channels AS (
  SELECT channel,count(*) AS orders_count,sum(total_cents) AS gross_sales_cents,
         sum(net_payout_cents) AS net_payout_cents,sum(total_cogs_cents) AS cogs_cents,
         sum(net_profit_cents) AS net_profit_cents
  FROM filled GROUP BY channel
), daily AS (
  SELECT day AS date,count(*) AS orders_count,sum(total_cents) AS revenue_cents,
         sum(total_cogs_cents) AS cogs_cents,sum(net_profit_cents) AS profit_cents
  FROM filled GROUP BY day
), dishes AS (
  SELECT i.item_name,sum(i.quantity) AS quantity_sold,sum(i.line_total_cents) AS revenue_cents,
         sum(i.line_cogs_cents) AS cogs_cents,sum(i.line_total_cents-i.line_cogs_cents) AS profit_cents
  FROM order_items i JOIN filled f ON f.id=i.order_id GROUP BY i.item_name
  ORDER BY quantity_sold DESC,revenue_cents DESC,i.item_name LIMIT 10
)
SELECT totals.*,
       net_payout_cents-total_cogs_cents AS gross_profit_cents,
       net_payout_cents-total_cogs_cents-total_expenses_cents AS true_net_profit_cents,
       CASE WHEN net_payout_cents>0 THEN
         round(100.0*(net_payout_cents-total_cogs_cents-total_expenses_cents)/net_payout_cents,1)::float8
       ELSE 0 END AS net_margin_pct,
       coalesce(gross_sales_cents/nullif(total_orders,0),0) AS average_order_value_cents,
       ARRAY(SELECT to_jsonb(channels) FROM channels ORDER BY gross_sales_cents DESC,channel) AS by_channel,
       ARRAY(SELECT to_jsonb(daily) FROM daily ORDER BY date) AS daily_series,
       ARRAY(SELECT to_jsonb(dishes) FROM dishes ORDER BY quantity_sold DESC,revenue_cents DESC,item_name) AS top_dishes
FROM totals`;

const fields = 'id, expense_date::text, category, title, amount_cents, vendor, notes, created_at';

export function analytics(app: App) {
  app.get('/api/v1/admin/analytics', async (c) => {
    const days = z.coerce
      .number()
      .int()
      .parse(c.req.query('days') || 30);
    const offset = Math.max(1, Math.min(days, 365)) - 1;
    const {
      rows: [row],
    } = await c.var.db.query(report, [c.env.KITCHEN_TIME_ZONE || 'Asia/Kolkata', offset]);
    return c.json(row);
  });

  app.get('/api/v1/admin/expenses', async (c) => {
    const { rows: expenses } = await c.var.db.query(
      `SELECT ${fields} FROM expenses ORDER BY expense_date DESC,created_at DESC LIMIT 100`,
    );
    return c.json({ expenses });
  });

  app.post('/api/v1/admin/expenses', async (c) => {
    const data = await input(c, expense);
    const {
      rows: [row],
    } = await c.var.db.query(
      `INSERT INTO expenses (expense_date,category,title,amount_cents,vendor,notes)
      VALUES ($1,$2,$3,$4,$5,$6) RETURNING ${fields}`,
      [data.expense_date, data.category, data.title, data.amount_cents, data.vendor, data.notes],
    );
    return c.json(row, 201);
  });
}
