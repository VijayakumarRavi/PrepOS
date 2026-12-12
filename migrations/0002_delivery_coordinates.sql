-- Additive delivery coordinates and structured address details
ALTER TABLE users
    ADD COLUMN IF NOT EXISTS address_label TEXT NOT NULL DEFAULT 'Home',
    ADD COLUMN IF NOT EXISTS address_details TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS default_lat DOUBLE PRECISION,
    ADD COLUMN IF NOT EXISTS default_lng DOUBLE PRECISION;

ALTER TABLE orders
    ADD COLUMN IF NOT EXISTS delivery_lat DOUBLE PRECISION,
    ADD COLUMN IF NOT EXISTS delivery_lng DOUBLE PRECISION,
    ADD COLUMN IF NOT EXISTS address_details TEXT NOT NULL DEFAULT '';
