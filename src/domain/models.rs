use crate::error::AppResult;
use crate::infra::db::{col, FromPgRow, PgRow};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ingredient {
    pub id: Uuid,
    pub name: String,
    pub category: String,
    pub item_type: String,
    pub purchase_unit: String,
    pub storage_unit: String,
    pub purchase_cost_cents: i64,
    pub purchase_to_storage_ratio: f64,
    pub storage_cost_per_unit_cents: f64,
    pub current_stock: f64,
    pub low_stock_threshold: f64,
    pub is_available: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl FromPgRow for Ingredient {
    fn from_row(row: &PgRow) -> AppResult<Self> {
        Ok(Self {
            id: col(row, 0)?,
            name: col(row, 1)?,
            category: col(row, 2)?,
            item_type: col(row, 3)?,
            purchase_unit: col(row, 4)?,
            storage_unit: col(row, 5)?,
            purchase_cost_cents: col(row, 6)?,
            purchase_to_storage_ratio: col(row, 7)?,
            storage_cost_per_unit_cents: col(row, 8)?,
            current_stock: col(row, 9)?,
            low_stock_threshold: col(row, 10)?,
            is_available: col(row, 11)?,
            created_at: col(row, 12)?,
            updated_at: col(row, 13)?,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryTransaction {
    pub id: Uuid,
    pub ingredient_id: Uuid,
    pub ingredient_name: String,
    pub transaction_type: String,
    pub quantity_delta: f64,
    pub unit: String,
    pub cost_impact_cents: i64,
    pub notes: String,
    pub created_at: DateTime<Utc>,
}

impl FromPgRow for InventoryTransaction {
    fn from_row(row: &PgRow) -> AppResult<Self> {
        Ok(Self {
            id: col(row, 0)?,
            ingredient_id: col(row, 1)?,
            ingredient_name: col(row, 2)?,
            transaction_type: col(row, 3)?,
            quantity_delta: col(row, 4)?,
            unit: col(row, 5)?,
            cost_impact_cents: col(row, 6)?,
            notes: col(row, 7)?,
            created_at: col(row, 8)?,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MenuCategory {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub sort_order: i32,
}

impl FromPgRow for MenuCategory {
    fn from_row(row: &PgRow) -> AppResult<Self> {
        Ok(Self {
            id: col(row, 0)?,
            name: col(row, 1)?,
            slug: col(row, 2)?,
            sort_order: col(row, 3)?,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecipeIngredientDto {
    pub ingredient_id: Uuid,
    pub ingredient_name: String,
    pub storage_unit: String,
    pub quantity_required: f64,
    pub is_essential: bool,
    pub current_stock: f64,
    pub is_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MenuVariantDto {
    pub id: Uuid,
    pub menu_item_id: Uuid,
    pub name: String,
    pub price_direct_cents: i64,
    pub price_aggregator_cents: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calculated_cogs_cents: Option<i64>,
    pub is_default: bool,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub recipe: Vec<RecipeIngredientDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MenuAddonDto {
    pub id: Uuid,
    pub menu_item_id: Uuid,
    pub name: String,
    pub price_cents: i64,
    pub ingredient_id: Option<Uuid>,
    pub quantity_required: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calculated_cogs_cents: Option<i64>,
    pub is_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MenuItemDto {
    pub id: Uuid,
    pub category_id: Uuid,
    pub category_name: String,
    pub category_slug: String,
    pub name: String,
    pub description: String,
    pub image_url: Option<String>,
    pub dietary_tags: Vec<String>,
    pub prep_time_minutes: i32,
    pub is_veg: bool,
    pub is_active: bool,
    pub is_available: bool,
    pub unavailable_reason: Option<String>,
    pub variants: Vec<MenuVariantDto>,
    pub add_ons: Vec<MenuAddonDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderAddonSnapshot {
    pub addon_id: Uuid,
    pub name: String,
    pub price_cents: i64,
    pub cogs_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderItemDto {
    pub id: Uuid,
    pub menu_item_id: Option<Uuid>,
    pub variant_id: Option<Uuid>,
    pub item_name: String,
    pub variant_name: String,
    pub quantity: i32,
    pub unit_price_cents: i64,
    pub add_ons: Vec<OrderAddonSnapshot>,
    pub line_total_cents: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_cogs_cents: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderStatusEventDto {
    pub id: Uuid,
    pub order_id: Uuid,
    pub status: String,
    pub title: String,
    pub description: String,
    pub created_at: DateTime<Utc>,
}

impl FromPgRow for OrderStatusEventDto {
    fn from_row(row: &PgRow) -> AppResult<Self> {
        Ok(Self {
            id: col(row, 0)?,
            order_id: col(row, 1)?,
            status: col(row, 2)?,
            title: col(row, 3)?,
            description: col(row, 4)?,
            created_at: col(row, 5)?,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderDto {
    pub id: Uuid,
    pub order_number: String,
    pub customer_id: Option<Uuid>,
    pub customer_name: String,
    pub customer_email: String,
    pub customer_phone: String,
    pub fulfillment_type: String,
    pub delivery_address: String,
    pub address_details: String,
    pub delivery_lat: Option<f64>,
    pub delivery_lng: Option<f64>,
    pub kitchen_notes: String,
    pub channel: String,
    pub status: String,
    pub payment_method: String,
    pub payment_status: String,
    pub subtotal_cents: i64,
    pub discount_cents: i64,
    pub packaging_fee_cents: i64,
    pub delivery_fee_cents: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform_commission_pct: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform_commission_cents: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub net_payout_cents: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_cogs_cents: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub net_profit_cents: Option<i64>,
    pub estimated_prep_minutes: i32,
    pub cancellation_reason: Option<String>,
    pub accepted_at: Option<DateTime<Utc>>,
    pub preparing_at: Option<DateTime<Utc>>,
    pub ready_at: Option<DateTime<Utc>>,
    pub dispatched_at: Option<DateTime<Utc>>,
    pub delivered_at: Option<DateTime<Utc>>,
    pub cancelled_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub items: Vec<OrderItemDto>,
    pub timeline: Vec<OrderStatusEventDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KitchenSettings {
    pub id: i32,
    pub kitchen_name: String,
    pub is_accepting_orders: bool,
    pub default_prep_minutes: i32,
    pub packaging_fee_cents: i64,
    pub delivery_fee_cents: i64,
    pub tax_rate_bps: i32,
    pub updated_at: DateTime<Utc>,
}

impl FromPgRow for KitchenSettings {
    fn from_row(row: &PgRow) -> AppResult<Self> {
        Ok(Self {
            id: col(row, 0)?,
            kitchen_name: col(row, 1)?,
            is_accepting_orders: col(row, 2)?,
            default_prep_minutes: col(row, 3)?,
            packaging_fee_cents: col(row, 4)?,
            delivery_fee_cents: col(row, 5)?,
            tax_rate_bps: col(row, 6)?,
            updated_at: col(row, 7)?,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Expense {
    pub id: Uuid,
    pub expense_date: NaiveDate,
    pub category: String,
    pub title: String,
    pub amount_cents: i64,
    pub vendor: String,
    pub notes: String,
    pub created_at: DateTime<Utc>,
}

impl FromPgRow for Expense {
    fn from_row(row: &PgRow) -> AppResult<Self> {
        Ok(Self {
            id: col(row, 0)?,
            expense_date: col(row, 1)?,
            category: col(row, 2)?,
            title: col(row, 3)?,
            amount_cents: col(row, 4)?,
            vendor: col(row, 5)?,
            notes: col(row, 6)?,
            created_at: col(row, 7)?,
        })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct KdsBatchItem {
    pub item_name: String,
    pub variant_name: String,
    pub total_quantity: i64,
    pub order_count: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelBreakdown {
    pub channel: String,
    pub orders_count: i64,
    pub gross_sales_cents: i64,
    pub net_payout_cents: i64,
    pub cogs_cents: i64,
    pub net_profit_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DailySalesPoint {
    pub date: String,
    pub orders_count: i64,
    pub revenue_cents: i64,
    pub cogs_cents: i64,
    pub profit_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TopDishStat {
    pub item_name: String,
    pub quantity_sold: i64,
    pub revenue_cents: i64,
    pub cogs_cents: i64,
    pub profit_cents: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SalesAnalyticsReport {
    pub total_orders: i64,
    pub active_orders: i64,
    pub cancelled_orders: i64,
    pub gross_sales_cents: i64,
    pub net_payout_cents: i64,
    pub total_cogs_cents: i64,
    pub total_expenses_cents: i64,
    pub gross_profit_cents: i64,
    pub true_net_profit_cents: i64,
    pub net_margin_pct: f64,
    pub average_order_value_cents: i64,
    pub by_channel: Vec<ChannelBreakdown>,
    pub daily_series: Vec<DailySalesPoint>,
    pub top_dishes: Vec<TopDishStat>,
}
