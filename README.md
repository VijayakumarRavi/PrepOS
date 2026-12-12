# PrepOS — Cloud Kitchen Platform (Cloudflare Workers Free + Supabase + Upstash)

PrepOS is a full-stack Cloud Kitchen Operations & Customer Ordering platform inspired by Swiggy, Zomato, and Uber Eats Partner apps. It runs **100% serverless without Docker** on **Cloudflare Workers Free Plan + Hyperdrive + R2**, **Supabase PostgreSQL 17**, and **Upstash Redis**.

---

## Architecture (Zero Containers · Free-Tier Ready)

* **API Worker (`prepos-api` in `src/`, `migrations/`, `templates/`, `wrangler.jsonc`)**
  * **Rust (`workers-rs` / `wasm32-unknown-unknown`) + `tokio-postgres`**: Compiles to WebAssembly and runs directly on Cloudflare Workers Free Tier.
  * **Supabase PostgreSQL 17 via Cloudflare Hyperdrive (`DB` binding)**: Normalized 3NF schema, `BIGINT` minor-unit currency, atomic `SELECT ... FOR UPDATE` inventory deduction/restoration, and RLS lockdown (`migrations/0009_supabase_rls_lockdown.sql`).
  * **Upstash Redis REST (`HTTPS`)**: Hashed session store (`sess:<sha256>`), single-use verification and reset tokens, browser-bound OAuth2/OIDC PKCE state, TOTP replay defense, and rate limits.
  * **Cloudflare R2 (`MEDIA_BUCKET` binding)**: Direct native R2 binding for magic-byte-verified user avatars, dish photos, and review images (`<= 5 MB`, PNG/JPEG/WebP).
  * **Auth & Async Email (`MiniJinja v0.32` + `ctx.waitUntil`)**: Web Crypto PBKDF2-SHA256 password hashing (`100_000` iterations, `SubtleCrypto`), Web Crypto RS256 OIDC/Google verification, TOTP 2FA + backup codes, and non-blocking HTML email delivery via Resend REST, Brevo REST, or SMTP (`465`/`587`).
* **Storefront Worker (`prepos-cloud-kitchen` in `frontend/`, `frontend/wrangler.jsonc`)**
  * **SvelteKit v1 + TypeScript v5 + TailwindCSS v3.3 + Pure CSS3**:
    * **Customer Storefront (`/`, `/menu`, `/orders`, `/orders/[id]`, `/profile`, `/auth/*`)**: Email/password registration with email verification, password reset, Google/OIDC PKCE login, saved map delivery addresses, live stock-synced menu, variant/add-on customizer, and order tracking with 10s visibility-aware polling fallback.
    * **Kitchen & Partner Console (`/kitchen`)**: Role-gated live KDS queue, batch prep summary, Walk-in/Swiggy/Zomato/UberEats order logger, bi-directional inventory ledger, P&L & channel economics reporting, menu editor, and NSFW review moderation.
  * **Service Binding (`env.API -> prepos-api`)**: `frontend/src/hooks.server.ts` routes `/api/*` straight to `prepos-api` inside Cloudflare's edge with zero public API subdomain exposure.

---

## Infrastructure as Code (OpenTofu) & Push-to-Deploy CI/CD

All cloud resources live in [`infra/`](infra/) with **OpenTofu remote state stored in Cloudflare R2 (`terraform-state`) with S3 `.tflock` lockfile locking** (`use_lockfile = true`).

* **`.github/workflows/ci.yml`**: Runs `cargo fmt --check`, `cargo test`, `cargo clippy --target wasm32-unknown-unknown`, SvelteKit `cf:types`/`check`/`build`/`cf:dry-run`, and OpenTofu `fmt`/`validate`.
* **`.github/workflows/infra.yml`**: Plans infrastructure changes on pull requests.
* **`.github/workflows/deploy.yml`**: Automatically runs on every `push` to `master`/`main`:
  1. Applies OpenTofu base resources (R2 bucket + CORS, Upstash Redis database, Cloudflare Hyperdrive config, Supabase project settings).
  2. Applies `migrations/` to Supabase via `sqlx migrate run`.
  3. Builds & deploys the Rust API Worker (`prepos-api`) + syncs secrets via `wrangler secret bulk`.
  4. Builds & deploys the SvelteKit Storefront Worker (`prepos-cloud-kitchen`).
  5. Binds custom DNS/Worker domain when domain secrets are configured.

### GitHub Repository Secrets (Public Repo Safe)

Store **all** credentials and identifying values as **GitHub Actions Secrets** (`Settings -> Secrets and variables -> Actions -> Secrets`) — leave public `Variables` empty:

* **OpenTofu & Migrations**: `CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID`, `CLOUDFLARE_WORKERS_SUBDOMAIN`, `R2_STATE_ACCESS_KEY_ID`, `R2_STATE_SECRET_ACCESS_KEY`, `SUPABASE_ACCESS_TOKEN`, `SUPABASE_PROJECT_REF`, `SUPABASE_DB_PASSWORD`, `SUPABASE_DB_URL` (Supavisor Session Pooler `:5432` URI), `UPSTASH_EMAIL`, `UPSTASH_API_KEY`
* **Optional Custom Domain**: `DOMAIN_NAME`, `CLOUDFLARE_ZONE_ID`
* **Worker App Secrets**: `SESSION_SECRET`, `SMTP_FROM`, plus one email transport (`RESEND_API_KEY`, `BREVO_API_KEY`, or `SMTP_HOST`/`SMTP_PORT`/`SMTP_USERNAME`/`SMTP_PASSWORD`), optional `KITCHEN_TIME_ZONE`, optional `BOOTSTRAP_ADMIN_EMAIL`/`BOOTSTRAP_ADMIN_PASSWORD`/`BOOTSTRAP_ADMIN_NAME`, and optional `GOOGLE_CLIENT_ID`/`GOOGLE_CLIENT_SECRET` / `OIDC_*`.

---

## Local Development (`wrangler dev` + Nix Shell)

```bash
cp .env.example .env
# 1. Start or point local Postgres 15+ and run migrations:
nix-shell --run "sqlx migrate run --source ./migrations"

# 2. Configure local API secrets in .dev.vars (or set DATABASE_URL/Upstash vars) and run the Rust Worker:
nix-shell --run "npx --prefix frontend wrangler dev --port 8787"

# 3. In a second terminal, run the SvelteKit frontend:
cd frontend
npm install
npm run dev
# Opens on http://localhost:5173 (proxies /api/* to http://127.0.0.1:8787)
```

To bootstrap the initial kitchen owner (`admin`) when zero admins exist, set `BOOTSTRAP_ADMIN_EMAIL` and `BOOTSTRAP_ADMIN_PASSWORD` (>= 12 characters); the account is provisioned cleanly on first login with that email.
