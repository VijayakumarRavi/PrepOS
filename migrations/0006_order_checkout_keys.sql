CREATE TABLE order_checkout_keys (
    customer_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    key UUID NOT NULL,
    request_hash BYTEA NOT NULL,
    order_id UUID REFERENCES orders(id) ON DELETE CASCADE,
    PRIMARY KEY (customer_id, key)
);
