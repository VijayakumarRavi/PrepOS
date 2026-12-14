import { z } from 'zod';
import { type App, type Ctx, transaction, fail, input, upload } from './core.ts';

const lat = z.number().min(-90).max(90);
const lng = z.number().min(-180).max(180);
const text = z.string().trim().max(500);
const phone = z
  .string()
  .trim()
  .max(32)
  .refine(
    (value) => !value || (/^\+?[0-9 ()-]+$/.test(value) && /^\d{7,15}$/.test(value.replace(/\D/g, ''))),
    'Enter a phone number with 7 to 15 digits',
  );
const patch = z
  .object({
    full_name: text.min(1).max(120),
    phone,
    default_address: text,
    address_label: text,
    address_details: text,
    default_lat: lat.nullable(),
    default_lng: lng.nullable(),
    delivery_notes: text,
  })
  .partial();
const address = z.object({
  label: z.enum(['Home', 'Work', 'Other']).default('Home'),
  map_address: text.min(1),
  address_details: text.min(1),
  lat,
  lng,
  receiver_name: text.default(''),
  receiver_phone: text.default(''),
  is_default: z.boolean().default(false),
});

async function profile(c: Ctx) {
  const { db, user } = c.var;
  const {
    rows: [row],
  } = await db.query(
    `SELECT id,email,full_name,phone,default_address,address_label,address_details,default_lat,default_lng,delivery_notes,role,email_verified,created_at,'/api/v1/media/'||avatar_r2_key AS avatar_url FROM users WHERE id=$1`,
    [user.id],
  );
  return c.json({
    ...row,
    totp_enabled: user.totp_enabled,
    has_password: user.has_password,
    avatar_storage_backend: 'cloudflare_r2',
  });
}

async function changeAddress(c: Ctx, operation: () => Promise<Response>) {
  const { db, user } = c.var;
  return transaction(db, async () => {
    await db.query('SELECT id FROM users WHERE id=$1 FOR NO KEY UPDATE', [user.id]);
    const result = await operation();
    await db.query(
      `UPDATE users SET (default_address,address_label,address_details,default_lat,default_lng,updated_at)=
 (SELECT coalesce(a.map_address,''),coalesce(a.label,'Home'),coalesce(a.address_details,''),a.lat,a.lng,now()
 FROM (SELECT 1) seed LEFT JOIN customer_addresses a ON a.user_id=$1 AND a.is_default) WHERE id=$1`,
      [user.id],
    );
    return result;
  });
}

export function profiles(app: App) {
  app.get('/api/v1/admin/users', async (c) => {
    const { page, scope } = z
      .object({
        page: z.coerce.number().int().min(1).max(1000000).default(1),
        scope: z.enum(['customers', 'all']).default('customers'),
      })
      .parse(c.req.query());
    const { db } = c.var;
    const {
      rows: [counts],
    } = await db.query(
      "SELECT count(*)::int AS total, count(*) FILTER (WHERE role='customer')::int AS customers FROM users",
    );
    const { rows } = await db.query(
      `SELECT id,full_name,email,phone,role,is_active,email_verified,created_at FROM users
       WHERE $1::boolean OR role='customer' ORDER BY created_at DESC,id LIMIT 100 OFFSET $2`,
      [scope === 'all', (page - 1) * 100],
    );
    return c.json({ ...counts, users: rows });
  });
  app.patch('/api/v1/admin/users/:id/phone', async (c) => {
    const id = z.uuid().parse(c.req.param('id'));
    const body = await input(c, z.strictObject({ phone }));
    const { rows } = await c.var.db.query(
      "UPDATE users SET phone=$1,updated_at=now() WHERE id=$2 AND role='customer' RETURNING phone",
      [body.phone, id],
    );
    if (!rows.length) fail(404, 'Customer not found');
    return c.json(rows[0]);
  });
  app.get('/api/v1/profile', profile);
  app.patch('/api/v1/profile', async (c) => {
    const body = await input(c, patch);
    const { db, user } = c.var;
    return transaction(db, async () => {
      const {
        rows: [p],
      } = await db.query(
        `UPDATE users SET full_name=coalesce($2,full_name), phone=coalesce($3,phone),
 default_address=coalesce($4,default_address),address_label=coalesce($5,address_label),address_details=coalesce($6,address_details),
 default_lat=coalesce($7,default_lat),default_lng=coalesce($8,default_lng),delivery_notes=coalesce($9,delivery_notes),updated_at=now()
 WHERE id=$1 RETURNING default_address`,
        [
          user.id,
          body.full_name,
          body.phone,
          body.default_address,
          body.address_label,
          body.address_details,
          body.default_lat,
          body.default_lng,
          body.delivery_notes,
        ],
      );
      if (Object.keys(body).some((key) => key.startsWith('default_') || key.startsWith('address_'))) {
        if (p.default_address)
          await db.query(
            `INSERT INTO customer_addresses(user_id,label,map_address,address_details,lat,lng,receiver_name,receiver_phone,is_default)
 SELECT id,address_label,default_address,address_details,default_lat,default_lng,full_name,phone,true FROM users WHERE id=$1
 ON CONFLICT(user_id) WHERE is_default DO UPDATE SET label=excluded.label,map_address=excluded.map_address,address_details=excluded.address_details,lat=excluded.lat,lng=excluded.lng`,
            [user.id],
          );
        else if (
          (await db.query('SELECT id FROM customer_addresses WHERE user_id=$1 LIMIT 1', [user.id])).rowCount
        )
          fail(400, 'Remove the address from your address book');
      }
      return profile(c);
    });
  });
  app.post('/api/v1/profile/avatar', async (c) => {
    const key = await upload(c, 'avatars', c.var.user.id);
    await c.var.db.query('UPDATE users SET avatar_r2_key=$1,updated_at=now() WHERE id=$2', [
      key,
      c.var.user.id,
    ]);
    return profile(c);
  });
  const path = '/api/v1/profile/addresses';
  app.get(path, async (c) =>
    c.json({
      addresses: (
        await c.var.db.query(
          'SELECT * FROM customer_addresses WHERE user_id=$1 ORDER BY is_default DESC,created_at DESC',
          [c.var.user.id],
        )
      ).rows,
    }),
  );
  app.post(path, async (c) => {
    const a = await input(c, address);
    return changeAddress(c, async () => {
      const { db, user } = c.var;
      if (a.is_default)
        await db.query('UPDATE customer_addresses SET is_default=false WHERE user_id=$1 AND is_default', [
          user.id,
        ]);
      const result = await db.query(
        `INSERT INTO customer_addresses(user_id,label,map_address,address_details,lat,lng,receiver_name,receiver_phone,is_default)
 VALUES($1,$2,$3,$4,$5,$6,$7,$8,NOT EXISTS(SELECT FROM customer_addresses WHERE user_id=$1 AND is_default)) RETURNING *`,
        [user.id, a.label, a.map_address, a.address_details, a.lat, a.lng, a.receiver_name, a.receiver_phone],
      );
      return c.json(result.rows[0], 201);
    });
  });
  app.patch('/api/v1/profile/addresses/:id/default', (c) =>
    changeAddress(c, async () => {
      const { db, user } = c.var;
      await db.query('UPDATE customer_addresses SET is_default=false WHERE user_id=$1 AND is_default', [
        user.id,
      ]);
      const result = await db.query(
        'UPDATE customer_addresses SET is_default=true WHERE user_id=$1 AND id=$2 RETURNING *',
        [user.id, z.uuid().parse(c.req.param('id'))],
      );
      if (!result.rowCount) fail(404, 'Address not found');
      return c.json(result.rows[0]);
    }),
  );
  app.delete('/api/v1/profile/addresses/:id', (c) =>
    changeAddress(c, async () => {
      const { db, user } = c.var;
      const result = await db.query(
        'DELETE FROM customer_addresses WHERE user_id=$1 AND id=$2 RETURNING is_default',
        [user.id, z.uuid().parse(c.req.param('id'))],
      );
      if (!result.rowCount) fail(404, 'Address not found');
      if (result.rows[0].is_default)
        await db.query(
          'UPDATE customer_addresses SET is_default=true WHERE id=(SELECT id FROM customer_addresses WHERE user_id=$1 ORDER BY created_at DESC,id DESC LIMIT 1)',
          [user.id],
        );
      return c.json({ message: 'Address removed' });
    }),
  );
}
