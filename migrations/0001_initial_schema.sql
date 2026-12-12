-- PrepOS Cloud Kitchen Platform V2 (PostgreSQL 15)
-- Normalized 3NF schema, BIGINT minor-unit currency (cents), TIMESTAMPTZ, strict FKs & partial indexes

CREATE EXTENSION IF NOT EXISTS pgcrypto;

-- 1. Users & Identity
CREATE TABLE IF NOT EXISTS users (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    email TEXT NOT NULL,
    password_hash TEXT,
    full_name TEXT NOT NULL,
    phone TEXT NOT NULL DEFAULT '',
    default_address TEXT NOT NULL DEFAULT '',
    delivery_notes TEXT NOT NULL DEFAULT '',
    role TEXT NOT NULL DEFAULT 'customer' CHECK (role IN ('customer', 'kitchen_staff', 'admin')),
    email_verified BOOLEAN NOT NULL DEFAULT FALSE,
    email_verified_at TIMESTAMPTZ,
    avatar_r2_key TEXT,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_users_email_lower ON users (LOWER(email));

CREATE TABLE IF NOT EXISTS oauth_accounts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider TEXT NOT NULL,
    provider_subject TEXT NOT NULL,
    provider_email TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (provider, provider_subject)
);

CREATE INDEX IF NOT EXISTS idx_oauth_accounts_user_id ON oauth_accounts(user_id);

-- 2. Inventory & Ledger
CREATE TABLE IF NOT EXISTS ingredients (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name TEXT NOT NULL UNIQUE,
    category TEXT NOT NULL,
    item_type TEXT NOT NULL DEFAULT 'ingredient' CHECK (item_type IN ('ingredient', 'packaging')),
    purchase_unit TEXT NOT NULL,
    storage_unit TEXT NOT NULL,
    purchase_cost_cents BIGINT NOT NULL CHECK (purchase_cost_cents >= 0),
    purchase_to_storage_ratio DOUBLE PRECISION NOT NULL CHECK (purchase_to_storage_ratio > 0),
    storage_cost_per_unit_cents DOUBLE PRECISION NOT NULL DEFAULT 0,
    current_stock DOUBLE PRECISION NOT NULL DEFAULT 0 CHECK (current_stock >= 0),
    low_stock_threshold DOUBLE PRECISION NOT NULL DEFAULT 0 CHECK (low_stock_threshold >= 0),
    is_available BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_ingredients_low_stock ON ingredients(current_stock, low_stock_threshold) WHERE is_available = TRUE;

CREATE TABLE IF NOT EXISTS inventory_transactions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    ingredient_id UUID NOT NULL REFERENCES ingredients(id) ON DELETE CASCADE,
    actor_user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    order_id UUID,
    transaction_type TEXT NOT NULL CHECK (transaction_type IN ('purchase', 'order_deduction', 'order_restore', 'wastage', 'adjustment')),
    quantity_delta DOUBLE PRECISION NOT NULL,
    unit TEXT NOT NULL,
    cost_impact_cents BIGINT NOT NULL DEFAULT 0,
    notes TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_inv_tx_ingredient_created ON inventory_transactions(ingredient_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_inv_tx_created ON inventory_transactions(created_at DESC);

-- 3. Menu, Variants, Recipes & Add-ons
CREATE TABLE IF NOT EXISTS menu_categories (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name TEXT NOT NULL UNIQUE,
    slug TEXT NOT NULL UNIQUE,
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS menu_items (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    category_id UUID NOT NULL REFERENCES menu_categories(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    image_r2_key TEXT,
    dietary_tags TEXT[] NOT NULL DEFAULT '{}',
    prep_time_minutes INTEGER NOT NULL DEFAULT 15 CHECK (prep_time_minutes > 0),
    is_veg BOOLEAN NOT NULL DEFAULT TRUE,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    is_available BOOLEAN NOT NULL DEFAULT TRUE,
    unavailable_reason TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_menu_items_category ON menu_items(category_id);

CREATE TABLE IF NOT EXISTS menu_variants (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    menu_item_id UUID NOT NULL REFERENCES menu_items(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    price_direct_cents BIGINT NOT NULL CHECK (price_direct_cents >= 0),
    price_aggregator_cents BIGINT NOT NULL CHECK (price_aggregator_cents >= 0),
    calculated_cogs_cents BIGINT NOT NULL DEFAULT 0,
    is_default BOOLEAN NOT NULL DEFAULT FALSE,
    UNIQUE (menu_item_id, name)
);

CREATE INDEX IF NOT EXISTS idx_menu_variants_item ON menu_variants(menu_item_id);

CREATE TABLE IF NOT EXISTS variant_recipes (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    variant_id UUID NOT NULL REFERENCES menu_variants(id) ON DELETE CASCADE,
    ingredient_id UUID NOT NULL REFERENCES ingredients(id) ON DELETE RESTRICT,
    quantity_required DOUBLE PRECISION NOT NULL CHECK (quantity_required > 0),
    is_essential BOOLEAN NOT NULL DEFAULT TRUE,
    UNIQUE (variant_id, ingredient_id)
);

CREATE INDEX IF NOT EXISTS idx_variant_recipes_ingredient ON variant_recipes(ingredient_id);

CREATE TABLE IF NOT EXISTS menu_addons (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    menu_item_id UUID NOT NULL REFERENCES menu_items(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    price_cents BIGINT NOT NULL CHECK (price_cents >= 0),
    ingredient_id UUID REFERENCES ingredients(id) ON DELETE SET NULL,
    quantity_required DOUBLE PRECISION NOT NULL DEFAULT 0 CHECK (quantity_required >= 0),
    calculated_cogs_cents BIGINT NOT NULL DEFAULT 0,
    is_available BOOLEAN NOT NULL DEFAULT TRUE
);

CREATE INDEX IF NOT EXISTS idx_menu_addons_item ON menu_addons(menu_item_id);

-- 4. Orders & Detailed Live Status Tracking
CREATE SEQUENCE IF NOT EXISTS order_number_seq START 1001;

CREATE TABLE IF NOT EXISTS orders (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    order_number TEXT NOT NULL UNIQUE,
    customer_id UUID REFERENCES users(id) ON DELETE SET NULL,
    customer_name TEXT NOT NULL,
    customer_email TEXT NOT NULL DEFAULT '',
    customer_phone TEXT NOT NULL DEFAULT '',
    fulfillment_type TEXT NOT NULL DEFAULT 'delivery' CHECK (fulfillment_type IN ('delivery', 'pickup')),
    delivery_address TEXT NOT NULL DEFAULT '',
    kitchen_notes TEXT NOT NULL DEFAULT '',
    channel TEXT NOT NULL DEFAULT 'direct_online' CHECK (channel IN ('direct_online', 'walk_in', 'swiggy', 'zomato', 'ubereats')),
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'accepted', 'preparing', 'ready', 'out_for_delivery', 'delivered', 'cancelled')),
    payment_method TEXT NOT NULL DEFAULT 'online' CHECK (payment_method IN ('online', 'cash', 'aggregator_settled')),
    payment_status TEXT NOT NULL DEFAULT 'paid' CHECK (payment_status IN ('pending', 'paid', 'refunded')),
    subtotal_cents BIGINT NOT NULL DEFAULT 0,
    discount_cents BIGINT NOT NULL DEFAULT 0,
    packaging_fee_cents BIGINT NOT NULL DEFAULT 0,
    delivery_fee_cents BIGINT NOT NULL DEFAULT 0,
    tax_cents BIGINT NOT NULL DEFAULT 0,
    total_cents BIGINT NOT NULL DEFAULT 0,
    platform_commission_pct DOUBLE PRECISION NOT NULL DEFAULT 0,
    platform_commission_cents BIGINT NOT NULL DEFAULT 0,
    net_payout_cents BIGINT NOT NULL DEFAULT 0,
    total_cogs_cents BIGINT NOT NULL DEFAULT 0,
    net_profit_cents BIGINT NOT NULL DEFAULT 0,
    estimated_prep_minutes INTEGER NOT NULL DEFAULT 20,
    cancellation_reason TEXT,
    accepted_at TIMESTAMPTZ,
    preparing_at TIMESTAMPTZ,
    ready_at TIMESTAMPTZ,
    dispatched_at TIMESTAMPTZ,
    delivered_at TIMESTAMPTZ,
    cancelled_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_orders_customer_created ON orders(customer_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_orders_active_kds ON orders(created_at ASC)
    WHERE status IN ('pending', 'accepted', 'preparing', 'ready', 'out_for_delivery');
CREATE INDEX IF NOT EXISTS idx_orders_created_at ON orders(created_at DESC);

CREATE TABLE IF NOT EXISTS order_items (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    order_id UUID NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
    menu_item_id UUID REFERENCES menu_items(id) ON DELETE SET NULL,
    variant_id UUID REFERENCES menu_variants(id) ON DELETE SET NULL,
    item_name TEXT NOT NULL,
    variant_name TEXT NOT NULL,
    quantity INTEGER NOT NULL CHECK (quantity > 0),
    unit_price_cents BIGINT NOT NULL,
    addons_json JSONB NOT NULL DEFAULT '[]',
    line_total_cents BIGINT NOT NULL,
    line_cogs_cents BIGINT NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_order_items_order_id ON order_items(order_id);

CREATE TABLE IF NOT EXISTS order_status_events (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    order_id UUID NOT NULL REFERENCES orders(id) ON DELETE CASCADE,
    status TEXT NOT NULL,
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    actor_user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_order_events_order ON order_status_events(order_id, created_at ASC);

-- 5. Expenses & Kitchen Settings
CREATE TABLE IF NOT EXISTS expenses (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    expense_date DATE NOT NULL,
    category TEXT NOT NULL,
    title TEXT NOT NULL,
    amount_cents BIGINT NOT NULL CHECK (amount_cents >= 0),
    vendor TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_expenses_date ON expenses(expense_date DESC);

CREATE TABLE IF NOT EXISTS kitchen_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    kitchen_name TEXT NOT NULL DEFAULT 'PrepOS Cloud Kitchen',
    is_accepting_orders BOOLEAN NOT NULL DEFAULT TRUE,
    default_prep_minutes INTEGER NOT NULL DEFAULT 20,
    packaging_fee_cents BIGINT NOT NULL DEFAULT 250,
    delivery_fee_cents BIGINT NOT NULL DEFAULT 400,
    tax_rate_bps INTEGER NOT NULL DEFAULT 500,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

INSERT INTO kitchen_settings (id) VALUES (1) ON CONFLICT (id) DO NOTHING;
