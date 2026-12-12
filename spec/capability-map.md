# Capability Map: PrepOS Cloud Kitchen Platform (V2 Rewrite)

| Module id | Responsibility | Depends on |
|---|---|---|
| `infra-core` | Actix-web v4 runtime, config, PostgreSQL 15 SQLx pool, Redis token/session/pubsub store, MiniJinja v0.32 template engine, R2/local object storage seam | — |
| `auth-identity` | Email/password registration, Argon2id hashing, constant-time async MiniJinja HTML verification & reset emails, Redis session/token lifecycle, Google & OIDC PKCE social login, RBAC (`customer`, `kitchen_staff`, `admin`), protected profile + R2 thumbnail upload | `infra-core` |
| `inventory-menu` | Ingredients & packaging catalog, unit conversions, batch/wastage ledger, menu items/variants/add-ons, recipe links, bi-directional COGS & stockout auto-sync | `infra-core`, `auth-identity` |
| `orders-kitchen` | Customer checkout, atomic stock deduction/restoration, multi-channel aggregator economics, live KDS pending/prep/dispatch queue, detailed order status timeline, SSE live updates | `inventory-menu`, `auth-identity` |
| `sales-analytics` | Real-time KPIs (Revenue, Net Payout, COGS, True Net Profit, Margin %), channel breakdown, menu engineering matrix, daily trends, operational expenses | `orders-kitchen`, `inventory-menu` |
| `web-frontend` | SvelteKit v1 + TypeScript v5 + TailwindCSS v3.3 + Pure CSS3 storefront (customer login/menu/cart/live tracker/profile) & partner/admin KDS/sales/inventory console, deployable on Cloudflare Workers Free Tier (`@sveltejs/adapter-cloudflare` + `wrangler.jsonc`) or self-hosted | `auth-identity`, `inventory-menu`, `orders-kitchen`, `sales-analytics` |

Build order: `infra-core` → `auth-identity` → `inventory-menu` → `orders-kitchen` → `sales-analytics` → `web-frontend`
