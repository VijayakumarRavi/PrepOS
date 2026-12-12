# Task Checklist: PrepOS V2

- [x] Phase 1: Infrastructure, Cargo.toml, PostgreSQL 15 schema & migrations, Redis, MiniJinja, R2/local storage seam
- [x] Phase 2: Auth & Identity (Argon2id, async MiniJinja HTML verification & reset emails, Redis sessions/tokens, Google/OIDC PKCE, protected profile + R2 thumbnail)
- [x] Phase 3: Inventory & Menu Engine (ingredients, wastage ledger, recipes, bi-directional COGS & stockout sync)
- [x] Phase 4: Orders, Kitchen KDS, atomic stock deduction/restoration, SSE real-time order tracking & sales analytics
- [x] Phase 5: SvelteKit v1 + TS v5 + TailwindCSS v3.3 + Cloudflare Workers (`wrangler.jsonc`) frontend (Customer + Kitchen/Admin)
- [x] Phase 6: Full verification (Postgres+Redis integration tests, clippy, fmt, svelte-check, wrangler dry-run, live E2E check, security & UI audit)
