use crate::app_state::AppState;
use crate::domain::inventory_service::InventoryService;
use crate::domain::models::{
    KdsBatchItem, KitchenSettings, OrderAddonSnapshot, OrderDto, OrderItemDto, OrderStatusEventDto,
};
use crate::error::{AppError, AppResult};
use crate::infra::db::{
    col, pg_exec, pg_fetch_all, pg_fetch_one, pg_fetch_opt, pg_query, pg_query_one, pg_query_opt,
    FromPgRow, PgRow,
};
use crate::infra::mailer::{EmailJob, EmailKind, InvoiceLineItem, OrderInvoiceData};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use tokio_postgres::GenericClient;
use uuid::Uuid;

const ORDER_SELECT_COLS: &str =
    "o.id, o.order_number, o.customer_id, o.customer_name, o.customer_email, o.customer_phone,
    o.fulfillment_type, o.delivery_address, o.address_details, o.delivery_lat, o.delivery_lng,
    o.kitchen_notes, o.channel, o.status,
    o.payment_method, o.payment_status, o.subtotal_cents, o.discount_cents,
    o.packaging_fee_cents, o.delivery_fee_cents, o.tax_cents, o.total_cents,
    o.platform_commission_pct, o.platform_commission_cents, o.net_payout_cents,
    o.total_cogs_cents, o.net_profit_cents, o.estimated_prep_minutes,
    o.cancellation_reason, o.accepted_at, o.preparing_at, o.ready_at,
    o.dispatched_at, o.delivered_at, o.cancelled_at, o.created_at, o.updated_at";

const ORDER_RETURN_COLS: &str =
    "id, order_number, customer_id, customer_name, customer_email, customer_phone,
    fulfillment_type, delivery_address, address_details, delivery_lat, delivery_lng,
    kitchen_notes, channel, status,
    payment_method, payment_status, subtotal_cents, discount_cents,
    packaging_fee_cents, delivery_fee_cents, tax_cents, total_cents,
    platform_commission_pct, platform_commission_cents, net_payout_cents,
    total_cogs_cents, net_profit_cents, estimated_prep_minutes,
    cancellation_reason, accepted_at, preparing_at, ready_at,
    dispatched_at, delivered_at, cancelled_at, created_at, updated_at";

#[derive(Debug, Deserialize, Serialize)]
pub struct OrderItemInput {
    pub menu_item_id: Uuid,
    pub variant_id: Uuid,
    pub quantity: i32,
    #[serde(default)]
    pub addon_ids: Vec<Uuid>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct PlaceOrderRequest {
    #[serde(default = "default_fulfillment")]
    pub fulfillment_type: String,
    #[serde(default)]
    pub delivery_address: String,
    #[serde(default)]
    pub address_details: String,
    pub delivery_lat: Option<f64>,
    pub delivery_lng: Option<f64>,
    #[serde(default)]
    pub kitchen_notes: String,
    #[serde(default = "default_payment_method")]
    pub payment_method: String,
    pub customer_name: Option<String>,
    pub customer_phone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_total_cents: Option<i64>,
    pub items: Vec<OrderItemInput>,
}

#[derive(Debug, Deserialize)]
pub struct PartnerOrderRequest {
    pub channel: String,
    pub customer_name: String,
    #[serde(default)]
    pub customer_phone: String,
    #[serde(default = "default_fulfillment")]
    pub fulfillment_type: String,
    #[serde(default)]
    pub delivery_address: String,
    #[serde(default)]
    pub kitchen_notes: String,
    #[serde(default)]
    pub discount_cents: i64,
    pub platform_commission_pct: Option<f64>,
    pub items: Vec<OrderItemInput>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateOrderStatusRequest {
    pub status: String,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CancelOrderRequest {
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateKitchenSettingsRequest {
    pub kitchen_name: Option<String>,
    pub is_accepting_orders: Option<bool>,
    pub default_prep_minutes: Option<i32>,
    pub packaging_fee_cents: Option<i64>,
    pub delivery_fee_cents: Option<i64>,
    pub tax_rate_bps: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct OrderHistoryQuery {
    pub q: Option<String>,
    pub status: Option<String>,
    pub from: Option<DateTime<Utc>>,
    pub offset: Option<u32>,
    pub limit: Option<u32>,
    pub format: Option<String>,
}

const ORDER_HISTORY_FILTER: &str = r#"
    FROM orders o
    WHERE ($1::text IS NULL OR o.status = $1
           OR ($1 = 'active' AND o.status NOT IN ('delivered', 'cancelled')))
      AND ($2::timestamptz IS NULL OR o.created_at >= $2)
      AND (o.created_at, o.id) < ($3, $4)
      AND ($5::text = '' OR strpos(lower(o.order_number), $5) > 0
           OR strpos(lower(o.customer_name), $5) > 0
           OR strpos(o.customer_phone, $5) > 0
           OR strpos(o.id::text, $5) > 0
           OR EXISTS (
               SELECT 1 FROM order_items oi
               WHERE oi.order_id = o.id AND strpos(lower(oi.item_name), $5) > 0
           ))
    ORDER BY o.created_at DESC, o.id DESC
    LIMIT $6 OFFSET $7
"#;

impl OrderHistoryQuery {
    fn status(&self) -> AppResult<Option<&str>> {
        match self.status.as_deref() {
            Some("all") | None => Ok(None),
            Some(status @ ("active" | "delivered" | "cancelled")) => Ok(Some(status)),
            _ => Err(AppError::BadRequest("Invalid order history status".into())),
        }
    }

    fn search(&self) -> String {
        self.q
            .as_deref()
            .unwrap_or_default()
            .trim()
            .chars()
            .take(200)
            .collect::<String>()
            .to_lowercase()
    }
}

struct HistoryCsvRow {
    id: Uuid,
    order_number: String,
    created_at: DateTime<Utc>,
    status: String,
    channel: String,
    customer_name: String,
    fulfillment_type: String,
    subtotal_cents: i64,
    tax_cents: i64,
    total_cents: i64,
}

impl FromPgRow for HistoryCsvRow {
    fn from_row(row: &PgRow) -> AppResult<Self> {
        Ok(Self {
            id: col(row, 0)?,
            order_number: col(row, 1)?,
            created_at: col(row, 2)?,
            status: col(row, 3)?,
            channel: col(row, 4)?,
            customer_name: col(row, 5)?,
            fulfillment_type: col(row, 6)?,
            subtotal_cents: col(row, 7)?,
            tax_cents: col(row, 8)?,
            total_cents: col(row, 9)?,
        })
    }
}

fn spreadsheet_text(value: &str) -> String {
    let trimmed = value.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    if trimmed.starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠'])
        || value.starts_with(['\t', '\r', '\n'])
    {
        format!("'{value}")
    } else {
        value.to_owned()
    }
}

fn default_fulfillment() -> String {
    "delivery".to_string()
}

fn default_payment_method() -> String {
    "online".to_string()
}

fn default_commission_pct(channel: &str) -> f64 {
    match channel {
        "direct_online" => 2.0,
        "walk_in" => 0.0,
        "swiggy" => 24.0,
        "zomato" => 22.0,
        "ubereats" => 25.0,
        _ => 0.0,
    }
}

struct OrderRow {
    id: Uuid,
    order_number: String,
    customer_id: Option<Uuid>,
    customer_name: String,
    customer_email: String,
    customer_phone: String,
    fulfillment_type: String,
    delivery_address: String,
    address_details: String,
    delivery_lat: Option<f64>,
    delivery_lng: Option<f64>,
    kitchen_notes: String,
    channel: String,
    status: String,
    payment_method: String,
    payment_status: String,
    subtotal_cents: i64,
    discount_cents: i64,
    packaging_fee_cents: i64,
    delivery_fee_cents: i64,
    tax_cents: i64,
    total_cents: i64,
    platform_commission_pct: f64,
    platform_commission_cents: i64,
    net_payout_cents: i64,
    total_cogs_cents: i64,
    net_profit_cents: i64,
    estimated_prep_minutes: i32,
    cancellation_reason: Option<String>,
    accepted_at: Option<DateTime<Utc>>,
    preparing_at: Option<DateTime<Utc>>,
    ready_at: Option<DateTime<Utc>>,
    dispatched_at: Option<DateTime<Utc>>,
    delivered_at: Option<DateTime<Utc>>,
    cancelled_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl FromPgRow for OrderRow {
    fn from_row(row: &PgRow) -> AppResult<Self> {
        Ok(Self {
            id: col(row, 0)?,
            order_number: col(row, 1)?,
            customer_id: col(row, 2)?,
            customer_name: col(row, 3)?,
            customer_email: col(row, 4)?,
            customer_phone: col(row, 5)?,
            fulfillment_type: col(row, 6)?,
            delivery_address: col(row, 7)?,
            address_details: col(row, 8)?,
            delivery_lat: col(row, 9)?,
            delivery_lng: col(row, 10)?,
            kitchen_notes: col(row, 11)?,
            channel: col(row, 12)?,
            status: col(row, 13)?,
            payment_method: col(row, 14)?,
            payment_status: col(row, 15)?,
            subtotal_cents: col(row, 16)?,
            discount_cents: col(row, 17)?,
            packaging_fee_cents: col(row, 18)?,
            delivery_fee_cents: col(row, 19)?,
            tax_cents: col(row, 20)?,
            total_cents: col(row, 21)?,
            platform_commission_pct: col(row, 22)?,
            platform_commission_cents: col(row, 23)?,
            net_payout_cents: col(row, 24)?,
            total_cogs_cents: col(row, 25)?,
            net_profit_cents: col(row, 26)?,
            estimated_prep_minutes: col(row, 27)?,
            cancellation_reason: col(row, 28)?,
            accepted_at: col(row, 29)?,
            preparing_at: col(row, 30)?,
            ready_at: col(row, 31)?,
            dispatched_at: col(row, 32)?,
            delivered_at: col(row, 33)?,
            cancelled_at: col(row, 34)?,
            created_at: col(row, 35)?,
            updated_at: col(row, 36)?,
        })
    }
}

struct OrderItemRow {
    id: Uuid,
    order_id: Uuid,
    menu_item_id: Option<Uuid>,
    variant_id: Option<Uuid>,
    item_name: String,
    variant_name: String,
    quantity: i32,
    unit_price_cents: i64,
    addons_json: serde_json::Value,
    line_total_cents: i64,
    line_cogs_cents: i64,
}

impl FromPgRow for OrderItemRow {
    fn from_row(row: &PgRow) -> AppResult<Self> {
        Ok(Self {
            id: col(row, 0)?,
            order_id: col(row, 1)?,
            menu_item_id: col(row, 2)?,
            variant_id: col(row, 3)?,
            item_name: col(row, 4)?,
            variant_name: col(row, 5)?,
            quantity: col(row, 6)?,
            unit_price_cents: col(row, 7)?,
            addons_json: col(row, 8)?,
            line_total_cents: col(row, 9)?,
            line_cogs_cents: col(row, 10)?,
        })
    }
}

pub struct OrderService;

impl OrderService {
    pub async fn get_settings(state: &AppState) -> AppResult<KitchenSettings> {
        let db = state.db().await?;
        pg_fetch_one::<KitchenSettings>(
            &*db,
            "SELECT id, kitchen_name, is_accepting_orders, default_prep_minutes,
                    packaging_fee_cents, delivery_fee_cents, tax_rate_bps, updated_at
             FROM kitchen_settings WHERE id = 1",
            &[],
        )
        .await
    }

    pub async fn update_settings(
        state: &AppState,
        req: UpdateKitchenSettingsRequest,
    ) -> AppResult<KitchenSettings> {
        let db = state.db().await?;
        let cur = pg_fetch_one::<KitchenSettings>(
            &*db,
            "SELECT id, kitchen_name, is_accepting_orders, default_prep_minutes,
                    packaging_fee_cents, delivery_fee_cents, tax_rate_bps, updated_at
             FROM kitchen_settings WHERE id = 1",
            &[],
        )
        .await?;

        let kitchen_name = req
            .kitchen_name
            .unwrap_or(cur.kitchen_name)
            .trim()
            .to_string();
        let is_accepting = req.is_accepting_orders.unwrap_or(cur.is_accepting_orders);
        let default_prep = req
            .default_prep_minutes
            .unwrap_or(cur.default_prep_minutes)
            .max(5);
        let packaging_fee = req
            .packaging_fee_cents
            .unwrap_or(cur.packaging_fee_cents)
            .max(0);
        let delivery_fee = req
            .delivery_fee_cents
            .unwrap_or(cur.delivery_fee_cents)
            .max(0);
        let tax_rate_bps = req.tax_rate_bps.unwrap_or(cur.tax_rate_bps).clamp(0, 3000);

        pg_fetch_one::<KitchenSettings>(
            &*db,
            "UPDATE kitchen_settings
             SET kitchen_name = $1, is_accepting_orders = $2, default_prep_minutes = $3,
                 packaging_fee_cents = $4, delivery_fee_cents = $5, tax_rate_bps = $6, updated_at = NOW()
             WHERE id = 1
             RETURNING id, kitchen_name, is_accepting_orders, default_prep_minutes,
                       packaging_fee_cents, delivery_fee_cents, tax_rate_bps, updated_at",
            &[
                &kitchen_name,
                &is_accepting,
                &default_prep,
                &packaging_fee,
                &delivery_fee,
                &tax_rate_bps,
            ],
        )
        .await
    }

    pub async fn place_customer_order(
        state: &AppState,
        customer_id: Uuid,
        req: PlaceOrderRequest,
    ) -> AppResult<OrderDto> {
        Self::place_customer_order_with_key(state, customer_id, req, None).await
    }

    pub async fn place_customer_order_with_key(
        state: &AppState,
        customer_id: Uuid,
        req: PlaceOrderRequest,
        key: Option<Uuid>,
    ) -> AppResult<OrderDto> {
        if !matches!(req.fulfillment_type.as_str(), "delivery" | "pickup") {
            return Err(AppError::BadRequest(
                "fulfillment_type must be 'delivery' or 'pickup'".into(),
            ));
        }
        if !matches!(req.payment_method.as_str(), "online" | "cash") {
            return Err(AppError::BadRequest(
                "payment_method must be 'online' or 'cash'".into(),
            ));
        }

        let mut db = state.db().await?;
        let tx = db.transaction().await?;
        if let Some(key) = key {
            let request_bytes = serde_json::to_vec(&req)
                .map_err(|e| AppError::Internal(format!("serialize checkout: {e}")))?;
            let request_hash = Sha256::digest(request_bytes).to_vec();
            let inserted = pg_exec(
                &tx,
                "INSERT INTO order_checkout_keys (customer_id, key, request_hash)
                 VALUES ($1, $2, $3) ON CONFLICT (customer_id, key) DO NOTHING",
                &[&customer_id, &key, &request_hash],
            )
            .await?;
            if inserted == 0 {
                let row = pg_query_one(
                    &tx,
                    "SELECT request_hash, order_id FROM order_checkout_keys
                     WHERE customer_id = $1 AND key = $2",
                    &[&customer_id, &key],
                )
                .await?;
                let original_hash: Vec<u8> = col(&row, 0)?;
                let order_id: Uuid = col(&row, 1)?;
                if original_hash != request_hash {
                    return Err(AppError::Conflict(
                        "Checkout key already used for a different order".into(),
                    ));
                }
                tx.commit().await?;
                drop(db);
                return Self::get_order_authorized(state, order_id, customer_id, "customer").await;
            }
        }

        let profile_row = pg_query_one(
            &tx,
            "SELECT u.full_name, u.email, u.phone,
                    COALESCE(a.map_address, u.default_address) AS map_address,
                    COALESCE(a.address_details, u.address_details) AS address_details,
                    CASE WHEN a.id IS NULL THEN u.default_lat ELSE a.lat END AS lat,
                    CASE WHEN a.id IS NULL THEN u.default_lng ELSE a.lng END AS lng
             FROM users u LEFT JOIN customer_addresses a ON a.user_id = u.id AND a.is_default
             WHERE u.id = $1",
            &[&customer_id],
        )
        .await?;
        let user_full_name: String = col(&profile_row, 0)?;
        let customer_email: String = col(&profile_row, 1)?;
        let user_phone: String = col(&profile_row, 2)?;
        let user_map_address: String = col(&profile_row, 3)?;
        let user_address_details: String = col(&profile_row, 4)?;
        let user_lat: Option<f64> = col(&profile_row, 5)?;
        let user_lng: Option<f64> = col(&profile_row, 6)?;

        let customer_name = req
            .customer_name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(user_full_name);
        let customer_phone = req
            .customer_phone
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(user_phone);
        let use_default_address =
            req.fulfillment_type == "delivery" && req.delivery_address.trim().is_empty();
        let delivery_address = if req.fulfillment_type == "delivery" {
            let addr = if use_default_address {
                user_map_address
            } else {
                req.delivery_address
            };
            if addr.trim().is_empty() {
                return Err(AppError::BadRequest(
                    "Delivery address is required for delivery orders".into(),
                ));
            }
            addr.trim().to_string()
        } else {
            "Self-Pickup at Cloud Kitchen Counter".to_string()
        };

        let order_row = Self::create_order_core(
            &tx,
            key,
            CreateOrderParams {
                actor_user_id: Some(customer_id),
                customer_id: Some(customer_id),
                customer_name,
                customer_email,
                customer_phone,
                fulfillment_type: req.fulfillment_type,
                delivery_address,
                address_details: if use_default_address && req.address_details.trim().is_empty() {
                    user_address_details
                } else {
                    req.address_details.trim().to_string()
                },
                delivery_lat: if use_default_address {
                    user_lat
                } else {
                    req.delivery_lat
                },
                delivery_lng: if use_default_address {
                    user_lng
                } else {
                    req.delivery_lng
                },
                kitchen_notes: req.kitchen_notes,
                channel: "direct_online".to_string(),
                payment_method: req.payment_method,
                discount_cents: 0,
                commission_pct_override: None,
                expected_total_cents: req.expected_total_cents,
                items: req.items,
            },
        )
        .await?;

        tx.commit().await?;
        Self::hydrate_order_with(&*db, order_row, false).await
    }

    pub async fn create_partner_order(
        state: &AppState,
        actor_id: Uuid,
        req: PartnerOrderRequest,
    ) -> AppResult<OrderDto> {
        if !matches!(
            req.channel.as_str(),
            "walk_in" | "swiggy" | "zomato" | "ubereats" | "direct_online"
        ) {
            return Err(AppError::BadRequest("Invalid order channel".into()));
        }
        if req.customer_name.trim().is_empty() {
            return Err(AppError::BadRequest("Customer name is required".into()));
        }

        let payment_method = if matches!(req.channel.as_str(), "swiggy" | "zomato" | "ubereats") {
            "aggregator_settled".to_string()
        } else {
            "online".to_string()
        };

        let mut db = state.db().await?;
        let tx = db.transaction().await?;
        let order_row = Self::create_order_core(
            &tx,
            None,
            CreateOrderParams {
                actor_user_id: Some(actor_id),
                customer_id: None,
                customer_name: req.customer_name.trim().to_string(),
                customer_email: String::new(),
                customer_phone: req.customer_phone.trim().to_string(),
                fulfillment_type: req.fulfillment_type,
                delivery_address: req.delivery_address.trim().to_string(),
                address_details: String::new(),
                delivery_lat: None,
                delivery_lng: None,
                kitchen_notes: req.kitchen_notes.trim().to_string(),
                channel: req.channel,
                payment_method,
                discount_cents: req.discount_cents.max(0),
                commission_pct_override: req.platform_commission_pct,
                expected_total_cents: None,
                items: req.items,
            },
        )
        .await?;

        tx.commit().await?;
        Self::hydrate_order_with(&*db, order_row, true).await
    }

    async fn create_order_core(
        tx: &tokio_postgres::Transaction<'_>,
        checkout_key: Option<Uuid>,
        p: CreateOrderParams,
    ) -> AppResult<OrderRow> {
        if p.items.is_empty() {
            return Err(AppError::BadRequest(
                "Order must contain at least one item".into(),
            ));
        }
        for item in &p.items {
            if item.quantity <= 0 || item.quantity > 50 {
                return Err(AppError::BadRequest(
                    "Item quantity must be between 1 and 50".into(),
                ));
            }
        }

        InventoryService::lock_menu_tx(tx).await?;

        let settings = pg_fetch_one::<KitchenSettings>(
            tx,
            "SELECT id, kitchen_name, is_accepting_orders, default_prep_minutes,
                    packaging_fee_cents, delivery_fee_cents, tax_rate_bps, updated_at
             FROM kitchen_settings WHERE id = 1",
            &[],
        )
        .await?;

        if !settings.is_accepting_orders && p.channel == "direct_online" {
            return Err(AppError::BadRequest(
                "Kitchen is currently paused and not accepting online orders".into(),
            ));
        }

        struct ResolvedLine {
            menu_item_id: Uuid,
            variant_id: Uuid,
            item_name: String,
            variant_name: String,
            quantity: i32,
            unit_price_cents: i64,
            addons: Vec<OrderAddonSnapshot>,
            recipe: Vec<(Uuid, f64, bool)>,
        }

        let is_aggregator = matches!(p.channel.as_str(), "swiggy" | "zomato" | "ubereats");
        let mut resolved_lines = Vec::with_capacity(p.items.len());
        let mut needed_ingredients: BTreeMap<Uuid, f64> = BTreeMap::new();
        let mut max_prep_minutes = settings.default_prep_minutes;

        for item_req in &p.items {
            let vrow = pg_query_opt(
                tx,
                "SELECT m.name, m.is_active, m.is_available, m.prep_time_minutes,
                        v.name AS variant_name, v.price_direct_cents, v.price_aggregator_cents
                 FROM menu_variants v
                 JOIN menu_items m ON m.id = v.menu_item_id
                 WHERE v.id = $1 AND m.id = $2",
                &[&item_req.variant_id, &item_req.menu_item_id],
            )
            .await?
            .ok_or_else(|| AppError::NotFound("Requested menu item or variant not found".into()))?;

            let item_name: String = col(&vrow, 0)?;
            let is_active: bool = col(&vrow, 1)?;
            let is_available: bool = col(&vrow, 2)?;
            let prep_time_minutes: i32 = col(&vrow, 3)?;
            let variant_name: String = col(&vrow, 4)?;
            let price_direct_cents: i64 = col(&vrow, 5)?;
            let price_aggregator_cents: i64 = col(&vrow, 6)?;

            if !is_active || !is_available {
                return Err(AppError::BadRequest(format!(
                    "'{}' is currently unavailable",
                    item_name
                )));
            }

            max_prep_minutes = max_prep_minutes.max(prep_time_minutes);
            let unit_price = if is_aggregator {
                price_aggregator_cents
            } else {
                price_direct_cents
            };

            let recipe_rows = pg_query(
                tx,
                "SELECT ingredient_id, quantity_required, is_essential
                 FROM variant_recipes WHERE variant_id = $1 ORDER BY ingredient_id",
                &[&item_req.variant_id],
            )
            .await?;
            let mut recipe = Vec::with_capacity(recipe_rows.len());
            for r in recipe_rows {
                let ing_id: Uuid = col(&r, 0)?;
                let qty_req: f64 = col(&r, 1)?;
                let essential: bool = col(&r, 2)?;
                if essential {
                    *needed_ingredients.entry(ing_id).or_insert(0.0) +=
                        qty_req * item_req.quantity as f64;
                }
                recipe.push((ing_id, qty_req, essential));
            }

            let mut addons_snap = Vec::new();
            for addon_id in &item_req.addon_ids {
                let arow = pg_query_opt(
                    tx,
                    "SELECT id, name, price_cents, ingredient_id, quantity_required, calculated_cogs_cents, is_available
                     FROM menu_addons
                     WHERE id = $1 AND menu_item_id = $2",
                    &[addon_id, &item_req.menu_item_id],
                )
                .await?
                .ok_or_else(|| AppError::BadRequest("Invalid add-on selected".into()))?;

                let aid: Uuid = col(&arow, 0)?;
                let aname: String = col(&arow, 1)?;
                let aprice: i64 = col(&arow, 2)?;
                let aing_id: Option<Uuid> = col(&arow, 3)?;
                let aqty_req: f64 = col(&arow, 4)?;
                let acogs: i64 = col(&arow, 5)?;
                let aavail: bool = col(&arow, 6)?;

                if !aavail {
                    return Err(AppError::BadRequest(format!(
                        "Add-on '{}' is currently out of stock",
                        aname
                    )));
                }
                if let Some(ing_id) = aing_id {
                    if aqty_req > 0.0 {
                        *needed_ingredients.entry(ing_id).or_insert(0.0) +=
                            aqty_req * item_req.quantity as f64;
                    }
                }
                addons_snap.push(OrderAddonSnapshot {
                    addon_id: aid,
                    name: aname,
                    price_cents: aprice,
                    cogs_cents: acogs,
                });
            }

            resolved_lines.push(ResolvedLine {
                menu_item_id: item_req.menu_item_id,
                variant_id: item_req.variant_id,
                item_name,
                variant_name,
                quantity: item_req.quantity,
                unit_price_cents: unit_price,
                addons: addons_snap,
                recipe,
            });
        }

        // Reserve required stock first. Optional lines may only use the stock left over.
        let ingredient_ids: BTreeSet<_> = needed_ingredients
            .keys()
            .copied()
            .chain(
                resolved_lines
                    .iter()
                    .flat_map(|line| line.recipe.iter().map(|(id, _, _)| *id)),
            )
            .collect();
        let mut locked_ing_info: HashMap<Uuid, (String, String, f64, f64, bool)> = HashMap::new();
        for ing_id in &ingredient_ids {
            let row = pg_query_one(
                tx,
                "SELECT name, storage_unit, current_stock, storage_cost_per_unit_cents, is_available
                 FROM ingredients
                 WHERE id = $1
                 FOR UPDATE",
                &[ing_id],
            )
            .await?;
            let ing: (String, String, f64, f64, bool) = (
                col(&row, 0)?,
                col(&row, 1)?,
                col(&row, 2)?,
                col(&row, 3)?,
                col(&row, 4)?,
            );

            if let Some(required_qty) = needed_ingredients.get(ing_id) {
                if !ing.4 || ing.2 + 1e-6 < *required_qty {
                    return Err(AppError::BadRequest(format!(
                        "Insufficient stock for '{}' (needed {:.2} {}, available {:.2} {})",
                        ing.0, required_qty, ing.1, ing.2, ing.1
                    )));
                }
            }
            locked_ing_info.insert(*ing_id, ing);
        }

        let mut subtotal_cents: i64 = 0;
        let mut total_cogs_cents: i64 = 0;
        let mut line_payloads = Vec::with_capacity(resolved_lines.len());
        let mut omitted = Vec::new();

        for line in resolved_lines {
            let addons_price_each: i64 = line.addons.iter().map(|a| a.price_cents).sum();
            let addons_cogs_each: i64 = line.addons.iter().map(|a| a.cogs_cents).sum();

            let mut recipe_cost = 0.0;
            for (id, quantity, essential) in line.recipe {
                let (name, _, stock, unit_cost, available) = &locked_ing_info[&id];
                if !essential {
                    let needed = needed_ingredients.entry(id).or_default();
                    let additional = quantity * f64::from(line.quantity);
                    if !available || *needed + additional > stock + 1e-6 {
                        omitted.push(format!("{} ({} × {})", name, line.quantity, line.item_name));
                        continue;
                    }
                    *needed += additional;
                }
                recipe_cost += quantity * unit_cost;
            }

            let line_total = (line.unit_price_cents + addons_price_each) * line.quantity as i64;
            let line_cogs = (recipe_cost.round() as i64 + addons_cogs_each) * line.quantity as i64;

            subtotal_cents += line_total;
            total_cogs_cents += line_cogs;

            line_payloads.push((
                line.menu_item_id,
                line.variant_id,
                line.item_name,
                line.variant_name,
                line.quantity,
                line.unit_price_cents,
                serde_json::to_value(&line.addons).unwrap_or_else(|_| serde_json::json!([])),
                line_total,
                line_cogs,
            ));
        }

        needed_ingredients.retain(|_, quantity| *quantity > 0.0);
        let kitchen_notes = if omitted.is_empty() {
            p.kitchen_notes
        } else {
            format!(
                "{}\nOptional ingredients unavailable: {}",
                p.kitchen_notes,
                omitted.join(", ")
            )
            .trim_start()
            .to_owned()
        };
        let discount_cents = p.discount_cents.min(subtotal_cents);
        let billable = (subtotal_cents - discount_cents).max(0);
        let packaging_fee_cents = if p.channel == "walk_in" {
            0
        } else {
            settings.packaging_fee_cents
        };
        let delivery_fee_cents = if p.fulfillment_type == "delivery" && p.channel == "direct_online"
        {
            settings.delivery_fee_cents
        } else {
            0
        };
        let tax_cents = ((billable as i128 * settings.tax_rate_bps as i128) / 10_000) as i64;
        let total_cents = billable + packaging_fee_cents + delivery_fee_cents + tax_cents;
        if p.expected_total_cents
            .is_some_and(|expected| expected != total_cents)
        {
            return Err(AppError::CheckoutPriceChanged);
        }

        let commission_pct = p
            .commission_pct_override
            .unwrap_or_else(|| default_commission_pct(&p.channel));
        let platform_commission_cents =
            ((billable as f64) * (commission_pct / 100.0)).round() as i64;
        let net_payout_cents = total_cents - platform_commission_cents - tax_cents;
        let net_profit_cents = net_payout_cents - total_cogs_cents;

        let seq_row = pg_query_one(tx, "SELECT nextval('order_number_seq')", &[]).await?;
        let seq_num: i64 = col(&seq_row, 0)?;
        let order_number = format!("KTC-{}", seq_num);

        let payment_status = if p.payment_method == "cash" {
            "pending"
        } else {
            "paid"
        };

        let insert_order_sql = format!(
            "INSERT INTO orders (
                order_number, customer_id, customer_name, customer_email, customer_phone,
                fulfillment_type, delivery_address, address_details, delivery_lat, delivery_lng,
                kitchen_notes, channel, status,
                payment_method, payment_status, subtotal_cents, discount_cents,
                packaging_fee_cents, delivery_fee_cents, tax_cents, total_cents,
                platform_commission_pct, platform_commission_cents, net_payout_cents,
                total_cogs_cents, net_profit_cents, estimated_prep_minutes
             )
             VALUES (
                $1, $2, $3, $4, $5,
                $6, $7, $8, $9, $10,
                $11, $12, 'pending',
                $13, $14, $15, $16,
                $17, $18, $19, $20,
                $21, $22, $23,
                $24, $25, $26
             )
             RETURNING {ORDER_RETURN_COLS}"
        );
        let order_row = pg_fetch_one::<OrderRow>(
            tx,
            &insert_order_sql,
            &[
                &order_number,
                &p.customer_id,
                &p.customer_name,
                &p.customer_email,
                &p.customer_phone,
                &p.fulfillment_type,
                &p.delivery_address,
                &p.address_details,
                &p.delivery_lat,
                &p.delivery_lng,
                &kitchen_notes,
                &p.channel,
                &p.payment_method,
                &payment_status,
                &subtotal_cents,
                &discount_cents,
                &packaging_fee_cents,
                &delivery_fee_cents,
                &tax_cents,
                &total_cents,
                &commission_pct,
                &platform_commission_cents,
                &net_payout_cents,
                &total_cogs_cents,
                &net_profit_cents,
                &max_prep_minutes,
            ],
        )
        .await?;

        for (mid, vid, iname, vname, qty, uprice, addons_json, ltotal, lcogs) in line_payloads {
            pg_exec(
                tx,
                "INSERT INTO order_items (
                    order_id, menu_item_id, variant_id, item_name, variant_name,
                    quantity, unit_price_cents, addons_json, line_total_cents, line_cogs_cents
                 )
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
                &[
                    &order_row.id,
                    &mid,
                    &vid,
                    &iname,
                    &vname,
                    &qty,
                    &uprice,
                    &addons_json,
                    &ltotal,
                    &lcogs,
                ],
            )
            .await?;
        }

        let changed_ingredients: Vec<_> = needed_ingredients.keys().copied().collect();
        for (ing_id, qty_used) in needed_ingredients {
            let (_, unit, cur_stock, unit_cost, _) = &locked_ing_info[&ing_id];
            let qty_used = qty_used.min(*cur_stock);
            let next_stock = cur_stock - qty_used;
            let neg_delta = -qty_used;
            let cost_impact = -(qty_used * unit_cost).round() as i64;
            let notes = format!("Deducted for order {}", order_row.order_number);

            pg_exec(
                tx,
                "UPDATE ingredients SET current_stock = $1, updated_at = NOW() WHERE id = $2",
                &[&next_stock, &ing_id],
            )
            .await?;

            pg_exec(
                tx,
                "INSERT INTO inventory_transactions (
                    ingredient_id, actor_user_id, order_id, transaction_type,
                    quantity_delta, unit, cost_impact_cents, notes
                 )
                 VALUES ($1, $2, $3, 'order_deduction', $4, $5, $6, $7)",
                &[
                    &ing_id,
                    &p.actor_user_id,
                    &order_row.id,
                    &neg_delta,
                    unit,
                    &cost_impact,
                    &notes,
                ],
            )
            .await?;
        }

        let initial_title = "Order Placed";
        let initial_desc = format!(
            "Order {} received and queued for kitchen confirmation.",
            order_row.order_number
        );
        pg_exec(
            tx,
            "INSERT INTO order_status_events (order_id, status, title, description, actor_user_id)
             VALUES ($1, 'pending', $2, $3, $4)",
            &[
                &order_row.id,
                &initial_title,
                &initial_desc,
                &p.actor_user_id,
            ],
        )
        .await?;

        if let Some(key) = checkout_key {
            pg_exec(
                tx,
                "UPDATE order_checkout_keys SET order_id = $1 WHERE customer_id = $2 AND key = $3",
                &[&order_row.id, &p.customer_id, &key],
            )
            .await?;
        }
        InventoryService::sync_menu_for_ingredients_tx(tx, &changed_ingredients).await?;
        Ok(order_row)
    }

    pub async fn list_customer_orders(
        state: &AppState,
        customer_id: Uuid,
    ) -> AppResult<Vec<OrderDto>> {
        let db = state.db().await?;
        let sql = format!(
            "SELECT {ORDER_SELECT_COLS}
             FROM orders o
             WHERE o.customer_id = $1
             ORDER BY o.created_at DESC
             LIMIT 50"
        );
        let rows = pg_fetch_all::<OrderRow>(&*db, &sql, &[&customer_id]).await?;
        Self::hydrate_orders_with(&*db, rows, false).await
    }

    pub async fn list_kitchen_orders(
        state: &AppState,
        status: Option<&str>,
    ) -> AppResult<Vec<OrderDto>> {
        let db = state.db().await?;
        let rows = if let Some(st) = status.filter(|s| !s.is_empty() && *s != "all") {
            let sql = format!(
                "SELECT {ORDER_SELECT_COLS}
                 FROM orders o
                 WHERE o.status = $1
                 ORDER BY o.created_at ASC
                 LIMIT 100"
            );
            pg_fetch_all::<OrderRow>(&*db, &sql, &[&st]).await?
        } else {
            let sql = format!(
                "SELECT {ORDER_SELECT_COLS}
                 FROM orders o
                 ORDER BY
                     CASE WHEN o.status IN ('pending','accepted','preparing','ready','out_for_delivery') THEN 0 ELSE 1 END ASC,
                     o.created_at DESC
                 LIMIT 120"
            );
            pg_fetch_all::<OrderRow>(&*db, &sql, &[]).await?
        };

        Self::hydrate_orders_with(&*db, rows, true).await
    }

    pub async fn list_order_history(
        state: &AppState,
        query: &OrderHistoryQuery,
    ) -> AppResult<(Vec<OrderDto>, bool)> {
        let limit = query.limit.unwrap_or(30).clamp(1, 100);
        let status = query.status()?;
        let search = query.search();
        let now = Utc::now();
        let max_id = Uuid::max();
        let fetch_limit = i64::from(limit) + 1;
        let offset = i64::from(query.offset.unwrap_or_default());

        let db = state.db().await?;
        let sql = format!("SELECT {ORDER_SELECT_COLS} {ORDER_HISTORY_FILTER}");
        let mut rows = pg_fetch_all::<OrderRow>(
            &*db,
            &sql,
            &[
                &status,
                &query.from,
                &now,
                &max_id,
                &search,
                &fetch_limit,
                &offset,
            ],
        )
        .await?;
        let has_more = rows.len() > limit as usize;
        rows.truncate(limit as usize);
        Ok((Self::hydrate_orders_with(&*db, rows, true).await?, has_more))
    }

    pub async fn export_order_history_csv(
        state: &AppState,
        query: &OrderHistoryQuery,
    ) -> AppResult<Vec<u8>> {
        let status = query.status()?;
        let search = query.search();
        let mut before = Utc::now();
        let mut id = Uuid::max();

        let mut writer = csv::Writer::from_writer(Vec::new());
        let csv_error = |e: csv::Error| AppError::Internal(format!("write order CSV: {e}"));
        writer
            .write_record([
                "Order Number",
                "Created At",
                "Status",
                "Channel",
                "Customer",
                "Fulfillment",
                "Subtotal",
                "Tax",
                "Total",
            ])
            .map_err(csv_error)?;

        let sql = format!(
            "SELECT o.id, o.order_number, o.created_at, o.status, o.channel, o.customer_name,
                    o.fulfillment_type, o.subtotal_cents, o.tax_cents, o.total_cents {ORDER_HISTORY_FILTER}"
        );
        let money = |cents: i64| {
            let sign = if cents < 0 { "-" } else { "" };
            let amount = cents.unsigned_abs();
            format!("{sign}{}.{:02}", amount / 100, amount % 100)
        };

        let db = state.db().await?;
        for _ in 0..25 {
            let rows = pg_fetch_all::<HistoryCsvRow>(
                &*db,
                &sql,
                &[
                    &status,
                    &query.from,
                    &before,
                    &id,
                    &search,
                    &200_i64,
                    &0_i64,
                ],
            )
            .await?;
            if rows.is_empty() {
                break;
            }
            if let Some(last) = rows.last() {
                before = last.created_at;
                id = last.id;
            }
            let finished = rows.len() < 200;
            for row in rows {
                writer
                    .write_record([
                        row.order_number,
                        row.created_at.to_rfc3339(),
                        row.status,
                        row.channel,
                        spreadsheet_text(&row.customer_name),
                        row.fulfillment_type,
                        money(row.subtotal_cents),
                        money(row.tax_cents),
                        money(row.total_cents),
                    ])
                    .map_err(csv_error)?;
            }
            if finished {
                break;
            }
        }

        writer
            .into_inner()
            .map_err(|e| AppError::Internal(format!("finish order CSV: {e}")))
    }

    pub async fn get_order_authorized(
        state: &AppState,
        order_id: Uuid,
        requester_id: Uuid,
        requester_role: &str,
    ) -> AppResult<OrderDto> {
        let db = state.db().await?;
        let sql = format!("SELECT {ORDER_SELECT_COLS} FROM orders o WHERE o.id = $1");
        let row = pg_fetch_opt::<OrderRow>(&*db, &sql, &[&order_id])
            .await?
            .ok_or_else(|| AppError::NotFound("Order not found".into()))?;

        let is_staff = requester_role == "kitchen_staff" || requester_role == "admin";
        if !is_staff && row.customer_id != Some(requester_id) {
            return Err(AppError::Forbidden(
                "You are not authorized to view this order".into(),
            ));
        }

        Self::hydrate_order_with(&*db, row, is_staff).await
    }

    pub async fn advance_status(
        state: &AppState,
        actor_id: Uuid,
        order_id: Uuid,
        req: UpdateOrderStatusRequest,
    ) -> AppResult<OrderDto> {
        let target = req.status.trim().to_string();
        if target == "cancelled" {
            return Self::cancel_order(
                state,
                actor_id,
                "admin",
                order_id,
                req.note.unwrap_or_else(|| "Cancelled by kitchen".into()),
            )
            .await;
        }

        let dto = {
            let mut db = state.db().await?;
            let tx = db.transaction().await?;
            let lock_sql =
                format!("SELECT {ORDER_SELECT_COLS} FROM orders o WHERE o.id = $1 FOR UPDATE");
            let current = pg_fetch_opt::<OrderRow>(&tx, &lock_sql, &[&order_id])
                .await?
                .ok_or_else(|| AppError::NotFound("Order not found".into()))?;

            if current.status == "cancelled" || current.status == "delivered" {
                return Err(AppError::BadRequest(format!(
                    "Cannot transition order from terminal status '{}'",
                    current.status
                )));
            }

            let valid = matches!(
                (current.status.as_str(), target.as_str()),
                ("pending", "accepted")
                    | ("pending", "preparing")
                    | ("accepted", "preparing")
                    | ("preparing", "ready")
                    | ("ready", "out_for_delivery")
                    | ("ready", "delivered")
                    | ("out_for_delivery", "delivered")
            );
            if !valid {
                return Err(AppError::BadRequest(format!(
                    "Invalid order status transition '{}' -> '{}'",
                    current.status, target
                )));
            }

            let (title, default_desc) = match (current.status.as_str(), target.as_str()) {
                (_, "accepted") => (
                    "Order Accepted",
                    "Kitchen confirmed your order and assigned a station.",
                ),
                ("pending", "preparing") => (
                    "Order Accepted & Preparing",
                    "Kitchen accepted your order and started cooking fresh.",
                ),
                (_, "preparing") => (
                    "Preparing Your Meal",
                    "Chefs are firing your dishes fresh in the kitchen.",
                ),
                (_, "ready") => (
                    "Packed & Quality Checked",
                    "Your order is sealed, labeled, and ready for handoff.",
                ),
                (_, "out_for_delivery") => (
                    "Out for Delivery",
                    "Rider has picked up your order and is on the way.",
                ),
                (_, "delivered") => (
                    "Delivered",
                    "Order completed and handed over. Enjoy your meal!",
                ),
                _ => unreachable!(),
            };
            let description = req
                .note
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| default_desc.to_string());

            let payment_status = if target == "delivered" {
                "paid"
            } else {
                current.payment_status.as_str()
            };

            let update_sql = format!(
                "UPDATE orders
                 SET status = $1,
                     payment_status = $2,
                     accepted_at = CASE WHEN $1 IN ('accepted', 'preparing') THEN COALESCE(accepted_at, NOW()) ELSE accepted_at END,
                     preparing_at = CASE WHEN $1 = 'preparing' THEN COALESCE(preparing_at, NOW()) ELSE preparing_at END,
                     ready_at = CASE WHEN $1 = 'ready' THEN COALESCE(ready_at, NOW()) ELSE ready_at END,
                     dispatched_at = CASE WHEN $1 = 'out_for_delivery' THEN COALESCE(dispatched_at, NOW()) ELSE dispatched_at END,
                     delivered_at = CASE WHEN $1 = 'delivered' THEN COALESCE(delivered_at, NOW()) ELSE delivered_at END,
                     updated_at = NOW()
                 WHERE id = $3
                 RETURNING {ORDER_RETURN_COLS}"
            );
            let updated =
                pg_fetch_one::<OrderRow>(&tx, &update_sql, &[&target, &payment_status, &order_id])
                    .await?;

            pg_exec(
                &tx,
                "INSERT INTO order_status_events (order_id, status, title, description, actor_user_id)
                 VALUES ($1, $2, $3, $4, $5)",
                &[&order_id, &target, &title, &description, &actor_id],
            )
            .await?;

            tx.commit().await?;
            Self::hydrate_order_with(&*db, updated, true).await?
        };

        // Send a single complete summary & invoice email only when the order is delivered.
        if target == "delivered" && !dto.customer_email.is_empty() {
            let fmt_cents = |c: i64| format!("₹{:.2}", c as f64 / 100.0);
            let full_address = if dto.address_details.is_empty() {
                dto.delivery_address.clone()
            } else {
                format!("{}, {}", dto.address_details, dto.delivery_address)
            };
            let invoice_items = dto
                .items
                .iter()
                .map(|i| InvoiceLineItem {
                    item_name: i.item_name.clone(),
                    variant_name: i.variant_name.clone(),
                    addons_text: i
                        .add_ons
                        .iter()
                        .map(|a| a.name.clone())
                        .collect::<Vec<_>>()
                        .join(", "),
                    quantity: i.quantity,
                    line_total_formatted: fmt_cents(i.line_total_cents),
                })
                .collect();

            if let Err(err) = state
                .mailer
                .enqueue(EmailJob {
                    to_email: dto.customer_email.clone(),
                    kind: EmailKind::OrderInvoice(Box::new(OrderInvoiceData {
                        customer_name: dto.customer_name.clone(),
                        order_number: dto.order_number.clone(),
                        delivered_at: dto
                            .delivered_at
                            .unwrap_or_else(Utc::now)
                            .format("%Y-%m-%d %H:%M UTC")
                            .to_string(),
                        delivery_address: full_address,
                        payment_method: dto.payment_method.clone(),
                        payment_status: dto.payment_status.clone(),
                        items: invoice_items,
                        subtotal_formatted: fmt_cents(dto.subtotal_cents),
                        discount_formatted: if dto.discount_cents > 0 {
                            Some(fmt_cents(dto.discount_cents))
                        } else {
                            None
                        },
                        packaging_formatted: fmt_cents(dto.packaging_fee_cents),
                        delivery_formatted: fmt_cents(dto.delivery_fee_cents),
                        tax_formatted: fmt_cents(dto.tax_cents),
                        total_formatted: fmt_cents(dto.total_cents),
                        tracking_url: format!("{}/orders/{}", state.config.public_app_url, dto.id),
                    })),
                })
                .await
            {
                worker::console_error!(
                    "{}",
                    serde_json::json!({
                        "event": "invoice_email_queue_failed",
                        "order_id": dto.id.to_string(),
                        "error": err.to_string()
                    })
                );
            }
        }

        Ok(dto)
    }

    pub async fn cancel_order(
        state: &AppState,
        requester_id: Uuid,
        requester_role: &str,
        order_id: Uuid,
        reason: String,
    ) -> AppResult<OrderDto> {
        let is_staff = requester_role == "kitchen_staff" || requester_role == "admin";
        let mut db = state.db().await?;
        let tx = db.transaction().await?;
        InventoryService::lock_menu_tx(&tx).await?;

        let lock_sql =
            format!("SELECT {ORDER_SELECT_COLS} FROM orders o WHERE o.id = $1 FOR UPDATE");
        let current = pg_fetch_opt::<OrderRow>(&tx, &lock_sql, &[&order_id])
            .await?
            .ok_or_else(|| AppError::NotFound("Order not found".into()))?;

        if !is_staff && current.customer_id != Some(requester_id) {
            return Err(AppError::Forbidden(
                "You cannot cancel another customer's order".into(),
            ));
        }

        if current.status == "cancelled" || current.status == "delivered" {
            return Err(AppError::BadRequest(format!(
                "Order is already '{}'",
                current.status
            )));
        }

        if !is_staff && !matches!(current.status.as_str(), "pending" | "accepted") {
            return Err(AppError::BadRequest(
                "Order is already being prepared and can only be cancelled by kitchen staff".into(),
            ));
        }

        // Restore all deducted inventory atomically
        let deduction_rows = pg_query(
            &tx,
            "SELECT ingredient_id, ABS(quantity_delta), unit, ABS(cost_impact_cents)
             FROM inventory_transactions
             WHERE order_id = $1 AND transaction_type = 'order_deduction'
             ORDER BY ingredient_id ASC",
            &[&order_id],
        )
        .await?;

        let mut changed_ingredients = Vec::with_capacity(deduction_rows.len());
        let restore_note = format!("Restored on cancellation of {}", current.order_number);
        for d in deduction_rows {
            let ing_id: Uuid = col(&d, 0)?;
            let qty_restore: f64 = col(&d, 1)?;
            let unit: String = col(&d, 2)?;
            let cost_restore: i64 = col(&d, 3)?;
            changed_ingredients.push(ing_id);

            pg_exec(
                &tx,
                "UPDATE ingredients SET current_stock = current_stock + $1, updated_at = NOW() WHERE id = $2",
                &[&qty_restore, &ing_id],
            )
            .await?;

            pg_exec(
                &tx,
                "INSERT INTO inventory_transactions (
                    ingredient_id, actor_user_id, order_id, transaction_type,
                    quantity_delta, unit, cost_impact_cents, notes
                 )
                 VALUES ($1, $2, $3, 'order_restore', $4, $5, $6, $7)",
                &[
                    &ing_id,
                    &requester_id,
                    &order_id,
                    &qty_restore,
                    &unit,
                    &cost_restore,
                    &restore_note,
                ],
            )
            .await?;
        }

        let clean_reason = if reason.trim().is_empty() {
            "Order cancelled".to_string()
        } else {
            reason.trim().to_string()
        };

        let next_payment_status = if current.payment_status == "paid" {
            "refunded"
        } else {
            current.payment_status.as_str()
        };

        let update_sql = format!(
            "UPDATE orders
             SET status = 'cancelled', payment_status = $1, cancellation_reason = $2,
                 cancelled_at = NOW(), updated_at = NOW()
             WHERE id = $3
             RETURNING {ORDER_RETURN_COLS}"
        );
        let updated = pg_fetch_one::<OrderRow>(
            &tx,
            &update_sql,
            &[&next_payment_status, &clean_reason, &order_id],
        )
        .await?;

        let desc = format!("Cancelled: {}. Inventory restored.", clean_reason);
        pg_exec(
            &tx,
            "INSERT INTO order_status_events (order_id, status, title, description, actor_user_id)
             VALUES ($1, 'cancelled', 'Order Cancelled', $2, $3)",
            &[&order_id, &desc, &requester_id],
        )
        .await?;

        InventoryService::sync_menu_for_ingredients_tx(&tx, &changed_ingredients).await?;
        tx.commit().await?;

        Self::hydrate_order_with(&*db, updated, is_staff).await
    }

    pub async fn kds_batch_summary(state: &AppState) -> AppResult<Vec<KdsBatchItem>> {
        let db = state.db().await?;
        let rows = pg_query(
            &*db,
            "SELECT oi.item_name, oi.variant_name,
                    COALESCE(SUM(oi.quantity), 0)::BIGINT AS total_qty,
                    COUNT(DISTINCT o.id)::BIGINT AS order_cnt
             FROM order_items oi
             JOIN orders o ON o.id = oi.order_id
             WHERE o.status IN ('pending', 'accepted', 'preparing')
             GROUP BY oi.item_name, oi.variant_name
             ORDER BY total_qty DESC, oi.item_name ASC",
            &[],
        )
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(KdsBatchItem {
                item_name: col(&r, 0)?,
                variant_name: col(&r, 1)?,
                total_quantity: col(&r, 2)?,
                order_count: col(&r, 3)?,
            });
        }
        Ok(out)
    }

    async fn hydrate_order_with(
        db: &impl GenericClient,
        row: OrderRow,
        include_internal_finance: bool,
    ) -> AppResult<OrderDto> {
        let mut list = Self::hydrate_orders_with(db, vec![row], include_internal_finance).await?;
        Ok(list.remove(0))
    }

    async fn hydrate_orders_with(
        db: &impl GenericClient,
        rows: Vec<OrderRow>,
        include_internal_finance: bool,
    ) -> AppResult<Vec<OrderDto>> {
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let order_ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();

        let item_rows = pg_fetch_all::<OrderItemRow>(
            db,
            "SELECT id, order_id, menu_item_id, variant_id, item_name, variant_name,
                    quantity, unit_price_cents, addons_json, line_total_cents, line_cogs_cents
             FROM order_items
             WHERE order_id = ANY($1)",
            &[&order_ids],
        )
        .await?;

        let event_rows = pg_fetch_all::<OrderStatusEventDto>(
            db,
            "SELECT id, order_id, status, title, description, created_at
             FROM order_status_events
             WHERE order_id = ANY($1)
             ORDER BY created_at ASC",
            &[&order_ids],
        )
        .await?;

        let mut items_map: HashMap<Uuid, Vec<OrderItemDto>> = HashMap::new();
        for ir in item_rows {
            let addons: Vec<OrderAddonSnapshot> =
                serde_json::from_value(ir.addons_json).unwrap_or_default();
            items_map
                .entry(ir.order_id)
                .or_default()
                .push(OrderItemDto {
                    id: ir.id,
                    menu_item_id: ir.menu_item_id,
                    variant_id: ir.variant_id,
                    item_name: ir.item_name,
                    variant_name: ir.variant_name,
                    quantity: ir.quantity,
                    unit_price_cents: ir.unit_price_cents,
                    add_ons: addons,
                    line_total_cents: ir.line_total_cents,
                    line_cogs_cents: if include_internal_finance {
                        Some(ir.line_cogs_cents)
                    } else {
                        None
                    },
                });
        }

        let mut events_map: HashMap<Uuid, Vec<OrderStatusEventDto>> = HashMap::new();
        for ev in event_rows {
            events_map.entry(ev.order_id).or_default().push(ev);
        }

        Ok(rows
            .into_iter()
            .map(|r| OrderDto {
                id: r.id,
                order_number: r.order_number,
                customer_id: r.customer_id,
                customer_name: r.customer_name,
                customer_email: r.customer_email,
                customer_phone: r.customer_phone,
                fulfillment_type: r.fulfillment_type,
                delivery_address: r.delivery_address,
                address_details: r.address_details,
                delivery_lat: r.delivery_lat,
                delivery_lng: r.delivery_lng,
                kitchen_notes: r.kitchen_notes,
                channel: r.channel,
                status: r.status,
                payment_method: r.payment_method,
                payment_status: r.payment_status,
                subtotal_cents: r.subtotal_cents,
                discount_cents: r.discount_cents,
                packaging_fee_cents: r.packaging_fee_cents,
                delivery_fee_cents: r.delivery_fee_cents,
                tax_cents: r.tax_cents,
                total_cents: r.total_cents,
                platform_commission_pct: if include_internal_finance {
                    Some(r.platform_commission_pct)
                } else {
                    None
                },
                platform_commission_cents: if include_internal_finance {
                    Some(r.platform_commission_cents)
                } else {
                    None
                },
                net_payout_cents: if include_internal_finance {
                    Some(r.net_payout_cents)
                } else {
                    None
                },
                total_cogs_cents: if include_internal_finance {
                    Some(r.total_cogs_cents)
                } else {
                    None
                },
                net_profit_cents: if include_internal_finance {
                    Some(r.net_profit_cents)
                } else {
                    None
                },
                estimated_prep_minutes: r.estimated_prep_minutes,
                cancellation_reason: r.cancellation_reason,
                accepted_at: r.accepted_at,
                preparing_at: r.preparing_at,
                ready_at: r.ready_at,
                dispatched_at: r.dispatched_at,
                delivered_at: r.delivered_at,
                cancelled_at: r.cancelled_at,
                created_at: r.created_at,
                updated_at: r.updated_at,
                items: items_map.remove(&r.id).unwrap_or_default(),
                timeline: events_map.remove(&r.id).unwrap_or_default(),
            })
            .collect())
    }
}

struct CreateOrderParams {
    actor_user_id: Option<Uuid>,
    customer_id: Option<Uuid>,
    customer_name: String,
    customer_email: String,
    customer_phone: String,
    fulfillment_type: String,
    delivery_address: String,
    address_details: String,
    delivery_lat: Option<f64>,
    delivery_lng: Option<f64>,
    kitchen_notes: String,
    channel: String,
    payment_method: String,
    discount_cents: i64,
    commission_pct_override: Option<f64>,
    expected_total_cents: Option<i64>,
    items: Vec<OrderItemInput>,
}
