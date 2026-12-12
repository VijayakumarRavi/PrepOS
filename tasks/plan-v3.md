# Implementation Plan: PrepOS V3 Enhancements

1. **Migration & Dependencies (`0003_reviews_and_2fa.sql`, `Cargo.toml`, `frontend/package.json`)**
   - `users`: add `totp_secret`, `totp_enabled`, `totp_backup_codes` (JSONB).
   - `reviews` + `review_reports`: normalized tables with rating (`1..5`), `image_r2_keys` JSONB, `moderation_status` (`approved`, `flagged_nsfw`, `rejected`), `moderation_reason`, `report_count`, `is_featured`.
   - `totp-rs` + `qrcode` in Rust; `maplibre-gl` in SvelteKit (replacing CartoDB with free OpenFreeMap vector tiles).
2. **Delivered-Only Order Summary & Invoice Email**
   - MiniJinja template `templates/emails/order_invoice.html`.
   - Remove per-status emails on `pending`, `accepted`, `preparing`, `ready`, `out_for_delivery`, `cancelled`; dispatch ONE itemized invoice email when status reaches `delivered`.
3. **Profile Password Change/Reset + 2FA TOTP**
   - `POST /api/v1/profile/change-password`, `POST /api/v1/profile/2fa/setup`, `POST /api/v1/profile/2fa/enable`, `POST /api/v1/profile/2fa/disable`, `POST /api/v1/auth/login/2fa`.
   - SVG QR generated locally on backend (`qrcode` crate) so secrets never leave the server to third-party QR APIs; Redis replay-protection on used TOTP time-steps + single-use `mfa:` challenge tokens.
4. **Customer Reviews, Photo Uploads & NSFW Moderation**
   - `src/domain/moderation.rs`: leet-speak/obfuscation-aware NSFW, profanity, slur & spam detector.
   - `src/domain/review_service.rs` & `src/api/review_handlers.rs`: public approved reviews + aggregate ratings, customer review submission + R2 image upload (up to 3 images), user report endpoint, and admin NSFW moderation queue.
5. **Frontend Overhaul (`/unslop` + OpenFreeMap Bangalore Map + Role Isolation)**
   - Hide `/kitchen/login` completely from customer UI (`+layout.svelte`).
   - Fix `divide-border/60` bright lines in `InventoryPanel.svelte` & `SalesAnalyticsPanel.svelte`.
   - Proper Cloud Kitchen Landing Page at `/` (kitchen craft story, featured dishes, verified customer reviews & photos) + dedicated `/menu` storefront + `/orders` & `/orders/[id]` review composer + `/profile` password change & 2FA setup + `/kitchen` moderation tab.
   - Replace CartoDB Leaflet in `LocationPickerDialog.svelte` with `maplibre-gl` + OpenFreeMap (`tiles.openfreemap.org/styles/dark` & `liberty`) + Bangalore India geocoding bias (`countrycodes=in`).
