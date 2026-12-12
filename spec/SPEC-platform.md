# Spec: PrepOS Cloud Kitchen Platform — V2

## Objective
Rewrite PrepOS into a full-stack, self-hosted Cloud Kitchen Operations & Customer Ordering platform that runs on a **free Cloudflare account** (Cloudflare Workers + Static Assets via `wrangler.jsonc`, Cloudflare R2 free tier for profile thumbnails & dish media, and free Cloudflare Tunnel `cloudflared` to expose the self-hosted origin) alongside a **100% self-hosted Docker Compose stack**.

Customers can register, verify email, log in (Email/Password + Google/OIDC), manage their profile & R2 thumbnail, browse a Swiggy/Zomato-inspired live menu, place orders, and track detailed step-by-step order status in real time. Kitchen staff & admins get an Uber Eats / Swiggy Partner-inspired KDS pending order queue, full kitchen prep tracking, sales & profit analytics, and bi-directional inventory management.

## Architectural Reconciliation (Free Cloudflare Account + Fully Self-Hosted)
- **Self-Hosted Backend (`backend/`)**: Actix-web v4 + Tokio v1 + Serde v1 + MiniJinja v0.32 + SQLx v0.6 + PostgreSQL 15 + Redis 7. Runs locally or on any host via `docker-compose.yml` and connects over HTTPS via a free **Cloudflare Tunnel (`cloudflared`)** with zero open ports.
- **Cloudflare Edge Frontend (`frontend/`)**: SvelteKit v1 + TypeScript v5 + TailwindCSS v3.3 + Pure CSS3 configured with `@sveltejs/adapter-cloudflare` + `wrangler.jsonc` for free-tier Cloudflare Workers deployment (proxying `/api/*` to `API_ORIGIN` and serving/uploading R2 objects via binding or backend SigV4), plus a self-hosted Node/Docker build target (`ADAPTER=node`).
- **Cloudflare R2**: S3-compatible AWS SigV4 client in Rust for profile thumbnails and menu images, with an automatic local filesystem fallback when R2 credentials are omitted (for pure offline self-hosting and automated tests).

## Tech Stack
- **Backend**: Rust (`actix-web = "4"`, `tokio = "1"`, `serde = "1"`, `minijinja = "0.32"`, `sqlx = "0.6"` with `postgres`, `redis`, `argon2`, `lettre` async SMTP, `reqwest` for OIDC & R2 SigV4).
- **Database & Cache**: PostgreSQL 15 stores orders, publishes live order events on commit, and persists the mail outbox. Redis 7 stores time-limited verification, reset, and OIDC state tokens, sessions, and rate limits.
- **Frontend**: `@sveltejs/kit` v1.x, TypeScript v5.x, TailwindCSS v3.3, Pure CSS3, HTML5, `lucide-svelte`, `@sveltejs/adapter-cloudflare` + `wrangler.jsonc`.

## Commands
- Infrastructure: `docker compose up -d postgres redis mailpit`
- Backend check & tests: `nix-shell --run "cargo test"`
- Backend lint: `nix-shell --run "cargo clippy --all-targets -- -D warnings && cargo fmt --check"`
- Backend run: `nix-shell --run "cargo run"`
- Frontend check & build: `cd frontend && npm run check && npm run build`
- Cloudflare Worker dry-run: `cd frontend && npx wrangler deploy --dry-run`

## Security & Authentication Contract
1. **Unique Email + Argon2id**: Emails normalized lowercase and trimmed (`CITEXT` / `LOWER(email)` unique index). Passwords hashed exclusively with Argon2id (random 16-byte salt). Plaintext passwords are never stored or logged.
2. **Email Verification Gate**: Registration creates `email_verified = false`, generates a token stored hashed (SHA-256) in Redis with a 24h TTL, and saves a MiniJinja email job to a PostgreSQL outbox. An async worker delivers and retries the email. Unverified users are denied login (`403 EMAIL_NOT_VERIFIED`).
3. **Timing Attack Mitigation**:
   - Auth endpoints (`/auth/register`, `/auth/login`, `/auth/resend-verification`, `/auth/forgot-password`) never await network SMTP delivery inline; emails are queued asynchronously.
   - Login executes a dummy Argon2id verification when the email does not exist so response time does not leak account existence.
   - Forgot-password and resend-verification always return uniform `202 Accepted` messages.
4. **Password Reset**: Initiated by email verification -> single-use Redis token (30 min TTL) -> Argon2id hash update -> revokes all active Redis sessions for that user.
5. **Protected Profile & R2 Thumbnails**: `GET/PATCH /api/v1/profile` and `POST /api/v1/profile/avatar` require valid authenticated Redis session. Uploaded avatars are magic-byte verified (PNG, JPEG, WebP <= 2 MB) and stored in Cloudflare R2 (or local store fallback).
6. **Google & OAuth/OIDC Social Login**: Authorization Code + PKCE (`S256`), browser-bound single-use `state`, and `nonce` stored in Redis (10 min TTL). An existing account links only when the provider asserts `email_verified = true`. Activating an unverified account discards its prior password. OIDC and password sign-in both enforce local 2FA when enabled.

## Success Criteria
1. Backend compiles cleanly with zero clippy warnings (`-D warnings`) and passes unit + live PostgreSQL 15 + Redis integration tests covering auth security invariants, timing-safe async mail dispatch, R2 thumbnail storage, bi-directional inventory/menu sync, atomic order placement/cancellation, KDS workflow, and sales analytics.
2. Frontend passes `svelte-check`, TypeScript compilation, TailwindCSS v3.3 + `@sveltejs/adapter-cloudflare` build, and `wrangler deploy --dry-run`.
3. End-to-end verification in a live headless/running server confirms customer auth/menu/ordering/live status tracking and admin/kitchen KDS/inventory/sales management work cleanly.

## Out of Scope (Deferred to V3)
- Live credit card / UPI payment gateway webhook capture (orders support payment method & simulated/manual settlement status in V2).
- Multi-kitchen tenant isolation (V2 targets a single self-hosted cloud kitchen with multiple channels).
- Native iOS/Android apps (V2 delivers responsive mobile-first PWA SvelteKit web app).

## Boundaries
- **Always**: Run `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, and `npm run check && npm run build`.
- **Never**: Store plaintext passwords, hardcode secrets, return unverified sessions, or skip atomic DB transactions for stock deduction.
