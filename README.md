# PrepOS

PrepOS runs two TypeScript Workers. SvelteKit serves the storefront and kitchen console, manages Supabase Auth cookies and limits auth requests with Upstash. It calls the private Hono API through a Cloudflare service binding. The API checks Supabase sessions and database roles, runs transactions through Hyperdrive, stores images in R2 and drains the invoice outbox after delivery and every five minutes.

## Local development

Use Node 24. Run `npm ci --prefix api` and `npm ci --prefix frontend`. Start Supabase with `supabase start` and apply the database migrations with `sqlx migrate run --source migrations`. Set DATABASE_URL and local Worker settings from .env.example. Supply API bindings in .dev.vars, and the Supabase URL and publishable key in frontend/.env.local. Run `frontend/node_modules/.bin/wrangler dev --port 8787` and `npm run dev --prefix frontend` in separate terminals.

## Tests

CI creates a disposable PostgreSQL database with a minimal Auth schema for integration tests. Follow the setup sequence in .github/workflows/ci.yml with TEST_DATABASE_URL pointing to an empty test database. Run `npm test --prefix api` and `npm run check --prefix api`. For the storefront run `npm test`, `npm run check`, `npm run build`, `npx playwright install chromium` and `npm run test:e2e` from frontend/.

## Deployment

GitHub Actions gates production on the reusable CI workflow. OpenTofu uses the R2 terraform-state bucket and provisions Hyperdrive, media storage, Redis and the storefront domain. Production deploys the storefront build tested by CI. A single commit limited to frontend/src, frontend/static or frontend/tests can ship just the storefront when its parent is the last successful production run. All other releases reconcile infrastructure, Auth and database migrations and ship both Workers. Run Deploy Production manually after changing secrets. Every release checks HTTPS, the menu and database health. Include `[verify-admin]` in the commit message to test admin sign-in and session revocation. See [account migration and rollback](docs/auth-migration.md).

Set these GitHub Actions secrets for deployment.

- Cloudflare and state storage — CLOUDFLARE_ACCOUNT_ID, CLOUDFLARE_API_TOKEN, CLOUDFLARE_ZONE_ID, CLOUDFLARE_WORKERS_SUBDOMAIN, DOMAIN_NAME, R2_STATE_ACCESS_KEY_ID, R2_STATE_SECRET_ACCESS_KEY
- Supabase — SUPABASE_ACCESS_TOKEN, SUPABASE_DB_PASSWORD, SUPABASE_DB_URL, SUPABASE_PROJECT_REF
- Redis — UPSTASH_EMAIL, UPSTASH_API_KEY
- Owner and email — BOOTSTRAP_ADMIN_EMAIL, BOOTSTRAP_ADMIN_PASSWORD, SESSION_SECRET, SMTP_FROM, SMTP_HOST, SMTP_PORT, SMTP_USERNAME, SMTP_PASSWORD

The dashboard owner publishes dishes and prices from the kitchen console. A fresh deployment starts with an empty menu.

## Public access

Cloudflare runs the storefront Worker before static assets. The public origin requires country IN and city Bengaluru or Bangalore in Cloudflare IP metadata. Missing locations are denied. This also applies to staff and email links. IP location can be inaccurate. The GitHub release check uses a separate named service binding with a loopback origin and a fixed list of smoke-test routes. It has no public URL.

The storefront issues a one-day signed browser cookie and checks same-origin fetch metadata. The OAuth callback accepts provider navigations. A browser can still automate the same actions as an authorized customer. The Hono Worker has no public hostname and requires the private service binding URL and a server credential derived from SESSION_SECRET (at least 32 random characters). Keep that secret stable across releases. A rotation invalidates storefront cookies and requires both Workers to be updated together.

Edit Supabase email content in api/templates.ts. The release verifies all 13 subjects and HTML bodies against Supabase. Keep the local signup and recovery HTML copies in supabase/templates synchronized. Notification enablement is managed separately.
