import assert from 'node:assert/strict';
import { after, test } from 'node:test';
import type {
  Ingredient,
  InventoryTransaction,
  Expense,
  SalesAnalyticsReport,
  MenuItem,
  MenuCategory,
} from '../../frontend/src/lib/types.ts';
import { db, request } from './helper.ts';

after(async () => {
  await db.end();
});

const suffix = crypto.randomUUID();
const adminMenu = '/api/v1/admin/menu';
const inventory = '/api/v1/inventory';
const expenses = '/api/v1/admin/expenses';
const report = '/api/v1/admin/analytics?days=1';

test('only kitchen staff manage stock, only administrators manage dishes and finances', async () => {
  assert.equal((await request(inventory, 'public')).status, 401);
  assert.equal((await request(inventory, 'customer')).status, 403);
  for (const path of [adminMenu, expenses, report]) {
    assert.equal((await request(path, 'kitchen_staff')).status, 403);
  }
  assert.equal((await request(inventory + '/transactions?ingredient_id=bad', 'admin')).status, 400);
});

test('recipe prices, availability and ledger stay consistent through stock changes and rejected edits', async () => {
  const stock = {
    name: 'Rice ' + suffix,
    category: 'Grain',
    purchase_unit: 'kg',
    storage_unit: 'g',
    purchase_cost_cents: 5000,
    purchase_to_storage_ratio: 1000,
    current_stock: 100,
    low_stock_threshold: 30,
  };
  const created = await request(inventory, 'kitchen_staff', 'POST', stock);
  assert.equal(created.status, 201);
  const ingredient = await created.json<Ingredient>();
  assert.equal(ingredient.storage_cost_per_unit_cents, 5);
  const category = await (
    await request('/api/v1/admin/categories', 'admin', 'POST', { name: 'Lunch ' + suffix })
  ).json<MenuCategory>();
  const variant = {
    name: 'Regular',
    price_direct_cents: 8000,
    price_aggregator_cents: 10000,
    recipe: [{ ingredient_id: ingredient.id, quantity_required: 80 }],
  };
  const dish = {
    name: 'Lemon rice',
    category_id: category.id,
    variants: [variant],
    add_ons: [{ name: 'Extra rice', price_cents: 500, ingredient_id: ingredient.id, quantity_required: 20 }],
  };
  const response = await request(adminMenu, 'admin', 'POST', dish);
  assert.equal(response.status, 201);
  const createdDish = await response.json<MenuItem>();
  assert.equal(createdDish.variants[0].calculated_cogs_cents, 400);
  assert.equal(createdDish.add_ons[0].calculated_cogs_cents, 100);
  const dishPath = adminMenu + '/' + createdDish.id;
  async function findDish(admin = false) {
    const data = await (
      await request(admin ? adminMenu : '/api/v1/menu', admin ? 'admin' : 'public')
    ).json<{ items: MenuItem[] }>();
    return data.items.find((item: { id: string }) => item.id === createdDish.id);
  }
  async function readDish(admin = false) {
    const item = await findDish(admin);
    assert.ok(item);
    return item;
  }
  const publicDish = await readDish();
  assert.equal(publicDish.is_available, true);
  assert.equal('calculated_cogs_cents' in publicDish.variants[0], false);
  assert.equal('recipe' in publicDish.variants[0], false);
  assert.equal('calculated_cogs_cents' in publicDish.add_ons[0], false);
  const rejected = await request(dishPath, 'admin', 'PATCH', {
    name: 'Wrong',
    variants: [{ ...variant, id: crypto.randomUUID() }],
  });
  assert.equal(rejected.status, 400);
  assert.equal((await readDish()).name, dish.name);
  const itemPath = inventory + '/' + ingredient.id;
  const adjust = (transaction_type: string, delta: number) =>
    request(itemPath + '/adjust', 'kitchen_staff', 'POST', { transaction_type, delta });
  assert.equal((await adjust('wastage', 150)).status, 200);
  const empty = await readDish();
  assert.equal(empty.is_available, false);
  assert.equal(empty.add_ons[0].is_available, false);
  const history = await (
    await request(inventory + '/transactions?ingredient_id=' + ingredient.id, 'kitchen_staff')
  ).json<{ transactions: InventoryTransaction[] }>();
  assert.equal(history.transactions[0].quantity_delta, -100);
  assert.equal(history.transactions[0].cost_impact_cents, -500);
  const stocks = await (await request(inventory, 'kitchen_staff')).json<{ low_stock: Ingredient[] }>();
  assert.ok(stocks.low_stock.some((row: { id: string }) => row.id === ingredient.id));
  await Promise.all([adjust('purchase', 50), adjust('purchase', 30)]);
  assert.equal((await readDish()).is_available, true);
  assert.equal((await request(itemPath, 'admin', 'PATCH', { purchase_cost_cents: 10000 })).status, 200);
  const updated = await readDish(true);
  assert.equal(updated.variants[0].calculated_cogs_cents, 800);
  assert.equal(updated.variants[0].recipe?.[0].current_stock, 80);
  const edited = await (
    await request(dishPath, 'admin', 'PATCH', {
      variants: updated.variants,
      add_ons: updated.add_ons,
      is_active: false,
    })
  ).json<MenuItem>();
  assert.equal(edited.variants[0].id, createdDish.variants[0].id);
  assert.equal(edited.add_ons[0].id, createdDish.add_ons[0].id);
  assert.equal(await findDish(), undefined);
});

test('analytics count cancelled orders separately and apply expenses in kitchen time', async () => {
  const before = await (await request(report, 'admin')).json<SalesAnalyticsReport>();
  const {
    rows: [{ today }],
  } = await db.query("SELECT (now() AT TIME ZONE 'Asia/Kolkata')::date::text AS today");
  const expense = { title: 'Packing', category: 'Supplies', expense_date: today, amount_cents: 800 };
  assert.equal((await request(expenses, 'admin', 'POST', { ...expense, amount_cents: -1 })).status, 400);
  const add = await request(expenses, 'admin', 'POST', expense);
  assert.equal(add.status, 201);
  const record = await add.json<Expense>();
  assert.equal(record.expense_date, today);
  assert.ok(
    (await (await request(expenses, 'admin')).json<{ expenses: Expense[] }>()).expenses.some(
      (e: { id: string }) => e.id === record.id,
    ),
  );
  await db.query(
    `INSERT INTO orders(order_number,customer_name,status,subtotal_cents,total_cents,net_payout_cents,total_cogs_cents,net_profit_cents)
    VALUES ($1,'Test','delivered',5000,5000,4200,1700,2500), ($2,'Test','cancelled',6000,6000,6000,2000,4000)`,
    [suffix, 'cancelled-' + suffix],
  );
  const result = await request(report, 'admin');
  assert.equal(result.status, 200);
  const after = await result.json<SalesAnalyticsReport>();
  assert.equal(after.total_orders - before.total_orders, 1);
  assert.equal(after.cancelled_orders - before.cancelled_orders, 1);
  assert.equal(after.gross_sales_cents - before.gross_sales_cents, 5000);
  assert.equal(after.true_net_profit_cents - before.true_net_profit_cents, 1700);
  assert.equal(after.daily_series.at(-1)?.date, today);
  assert.equal(after.expense_groups.find(g => g.category === 'Supplies')?.amount,800);
  assert.equal(after.cogs_pct,34);
  await db.query('DELETE FROM orders WHERE order_number IN ($1,$2)', [suffix, 'cancelled-' + suffix]);
  await db.query('DELETE FROM expenses WHERE id=$1', [record.id]);
});

test('Balanced Bites catalogue retains workbook variants, photos and modifier assignments', async () => {
  const data = await (await request('/api/v1/menu', 'public')).json<{ items: MenuItem[] }>();
  const dishes = data.items.filter((d) => d.image_url?.startsWith('/dishes/'));
  assert.equal(dishes.length, 33);
  assert.equal(new Set(dishes.map((d) => d.image_url)).size, 33);
  assert.equal(dishes.flatMap((d) => d.variants).length, 53);
  assert.ok(dishes.every((d) => d.variants.filter((v) => v.is_default).length === 1));
  for (const [group, prices] of [
    ['Boosters', [4900, 8900]],
    ['Protein Power-Up', [3900, 6900, 7900]],
  ] as const) {
    const sets = dishes
      .map((d) => d.add_ons.filter((a) => a.group_name === group))
      .filter((list) => list.length);
    assert.equal(sets.length, 11);
    for (const list of sets)
      assert.deepEqual(
        list.map((a) => a.price_cents),
        prices,
      );
  }
  assert.deepEqual(
    dishes
      .filter((d) => d.add_ons.length === 5)
      .map((d) => d.name)
      .sort(),
    ['Oats Banana Smoothie', 'Sunrise Protein Platter'],
  );
  assert.equal(
    dishes.find((d) => d.name === 'Oats Banana Smoothie')?.variants.find((v) => v.name === 'Oats Milk')
      ?.price_direct_cents,
    13900,
  );
});

test('all retail recipes have costs and nutrients, and bulk updates are atomic and admin-only', async () => {
  const path = '/api/v1/admin/menu/bulk';
  const {items} = await (await request(adminMenu,'admin')).json<{items:MenuItem[]}>();
  const recipes = items.filter(d => d.image_url?.startsWith('/dishes/'));
  const variants = recipes.flatMap(d=>d.variants);
  const addons = recipes.flatMap(d=>d.add_ons);
  for (const v of [...variants,...addons]) {
    assert.ok(v.nutrition && v.nutrition.length===4 && v.nutrition[0]>0);
    assert.ok(Number(v.calculated_cogs_cents)>0);
  }
  for(const kind of ['variant','addon']){
    const options = (kind==='variant'?variants:addons).slice(0,2);
    const changes=options.map(x=>({id:x.id, price:12345}));
    const body={kind,changes};
    assert.equal((await request(path,'kitchen_staff','PATCH',body)).status,403);
    assert.equal((await request(path,'admin','PATCH',{kind,changes:[changes[0],{id:crypto.randomUUID(),price:1}]})).status,409);
    const table=kind==='variant'?'menu_variants':'menu_addons';
    const field=kind==='variant'?'price_direct_cents':'price_cents';
    const read=async()=> (await db.query('SELECT '+field+' AS price FROM '+table+' WHERE id=ANY($1::uuid[])',[changes.map(x=>x.id)])).rows.map(r=>Number(r.price));
    assert.ok(!(await read()).includes(12345));
    assert.equal((await request(path,'admin','PATCH',body)).status,200);
    assert.deepEqual(await read(),[12345,12345]);
  }
});
