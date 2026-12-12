import { z } from 'zod';
import { type App, type Ctx, transaction, fail, input, upload } from './core.ts';

const banned = [
  'porn',
  'porno',
  'pornography',
  'xxx',
  'nsfw',
  'nude',
  'nudes',
  'naked',
  'hentai',
  'onlyfans',
  'sex',
  'sexy',
  'boobs',
  'tits',
  'pussy',
  'cock',
  'dick',
  'penis',
  'vagina',
  'blowjob',
  'handjob',
  'anal',
  'cumshot',
  'fetish',
  'escort',
  'camgirl',
  'stripper',
  'fuck',
  'fucking',
  'motherfucker',
  'bitch',
  'whore',
  'slut',
  'cunt',
  'bastard',
  'asshole',
  'shithead',
];
export function moderation(text: string) {
  if (/https?:\/\/|t\.me\/|bit\.ly\/|tinyurl\.com\//i.test(text))
    return 'External links are held for moderation';
  const normalized = text
    .toLowerCase()
    .replace(/0/g, 'o')
    .replace(/[1!|]/g, 'i')
    .replace(/3/g, 'e')
    .replace(/[4@]/g, 'a')
    .replace(/[5$]/g, 's')
    .replace(/7/g, 't')
    .replace(/[_.-]/g, ' ')
    .replace(/[^a-z\s*]/g, '');
  const words = normalized.split(/[\s*]+/);
  const compact = words.join('');
  const masks = normalized.split(/\s+/).filter((w) => w.includes('*') && w.replaceAll('*', '').length >= 2);
  if (
    banned.some(
      (word) =>
        words.includes(word) ||
        (word.length >= 4 && compact.includes(word)) ||
        masks.some(
          (mask) => mask.length === word.length && [...mask].every((ch, i) => ch === '*' || ch === word[i]),
        ),
    )
  )
    return 'Held for language review';
  return null;
}
const select = `
    SELECT r.id, r.user_id, u.full_name AS author_name, '/api/v1/media/'||u.avatar_r2_key AS author_avatar_url,
           r.order_id, o.order_number AS order_number, r.menu_item_id, m.name AS dish_name,
           COALESCE(o.customer_id = r.user_id AND o.status = 'delivered', FALSE)
               AND (r.menu_item_id IS NULL OR EXISTS (
                   SELECT 1 FROM order_items oi
                   WHERE oi.order_id = o.id AND oi.menu_item_id = r.menu_item_id
               )) AS verified_purchase,
           r.rating, r.title, r.comment, ARRAY(SELECT '/api/v1/media/'||key FROM jsonb_array_elements_text(r.image_r2_keys) AS key) AS image_urls,
           r.moderation_status, r.moderation_reason, r.report_count, r.is_featured,
           r.owner_reply, r.owner_replied_at, r.created_at
    FROM reviews r
    JOIN users u ON u.id = r.user_id
    LEFT JOIN orders o ON o.id = r.order_id
    LEFT JOIN menu_items m ON m.id = r.menu_item_id
`;
async function review(c: Ctx, id: string, status: 200 | 201 = 200) {
  const { rows } = await c.var.db.query(select + ' WHERE r.id=$1', [id]);
  if (!rows.length) fail(404, 'Review not found');
  return c.json(rows[0], status);
}
export function reviews(app: App) {
  app.get('/api/v1/reviews', async (c) => {
    const filter = z
      .uuid()
      .optional()
      .parse(c.req.query('menu_item_id') || undefined);
    const { rows } = await c.var.db.query(
      select +
        " WHERE r.moderation_status='approved' AND ($1::uuid IS NULL OR r.menu_item_id=$1) ORDER BY r.is_featured DESC,r.created_at DESC LIMIT 50",
      [filter],
    );
    const stats = await c.var.db.query(
      "SELECT count(*) total_reviews, coalesce(round(avg(rating),1),0)::float8 average_rating FROM reviews WHERE moderation_status='approved'",
    );
    return c.json({ ...stats.rows[0], reviews: rows });
  });
  app.post('/api/v1/reviews', async (c) => {
    const a = await input(
      c,
      z.object({
        order_id: z.uuid().nullish(),
        menu_item_id: z.uuid().nullish(),
        rating: z.int().min(1).max(5),
        title: z.string().trim().max(160).default(''),
        comment: z.string().trim().min(4).max(1200),
      }),
    );
    const reason = moderation(a.title + ' ' + a.comment);
    const { rows } = await c.var.db.query(
      `INSERT INTO reviews(user_id,order_id,menu_item_id,rating,title,comment,moderation_status,moderation_reason)
 SELECT $1,$2,$3,$4,$5,$6,$7,$8 WHERE $2::uuid IS NULL OR EXISTS(SELECT FROM orders o WHERE o.id=$2 AND o.customer_id=$1 AND o.status='delivered' AND ($3::uuid IS NULL OR EXISTS(SELECT FROM order_items WHERE order_id=o.id AND menu_item_id=$3))) RETURNING id`,
      [
        c.var.user.id,
        a.order_id,
        a.menu_item_id,
        a.rating,
        a.title,
        a.comment,
        reason ? 'flagged_nsfw' : 'approved',
        reason,
      ],
    );
    if (!rows.length) fail(403, 'Select a delivered order that belongs to you');
    return review(c, rows[0].id, 201);
  });
  app.post('/api/v1/reviews/:id/images', async (c) => {
    const id = z.uuid().parse(c.req.param('id'));
    return transaction(c.var.db, async () => {
      const { rows } = await c.var.db.query(
        'SELECT jsonb_array_length(image_r2_keys) AS count FROM reviews WHERE id=$1 AND user_id=$2 FOR UPDATE',
        [id, c.var.user.id],
      );
      if (!rows.length) fail(404, 'Review not found');
      if (rows[0].count >= 3) fail(400, 'Up to three images per review');
      const key = await upload(c, 'reviews', id);
      await c.var.db.query(
        'UPDATE reviews SET image_r2_keys=image_r2_keys||jsonb_build_array($2::text),updated_at=now() WHERE id=$1',
        [id, key],
      );
      return review(c, id);
    });
  });
  app.post('/api/v1/reviews/:id/report', async (c) => {
    const body = await input(c, z.object({ reason: z.string().trim().max(500).default('nsfw_or_abuse') }));
    await c.var.db.query(
      `WITH reported AS (INSERT INTO review_reports(review_id,reporter_user_id,reason) VALUES($1,$2,$3) ON CONFLICT DO NOTHING RETURNING review_id)
 UPDATE reviews SET report_count=report_count+1,moderation_status=CASE WHEN report_count>=1 THEN 'flagged_nsfw' ELSE moderation_status END,
 moderation_reason=CASE WHEN report_count>=1 THEN coalesce(moderation_reason,'Flagged by customers') ELSE moderation_reason END,updated_at=now() WHERE id IN (SELECT review_id FROM reported)`,
      [z.uuid().parse(c.req.param('id')), c.var.user.id, body.reason],
    );
    return c.json({ message: 'Review reported for moderation' });
  });
  app.get('/api/v1/admin/reviews', async (c) =>
    c.json({ reviews: (await c.var.db.query(select + ' ORDER BY r.created_at DESC LIMIT 200')).rows }),
  );
  app.patch('/api/v1/admin/reviews/:id/moderate', async (c) => {
    const id = z.uuid().parse(c.req.param('id'));
    const body = await input(
      c,
      z.object({
        moderation_status: z.enum(['approved', 'flagged_nsfw', 'rejected']),
        moderation_reason: z.string().max(500).nullish(),
        is_featured: z.boolean().nullish(),
      }),
    );
    await c.var.db.query(
      'UPDATE reviews SET moderation_status=$2,moderation_reason=coalesce($3,moderation_reason),is_featured=coalesce($4,is_featured),updated_at=now() WHERE id=$1',
      [id, body.moderation_status, body.moderation_reason, body.is_featured],
    );
    return review(c, id);
  });
  app.post('/api/v1/admin/reviews/:id/reply', async (c) => {
    const id = z.uuid().parse(c.req.param('id'));
    const body = await input(c, z.object({ reply: z.string().trim().min(2).max(800) }));
    await c.var.db.query(
      'UPDATE reviews SET owner_reply=$2,owner_replied_at=now(),updated_at=now() WHERE id=$1',
      [id, body.reply],
    );
    return review(c, id);
  });
}
