import { Hono, type Context } from 'hono';
import { bodyLimit } from 'hono/body-limit';
import pg, { type Client } from 'pg';
import { z } from 'zod';

export type Env = {
  STOREFRONT_KEY?: string;
  DB: Pick<Hyperdrive, 'connectionString'>;
  MEDIA_BUCKET: R2Bucket;
  SUPABASE_URL: string;
  SUPABASE_PUBLISHABLE_KEY: string;
  PUBLIC_APP_URL: string;
  PUBLIC_API_URL: string;
  KITCHEN_TIME_ZONE: string;
  SMTP_FROM: string;
  SMTP_HOST: string;
  SMTP_USERNAME: string;
  SMTP_PASSWORD: string;
  SMTP_PORT: string;
  RESEND_API_KEY?: string;
  BREVO_API_KEY?: string;
};
type User = {
  id: string;
  email: string;
  role: 'customer' | 'admin' | 'kitchen_staff';
  has_password: boolean;
  totp_enabled: boolean;
};
type Runtime = { Bindings: Env; Variables: { db: Client; user: User } };
export type App = Hono<Runtime>;
export type Ctx = Context<Runtime>;

pg.types.setTypeParser(20, (raw) => {
  const n = Number(raw);
  if (!Number.isSafeInteger(n)) throw Error('Amount outside safe integer range');
  return n;
});
export async function connect(env: Env) {
  const db = new pg.Client({ connectionString: env.DB.connectionString, connectionTimeoutMillis: 8000 });
  await db.connect();
  return db;
}
export async function transaction<T>(db: Client, fn: () => Promise<T>) {
  await db.query('BEGIN');
  try {
    const result = await fn();
    await db.query('COMMIT');
    return result;
  } catch (err) {
    await db.query('ROLLBACK');
    throw err;
  }
}
class ApiError extends Error {
  status: number;
  code: string;
  constructor(status: number, message: string, code: string) {
    super(message);
    this.status = status;
    this.code = code;
  }
}
export function fail(status: number, message: string, code = 'REQUEST_ERROR'): never {
  throw new ApiError(status, message, code);
}
export async function input<T extends z.ZodType>(c: Ctx, schema: T): Promise<z.output<T>> {
  if (c.req.header('content-type')?.split(';')[0] !== 'application/json') fail(415, 'Expected JSON');
  return schema.parse(await c.req.json().catch(() => fail(400, 'Invalid JSON')));
}
export async function upload(c: Ctx, group: string, id: string) {
  const form = await c.req.formData();
  const file = form.get('image') ?? form.get('avatar') ?? form.get('file');
  if (!file || typeof file === 'string' || file.size > 5 * 1024 * 1024)
    fail(400, 'Choose an image up to 5 MB');
  const bytes = new Uint8Array(await file.arrayBuffer());
  const magic = (start: number, ...values: number[]) => values.every((v, i) => bytes[start + i] === v);
  const ext = magic(0, 255, 216, 255)
    ? 'jpeg'
    : magic(0, 137, 80, 78, 71, 13, 10, 26, 10)
      ? 'png'
      : magic(0, 82, 73, 70, 70) && magic(8, 87, 69, 66, 80)
        ? 'webp'
        : null;
  if (!ext) fail(400, 'Choose a JPEG, PNG or WebP image');
  const key = group + '/' + id + '/' + crypto.randomUUID() + '.' + ext;
  await c.env.MEDIA_BUCKET.put(key, bytes, { httpMetadata: { contentType: 'image/' + ext } });
  return key;
}
async function authenticate(c: Ctx) {
  const token = c.req.header('authorization')?.match(/^Bearer ([\w-]+\.[\w-]+\.[\w-]+)$/i)?.[1];
  if (!token || token.length > 32768) fail(401, 'Sign in to continue');
  const resp = await fetch(c.env.SUPABASE_URL + '/auth/v1/user', {
    headers: { apikey: c.env.SUPABASE_PUBLISHABLE_KEY, Authorization: 'Bearer ' + token },
    redirect: 'error',
    cache: 'no-store',
  });
  if (!resp.ok) fail(resp.status >= 500 ? 503 : 401, 'Unable to verify session');
  const identity = (await resp.json()) as {
    id: string;
    is_anonymous: boolean;
    email_confirmed_at?: string;
    email?: string;
  };
  // Only inspect claims after Supabase has authenticated this exact token.
  const claims = JSON.parse(Buffer.from(token.split('.')[1], 'base64url').toString());
  if (
    identity.is_anonymous !== false ||
    !identity.email_confirmed_at ||
    !identity.email ||
    claims.sub !== identity.id ||
    claims.role !== 'authenticated' ||
    claims.aud !== 'authenticated' ||
    claims.client_id != null ||
    !['aal1', 'aal2'].includes(claims.aal) ||
    !z.uuid().safeParse(claims.session_id).success
  )
    fail(401, 'Invalid session');
  const {
    rows: [user],
  } = await c.var.db.query<User & { is_active: boolean; legacy: boolean }>(
    `
 SELECT p.id,p.email,p.role,p.is_active,p.totp_enabled AS legacy,
 EXISTS(SELECT FROM auth.mfa_factors f WHERE f.user_id=p.id AND f.status='verified') AS totp_enabled,
 COALESCE(u.encrypted_password<>'',false) AS has_password
 FROM public.users p JOIN auth.users u ON u.id=p.id
 JOIN auth.sessions s ON s.user_id=p.id AND s.id=$2
 WHERE p.id=$1 AND NOT p.auth_import_pending AND p.email_verified AND u.deleted_at IS NULL
 AND (u.banned_until IS NULL OR u.banned_until<=now())`,
    [identity.id, claims.session_id],
  );
  if (!user) fail(401, 'Session has expired');
  if (!user.is_active || user.legacy || (user.totp_enabled && claims.aal !== 'aal2'))
    fail(403, 'Account unavailable or verification required');
  return user;
}
export function createApp() {
  const app = new Hono<Runtime>({ strict: true });
  app.onError((e, c) => {
    if (e instanceof ApiError)
      return Response.json({ error: { code: e.code, message: e.message } }, { status: e.status });
    if (e instanceof z.ZodError)
      return c.json({ error: { code: 'BAD_REQUEST', message: e.issues[0].message } }, 400);
    if ('code' in e && ['23505', '23503', '23514', '22P02', '22003'].includes(String(e.code)))
      return c.json({ error: { code: 'CONFLICT', message: 'Invalid or conflicting data' } }, 409);
    console.error({ event: 'api_error', name: e.name, code: 'code' in e ? e.code : undefined });
    return c.json({ error: { code: 'INTERNAL', message: 'Unable to complete the request' } }, 500);
  });
  app.use(
    '*',
    bodyLimit({
      maxSize: 6 * 1024 * 1024,
      onError: (c) => c.json({ error: { message: 'Upload too large' } }, 413),
    }),
  );
  app.get('/api/v1/media/*', async (c) => {
    const key = c.req.path.slice('/api/v1/media/'.length);
    if (!/^[a-zA-Z0-9_./-]+$/.test(key) || key.includes('..')) fail(404, 'Image not found');
    const obj = await c.env.MEDIA_BUCKET.get(key);
    if (!obj) fail(404, 'Image not found');
    return new Response(obj.body, {
      headers: {
        'content-type': obj.httpMetadata?.contentType ?? 'application/octet-stream',
        'x-content-type-options': 'nosniff',
        'cache-control': 'public,max-age=86400',
      },
    });
  });
  app.use('*', async (c, next) => {
    c.header('Cache-Control', 'private, no-store');
    const db = await connect(c.env);
    c.set('db', db);
    try {
      const path = c.req.path;
      if (c.req.method !== 'GET' || !['/api/v1/menu', '/api/v1/reviews', '/api/v1/health'].includes(path)) {
        const user = await authenticate(c);
        if (
          (path.startsWith('/api/v1/admin/') ||
            (path === '/api/v1/kitchen/settings' && c.req.method === 'PATCH')) &&
          user.role !== 'admin'
        )
          fail(403, 'Admin role required');
        if (/^\/api\/v1\/(kitchen|inventory)(\/|$)/.test(path) && user.role === 'customer')
          fail(403, 'Kitchen access required');
        c.set('user', user);
      }
      await next();
    } finally {
      await db.end();
    }
  });
  app.get('/api/v1/health', async (c) => {
    await c.var.db.query('SELECT 1');
    return c.json({ status: 'ok', database: true });
  });
  return app;
}
