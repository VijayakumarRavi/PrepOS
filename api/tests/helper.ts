import pg from 'pg';
import { app } from '../app.ts';
import type { Env } from '../core.ts';

const connectionString = process.env.TEST_DATABASE_URL;
if (!connectionString) throw Error('TEST_DATABASE_URL must point to a disposable database');
export const db = new pg.Client({ connectionString });
await db.connect();
export const ids = {
  customer: crypto.randomUUID(),
  admin: crypto.randomUUID(),
  kitchen_staff: crypto.randomUUID(),
};
const tokens = new Map<string, string>();
for (const [role, id] of Object.entries(ids)) {
  const session = crypto.randomUUID();
  await db.query('INSERT INTO auth.users(id,email,email_confirmed_at) VALUES($1,$2,now())', [
    id,
    id + '@example.test',
  ]);
  await db.query('UPDATE public.users SET role=$1 WHERE id=$2', [role, id]);
  await db.query('INSERT INTO auth.sessions VALUES($1,$2)', [session, id]);
  tokens.set(
    role,
    'test.' +
      Buffer.from(
        JSON.stringify({
          sub: id,
          session_id: session,
          role: 'authenticated',
          aud: 'authenticated',
          aal: 'aal1',
        }),
      ).toString('base64url') +
      '.test',
  );
}
const provider = 'https://auth.example.test';
globalThis.fetch = async (url, init) => {
  if (String(url) !== provider + '/auth/v1/user') throw Error('Unexpected external request');
  const token = new Headers(init?.headers).get('Authorization');
  for (const [role, value] of tokens)
    if (token === 'Bearer ' + value) {
      const id = ids[role as keyof typeof ids];
      return Response.json({
        id,
        email: id + '@example.test',
        email_confirmed_at: '2026-01-01',
        is_anonymous: false,
      });
    }
  return new Response(null, { status: 401 });
};
export function request(
  path: string,
  role: keyof typeof ids | 'public',
  method = 'GET',
  body?: unknown,
  headers: Record<string, string> = {},
) {
  const env = {
    DB: { connectionString },
    SUPABASE_URL: provider,
    SUPABASE_PUBLISHABLE_KEY: 'test',
    PUBLIC_APP_URL: 'https://example.test',
    PUBLIC_API_URL: 'https://example.test',
    KITCHEN_TIME_ZONE: 'Asia/Kolkata',
  } as Env;
  const h = new Headers(headers);
  if (role !== 'public') h.set('Authorization', 'Bearer ' + tokens.get(role));
  if (body !== undefined) h.set('Content-Type', 'application/json');
  return Promise.resolve(
    app.request(path, { method, headers: h, body: JSON.stringify(body) }, env, {
      waitUntil(p) {
        void p.catch(() => {});
      },
      passThroughOnException() {},
      props: {},
    }),
  );
}
