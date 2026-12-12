CREATE TABLE IF NOT EXISTS customer_addresses (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    label TEXT NOT NULL DEFAULT 'Home',
    map_address TEXT NOT NULL,
    address_details TEXT NOT NULL DEFAULT '',
    lat DOUBLE PRECISION,
    lng DOUBLE PRECISION,
    receiver_name TEXT NOT NULL DEFAULT '',
    receiver_phone TEXT NOT NULL DEFAULT '',
    is_default BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_customer_addresses_user
    ON customer_addresses (user_id, is_default DESC, created_at DESC);

INSERT INTO customer_addresses (
    user_id,
    label,
    map_address,
    address_details,
    lat,
    lng,
    receiver_name,
    receiver_phone,
    is_default
)
SELECT
    u.id,
    COALESCE(NULLIF(u.address_label, ''), 'Home'),
    u.default_address,
    COALESCE(u.address_details, ''),
    u.default_lat,
    u.default_lng,
    u.full_name,
    u.phone,
    TRUE
FROM users u
WHERE u.default_address <> ''
  AND NOT EXISTS (
      SELECT 1 FROM customer_addresses ca WHERE ca.user_id = u.id
  );
