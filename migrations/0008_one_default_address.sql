-- Backfill legacy profile addresses created after the address book was introduced.
INSERT INTO customer_addresses (
    user_id, label, map_address, address_details, lat, lng, receiver_name, receiver_phone, is_default
)
SELECT id, address_label, default_address, address_details, default_lat, default_lng, full_name, phone, TRUE
FROM users u
WHERE default_address <> ''
  AND NOT EXISTS (SELECT 1 FROM customer_addresses ca WHERE ca.user_id = u.id);

WITH ranked AS (
    SELECT id, row_number() OVER (
        PARTITION BY user_id ORDER BY is_default DESC, created_at DESC, id DESC
    ) AS priority
    FROM customer_addresses
)
UPDATE customer_addresses ca SET is_default = (ranked.priority = 1)
FROM ranked
WHERE ca.id = ranked.id AND ca.is_default <> (ranked.priority = 1);

CREATE UNIQUE INDEX idx_customer_addresses_one_default
    ON customer_addresses (user_id) WHERE is_default;

UPDATE users AS u SET
    default_address = ca.map_address,
    address_label = ca.label,
    address_details = ca.address_details,
    default_lat = ca.lat,
    default_lng = ca.lng
FROM customer_addresses AS ca
WHERE ca.user_id = u.id AND ca.is_default
  AND (u.default_address, u.address_label, u.address_details, u.default_lat, u.default_lng)
      IS DISTINCT FROM (ca.map_address, ca.label, ca.address_details, ca.lat, ca.lng);
