// Only run in the deployment job. Admin credentials stay on the runner.
import { readFile, appendFile } from 'node:fs/promises';
import pg from 'pg';
import { mailSettings } from './templates.ts';
import { smtpSender } from './sender.ts';
import { z } from 'zod';
const env = process.env;
const ref = z
  .string()
  .regex(/^[a-z0-9]+$/)
  .parse(env.TF_VAR_supabase_project_ref);
const base = 'https://api.supabase.com/v1/projects/' + ref;
async function management(path: string, config?: Record<string, unknown>) {
  const response = await fetch(base + path, {
    redirect: 'error',
    method: config ? 'PATCH' : 'GET',
    headers: {
      Authorization: 'Bearer ' + env.TF_VAR_supabase_access_token,
      'Content-Type': 'application/json',
    },
    body: JSON.stringify(config),
  });
  if (!response.ok) throw Error('Supabase management ' + path + ' failed (' + response.status + ')');
  return response.json();
}
const keys = (await management('/api-keys?reveal=true')) as { name: string; api_key: string; type: string }[];
const publishable = z
  .string()
  .regex(/^sb_publishable_[\w-]+$/)
  .parse(env.SUPABASE_PUBLISHABLE_KEY || keys.find((k) => k.type === 'publishable')?.api_key);
console.log('::add-mask::' + publishable);
await appendFile(env.GITHUB_ENV!, 'SUPABASE_PUBLISHABLE_KEY=' + publishable + '\n');
const site = z.url({ protocol: /^https$/ }).parse(env.APP_URL);
const smtpFrom = env.SMTP_HOST ? smtpSender(env.SMTP_FROM ?? '') : undefined;
const settings = z.record(z.string(), z.unknown()).parse(await management('/config/auth', {
  site_url: site,
  uri_allow_list: site + '/api/v1/auth/callback',
  mailer_autoconfirm: false,
  external_anonymous_users_enabled: false,
  password_min_length: 8,
  security_update_password_require_current_password: true,
  mfa_totp_enroll_enabled: true,
  mfa_totp_verify_enabled: true,
  ...mailSettings,
  ...(env.SMTP_HOST && {
    smtp_host: env.SMTP_HOST,
    smtp_port: env.SMTP_PORT || '465',
    smtp_user: env.SMTP_USERNAME,
    smtp_pass: env.SMTP_PASSWORD,
    smtp_sender_name: 'PrepOS',
    smtp_admin_email: smtpFrom,
  }),
}));
for (const [key, value] of Object.entries(mailSettings)) {
  if (String(settings[key]).trim() !== value.trim()) throw Error('Template verification failed for ' + key);
}
console.log('Verified 13 Supabase email subjects and templates');
const db = new pg.Client({ connectionString: env.DATABASE_URL });
await db.connect();
try {
  const pending = await db.query(
    'SELECT id,email,role,email_verified,totp_enabled,is_active FROM public.users WHERE auth_import_pending ORDER BY id',
  );
  const admin = env.BOOTSTRAP_ADMIN_EMAIL?.trim().toLowerCase();
  const existing = await db.query("SELECT id FROM public.users WHERE role='admin'");
  if (!existing.rowCount && admin) {
    const prior = await db.query('SELECT id FROM public.users WHERE lower(email)=$1', [admin]);
    if (prior.rowCount)
      throw Error('Bootstrap email already belongs to an account. Review its UUID before promotion.');
    // Reserve the owner UUID and role before creating the identity so retries are idempotent.
    const owner = await db.query(
      `INSERT INTO public.users(email,full_name,role,email_verified) VALUES($1,'Kitchen owner','admin',true) RETURNING *`,
      [admin],
    );
    pending.rows.push(owner.rows[0]);
  }
  for (const user of pending.rows) {
    const key =
      keys.find((k) => k.type === 'secret')?.api_key || keys.find((k) => k.name === 'service_role')?.api_key;
    if (!key) throw Error('Supabase Admin key required to import pending profiles');
    const hold = user.totp_enabled || !user.is_active;
    const owner = !hold && user.email_verified && user.role === 'admin' && user.email.toLowerCase() === admin;
    const response = await fetch('https://' + ref + '.supabase.co/auth/v1/admin/users', {
      method: 'POST',
      redirect: 'error',
      headers: {
        apikey: key,
        'Content-Type': 'application/json',
        ...(!key.startsWith('sb_secret_') && { Authorization: 'Bearer ' + key }),
      },
      body: JSON.stringify({
        id: user.id,
        email: user.email,
        email_confirm: user.email_verified,
        ...(owner && env.BOOTSTRAP_ADMIN_PASSWORD && { password: env.BOOTSTRAP_ADMIN_PASSWORD }),
        ...(hold && { ban_duration: '876000h' }),
      }),
    });
    if (!response.ok)
      throw Error(
        'Account import failed (' + response.status + '). Check identity conflicts and project access.',
      );
    const identity = (await response.json()) as { id: string };
    if (identity.id !== user.id) throw Error('Supabase returned a different subject');
  }
  await db.query(await readFile('scripts/check-auth-cutover.sql', 'utf8'));
  console.log('Reconciled ' + pending.rows.length + ' pending identities');
} finally {
  await db.end();
}
