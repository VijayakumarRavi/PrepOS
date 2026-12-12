# Implementation Plan: PrepOS Cloud Kitchen Platform (V2)

## Dependency Graph
1. **Infrastructure & Migrations (`infra-core`)**
   - `docker-compose.yml` (PostgreSQL 15, Redis 7, Mailpit, optional `cloudflared` tunnel, backend, frontend)
   - `migrations/0001_initial_schema.sql` (3NF normalized PostgreSQL 15 schema with UUID PKs, `BIGINT` cents, `TIMESTAMPTZ`, FK & partial indexes)
   - `Cargo.toml` rewritten for Actix-web v4, Tokio v1, Serde v1, MiniJinja v0.32, SQLx v0.6 (Postgres), Redis, Argon2, Lettre, Reqwest, HMAC/SHA256
   - `src/config.rs`, `src/error.rs`, `src/infra/{db,redis,mailer,storage,templates}.rs`
2. **Auth & Identity (`auth-identity`)**
   - MiniJinja HTML+Text email templates (`templates/emails/{verify_email,reset_password,order_update}.html`)
   - Argon2id + dummy-verify timing defense + async mpsc email queue
   - Redis session/token/rate-limit store
   - Google & generic OIDC PKCE + state + nonce flow
   - Protected profile update + R2 SigV4 / local object store thumbnail upload & media serving
3. **Inventory & Menu Engine (`inventory-menu`)**
   - Ingredients & packaging CRUD, unit conversion ratios, wastage/purchase/adjustment ledger
   - Menu items, variants, add-ons, recipe links, bi-directional COGS & stockout auto-sync
   - Public storefront menu catalog vs admin/kitchen full cost/margin view
4. **Orders & Kitchen KDS (`orders-kitchen`)**
   - Customer checkout (`POST /api/v1/orders`) with `SELECT ... FOR UPDATE` atomic stock check & deduction
   - Detailed order lifecycle (`pending` -> `accepted` -> `preparing` -> `ready` -> `out_for_delivery` -> `delivered` / `cancelled`) + timestamped status event log
   - Inventory restoration on cancellation + auto-reactivation of dependent menu items
   - Real-time SSE streams (`/api/v1/orders/{id}/stream` & `/api/v1/kitchen/stream`) backed by Tokio broadcast + Redis Pub/Sub
5. **Sales & Financial Analytics (`sales-analytics`)**
   - Real-time KPIs, channel economics (Direct, Walk-in, Swiggy, Zomato, UberEats), daily revenue/profit series, menu engineering stars/underperformers, operational expenses
6. **SvelteKit v1 + Cloudflare Workers Frontend (`web-frontend`)**
   - `@sveltejs/kit` v1 + TypeScript v5 + TailwindCSS v3.3 + Pure CSS3 + `@sveltejs/adapter-cloudflare` + `wrangler.jsonc`
   - Customer Storefront: Auth (Login/Register/Verify/Reset/Google+OIDC), Browse Menu (Swiggy/Zomato-inspired), Cart & Checkout, Live Detailed Order Tracker, Profile + R2 Avatar Upload
   - Kitchen & Admin Partner Console (Uber Eats / Swiggy Partner-inspired): Live KDS Pending Queue, Kitchen Prep Aggregator, Sales & Margin Analytics, Inventory & Wastage Ledger, Menu & Recipe Builder
7. **Verification & Review**
   - Unit + live Postgres 15 + Redis 7 integration tests (`cargo test`)
   - `cargo clippy --all-targets -- -D warnings` + `cargo fmt --check`
   - `npm run check && npm run build` + `npx wrangler deploy --dry-run`
   - Security audit, Unslop UI audit, live end-to-end verification
