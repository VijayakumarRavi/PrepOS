# PrepOS — Cloud Kitchen Platform (Cloudflare Workers Free + Supabase + Upstash)

PrepOS is a full-stack Cloud Kitchen Operations & Customer Ordering platform inspired by Swiggy, Zomato, and Uber Eats Partner apps. It runs **100% serverless without Docker** on **Cloudflare Workers Free Plan + Hyperdrive + R2**, **Supabase PostgreSQL 17**, and **Upstash Redis**.

---

## Architecture (Zero Containers · Free-Tier Ready)

* **API Worker (`prepos-api` in `src/`, `migrations/`, `templates/`, `wrangler.jsonc`)**
  * **Rust (`workers-rs` / `wasm32-unknown-unknown`) + `tokio-postgres`**: Compiles to WebAssembly and runs directly on Cloudflare Workers Free Tier.
  * **Supabase PostgreSQL 17 via Cloudflare Hyperdrive (`DB` binding)**: Normalized 3NF schema, `BIGINT` minor-unit currency, atomic `SELECT ... FOR UPDATE` inventory deduction/restoration, and RLS lockdown (`migrations/0009_supabase_rls_lockdown.sql`).
  * **Cloudflare R2 (`MEDIA_BUCKET` binding)**: Direct native R2 binding for magic-byte-verified user avatars, dish photos, and review images (`<= 5 MB`, PNG/JPEG/WebP).
  * **Authorization**: Verifies Supabase bearer tokens and checks the live session, account status, MFA assurance and PrepOS role in PostgreSQL. Invoice delivery uses Resend, Brevo or SMTP.
* **Storefront Worker (`prepos-cloud-kitchen` in `frontend/`, `frontend/wrangler.jsonc`)**
  * **SvelteKit v1 + TypeScript v5 + TailwindCSS v3.3 + Pure CSS3**:
    * **Customer Storefront (`/`, `/menu`, `/orders`, `/orders/[id]`, `/profile`, `/auth/*`)**: Email/password registration with email verification, password reset, Google/OIDC PKCE login, saved map delivery addresses, live stock-synced menu, variant/add-on customizer, and order tracking with 10s visibility-aware polling fallback.
    * **Kitchen & Partner Console (`/kitchen`)**: Role-gated live KDS queue, batch prep summary, Walk-in/Swiggy/Zomato/UberEats order logger, bi-directional inventory ledger, P&L & channel economics reporting, menu editor, and NSFW review moderation.
  * **Supabase Auth**: The storefront manages HTTP-only session cookies, password and OAuth sign-in, email confirmation, recovery and authenticator enrollment. Upstash limits sign-in attempts.
  * **Service Binding (`env.API -> prepos-api`)**: `frontend/src/routes/api/[...path]/+server.ts` routes `/api/*` straight to `prepos-api` inside Cloudflare's edge with zero public API subdomain exposure.

---

## Infrastructure as Code (OpenTofu) & Push-to-Deploy CI/CD

All cloud resources live in [`infra/`](infra/) with **OpenTofu remote state stored in Cloudflare R2 (`terraform-state`) with S3 `.tflock` lockfile locking** (`use_lockfile = true`).

* **`.github/workflows/ci.yml`**: Runs `cargo fmt --check`, `cargo test`, `cargo clippy --target wasm32-unknown-unknown`, SvelteKit `cf:types`/`check`/`build`/`cf:dry-run`, and OpenTofu `fmt`/`validate`.
* **`.github/workflows/infra.yml`**: Plans infrastructure changes on pull requests.
* **`.github/workflows/deploy.yml`**: Automatically runs on every `push` to `master`/`main`:
  1. Applies OpenTofu base resources (R2 bucket + CORS, Upstash Redis database, Cloudflare Hyperdrive config, Supabase project settings).
  2. Applies `migrations/` to Supabase via `sqlx migrate run`.
  3. Builds & deploys the Rust API Worker (`prepos-api`) + uploads bindings with the Worker version.
  4. Builds & deploys the SvelteKit Storefront Worker (`prepos-cloud-kitchen`).
  5. Binds custom DNS/Worker domain when domain secrets are configured.

### GitHub Repository Secrets (Public Repo Safe)

Store **all** credentials and identifying values as **GitHub Actions Secrets** (`Settings -> Secrets and variables -> Actions -> Secrets`) — leave public `Variables` empty:

* **OpenTofu & Migrations**: `CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID`, `CLOUDFLARE_WORKERS_SUBDOMAIN`, `R2_STATE_ACCESS_KEY_ID`, `R2_STATE_SECRET_ACCESS_KEY`, `SUPABASE_ACCESS_TOKEN`, `SUPABASE_PROJECT_REF`, `SUPABASE_DB_PASSWORD`, `SUPABASE_DB_URL` (Supavisor Session Pooler `:5432` URI), `UPSTASH_EMAIL`, `UPSTASH_API_KEY`
* **Optional Custom Domain**: `DOMAIN_NAME`, `CLOUDFLARE_ZONE_ID`
* **Worker secrets**: Set `SUPABASE_PUBLISHABLE_KEY`, invoice mail credentials and optional `SUPABASE_OAUTH_PROVIDERS`. The deployment derives the project URL from `SUPABASE_PROJECT_REF`.

## Development and migration

Start local Supabase from the repository root with `supabase start`. Apply `migrations/` with SQLx against the local Supabase database. Set the bindings from `.env.example` in the API Worker’s `.dev.vars`, and supply the local Supabase URL and publishable key in `frontend/.env.local` for Vite. Run the API on port 8787 and `npm run dev` in `frontend/` for the storefront.

Existing installations must import their user UUIDs before switching traffic. See the [account migration runbook](docs/auth-migration.md).
