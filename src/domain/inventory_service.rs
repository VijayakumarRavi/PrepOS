use crate::domain::models::{Ingredient, InventoryTransaction};
use crate::error::{AppError, AppResult};
use crate::infra::db::{
    col, pg_exec, pg_fetch_all, pg_fetch_one, pg_fetch_opt, pg_query, GenericClient, PgClient,
};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateIngredientRequest {
    pub name: String,
    pub category: String,
    #[serde(default = "default_item_type")]
    pub item_type: String,
    pub purchase_unit: String,
    pub storage_unit: String,
    pub purchase_cost_cents: i64,
    pub purchase_to_storage_ratio: f64,
    pub current_stock: f64,
    pub low_stock_threshold: f64,
    #[serde(default = "default_true")]
    pub is_available: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateIngredientRequest {
    pub name: Option<String>,
    pub category: Option<String>,
    pub item_type: Option<String>,
    pub purchase_unit: Option<String>,
    pub storage_unit: Option<String>,
    pub purchase_cost_cents: Option<i64>,
    pub purchase_to_storage_ratio: Option<f64>,
    pub current_stock: Option<f64>,
    pub low_stock_threshold: Option<f64>,
    pub is_available: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct AdjustStockRequest {
    pub delta: f64,
    pub transaction_type: String,
    #[serde(default)]
    pub notes: String,
}

fn default_item_type() -> String {
    "ingredient".to_string()
}

fn default_true() -> bool {
    true
}

pub struct InventoryService;

impl InventoryService {
    pub async fn list(db: &PgClient) -> AppResult<Vec<Ingredient>> {
        pg_fetch_all(
            db,
            r#"
            SELECT id, name, category, item_type, purchase_unit, storage_unit,
                   purchase_cost_cents, purchase_to_storage_ratio, storage_cost_per_unit_cents,
                   current_stock, low_stock_threshold, is_available, created_at, updated_at
            FROM ingredients
            ORDER BY category ASC, name ASC
            "#,
            &[],
        )
        .await
    }

    pub async fn list_low_stock(db: &PgClient) -> AppResult<Vec<Ingredient>> {
        pg_fetch_all(
            db,
            r#"
            SELECT id, name, category, item_type, purchase_unit, storage_unit,
                   purchase_cost_cents, purchase_to_storage_ratio, storage_cost_per_unit_cents,
                   current_stock, low_stock_threshold, is_available, created_at, updated_at
            FROM ingredients
            WHERE is_available = FALSE OR current_stock <= low_stock_threshold
            ORDER BY (current_stock <= 0) DESC, current_stock ASC
            "#,
            &[],
        )
        .await
    }

    pub async fn list_transactions(
        db: &PgClient,
        ingredient_id: Option<Uuid>,
        limit: i64,
    ) -> AppResult<Vec<InventoryTransaction>> {
        let clamped_limit = limit.clamp(1, 200);
        if let Some(ing_id) = ingredient_id {
            pg_fetch_all(
                db,
                r#"
                SELECT t.id, t.ingredient_id, i.name AS ingredient_name, t.transaction_type,
                       t.quantity_delta, t.unit, t.cost_impact_cents, t.notes, t.created_at
                FROM inventory_transactions t
                JOIN ingredients i ON i.id = t.ingredient_id
                WHERE t.ingredient_id = $1
                ORDER BY t.created_at DESC
                LIMIT $2
                "#,
                &[&ing_id, &clamped_limit],
            )
            .await
        } else {
            pg_fetch_all(
                db,
                r#"
                SELECT t.id, t.ingredient_id, i.name AS ingredient_name, t.transaction_type,
                       t.quantity_delta, t.unit, t.cost_impact_cents, t.notes, t.created_at
                FROM inventory_transactions t
                JOIN ingredients i ON i.id = t.ingredient_id
                ORDER BY t.created_at DESC
                LIMIT $1
                "#,
                &[&clamped_limit],
            )
            .await
        }
    }

    pub async fn create(
        db: &mut PgClient,
        actor_id: Uuid,
        req: CreateIngredientRequest,
    ) -> AppResult<Ingredient> {
        if req.name.trim().is_empty() {
            return Err(AppError::BadRequest("Ingredient name is required".into()));
        }
        if req.purchase_cost_cents < 0
            || req.purchase_to_storage_ratio <= 0.0
            || req.current_stock < 0.0
            || req.low_stock_threshold < 0.0
        {
            return Err(AppError::BadRequest(
                "Numeric stock and cost values must be valid non-negative numbers (ratio > 0)"
                    .into(),
            ));
        }
        if req.item_type != "ingredient" && req.item_type != "packaging" {
            return Err(AppError::BadRequest(
                "item_type must be 'ingredient' or 'packaging'".into(),
            ));
        }

        let unit_cost = req.purchase_cost_cents as f64 / req.purchase_to_storage_ratio;
        let tx = db.transaction().await?;
        Self::lock_menu_tx(&tx).await?;

        let name = req.name.trim();
        let category = req.category.trim();
        let purchase_unit = req.purchase_unit.trim();
        let storage_unit = req.storage_unit.trim();
        let ing: Ingredient = pg_fetch_one(
            &tx,
            r#"
            INSERT INTO ingredients (
                name, category, item_type, purchase_unit, storage_unit,
                purchase_cost_cents, purchase_to_storage_ratio, storage_cost_per_unit_cents,
                current_stock, low_stock_threshold, is_available
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            RETURNING id, name, category, item_type, purchase_unit, storage_unit,
                      purchase_cost_cents, purchase_to_storage_ratio, storage_cost_per_unit_cents,
                      current_stock, low_stock_threshold, is_available, created_at, updated_at
            "#,
            &[
                &name,
                &category,
                &req.item_type,
                &purchase_unit,
                &storage_unit,
                &req.purchase_cost_cents,
                &req.purchase_to_storage_ratio,
                &unit_cost,
                &req.current_stock,
                &req.low_stock_threshold,
                &req.is_available,
            ],
        )
        .await
        .map_err(|e| {
            if e.db_constraint().is_some() {
                AppError::Conflict("Ingredient with this name already exists".into())
            } else {
                e
            }
        })?;

        if ing.current_stock > 0.0 {
            let cost_impact = (ing.current_stock * ing.storage_cost_per_unit_cents).round() as i64;
            pg_exec(
                &tx,
                r#"
                INSERT INTO inventory_transactions (
                    ingredient_id, actor_user_id, transaction_type, quantity_delta, unit, cost_impact_cents, notes
                )
                VALUES ($1, $2, 'purchase', $3, $4, $5, 'Initial stock setup')
                "#,
                &[
                    &ing.id,
                    &actor_id,
                    &ing.current_stock,
                    &ing.storage_unit,
                    &cost_impact,
                ],
            )
            .await?;
        }

        tx.commit().await?;
        Ok(ing)
    }

    pub async fn update(
        db: &mut PgClient,
        actor_id: Uuid,
        id: Uuid,
        req: UpdateIngredientRequest,
    ) -> AppResult<Ingredient> {
        let tx = db.transaction().await?;
        Self::lock_menu_tx(&tx).await?;
        let existing: Ingredient = pg_fetch_opt(
            &tx,
            r#"
            SELECT id, name, category, item_type, purchase_unit, storage_unit,
                   purchase_cost_cents, purchase_to_storage_ratio, storage_cost_per_unit_cents,
                   current_stock, low_stock_threshold, is_available, created_at, updated_at
            FROM ingredients
            WHERE id = $1
            FOR UPDATE
            "#,
            &[&id],
        )
        .await?
        .ok_or_else(|| AppError::NotFound("Ingredient not found".into()))?;

        let name = req.name.unwrap_or(existing.name);
        let category = req.category.unwrap_or(existing.category);
        let item_type = req.item_type.unwrap_or(existing.item_type);
        let purchase_unit = req.purchase_unit.unwrap_or(existing.purchase_unit);
        let storage_unit = req.storage_unit.unwrap_or(existing.storage_unit);
        let purchase_cost_cents = req
            .purchase_cost_cents
            .unwrap_or(existing.purchase_cost_cents);
        let ratio = req
            .purchase_to_storage_ratio
            .unwrap_or(existing.purchase_to_storage_ratio);
        if purchase_cost_cents < 0 || ratio <= 0.0 {
            return Err(AppError::BadRequest("Invalid cost or ratio".into()));
        }
        let unit_cost = purchase_cost_cents as f64 / ratio;
        let current_stock = req.current_stock.unwrap_or(existing.current_stock).max(0.0);
        let low_stock_threshold = req
            .low_stock_threshold
            .unwrap_or(existing.low_stock_threshold)
            .max(0.0);
        let is_available = req.is_available.unwrap_or(existing.is_available);

        let t_name = name.trim();
        let t_category = category.trim();
        let t_purchase_unit = purchase_unit.trim();
        let t_storage_unit = storage_unit.trim();
        let updated: Ingredient = pg_fetch_one(
            &tx,
            r#"
            UPDATE ingredients
            SET name = $1, category = $2, item_type = $3, purchase_unit = $4, storage_unit = $5,
                purchase_cost_cents = $6, purchase_to_storage_ratio = $7, storage_cost_per_unit_cents = $8,
                current_stock = $9, low_stock_threshold = $10, is_available = $11, updated_at = NOW()
            WHERE id = $12
            RETURNING id, name, category, item_type, purchase_unit, storage_unit,
                      purchase_cost_cents, purchase_to_storage_ratio, storage_cost_per_unit_cents,
                      current_stock, low_stock_threshold, is_available, created_at, updated_at
            "#,
            &[
                &t_name,
                &t_category,
                &item_type,
                &t_purchase_unit,
                &t_storage_unit,
                &purchase_cost_cents,
                &ratio,
                &unit_cost,
                &current_stock,
                &low_stock_threshold,
                &is_available,
                &id,
            ],
        )
        .await?;

        let delta = updated.current_stock - existing.current_stock;
        if delta.abs() > 0.0001 {
            let cost_impact = (delta * updated.storage_cost_per_unit_cents).round() as i64;
            pg_exec(
                &tx,
                r#"
                INSERT INTO inventory_transactions (
                    ingredient_id, actor_user_id, transaction_type, quantity_delta, unit, cost_impact_cents, notes
                )
                VALUES ($1, $2, 'adjustment', $3, $4, $5, 'Inventory edited')
                "#,
                &[
                    &id,
                    &actor_id,
                    &delta,
                    &updated.storage_unit,
                    &cost_impact,
                ],
            )
            .await?;
        }

        Self::sync_menu_for_ingredients_tx(&tx, &[id]).await?;
        tx.commit().await?;
        Ok(updated)
    }

    pub async fn adjust_stock(
        db: &mut PgClient,
        actor_id: Uuid,
        id: Uuid,
        req: AdjustStockRequest,
    ) -> AppResult<Ingredient> {
        if !matches!(
            req.transaction_type.as_str(),
            "purchase" | "wastage" | "adjustment"
        ) {
            return Err(AppError::BadRequest(
                "transaction_type must be 'purchase', 'wastage', or 'adjustment'".into(),
            ));
        }

        let tx = db.transaction().await?;
        Self::lock_menu_tx(&tx).await?;
        let ing: Ingredient = pg_fetch_opt(
            &tx,
            r#"
            SELECT id, name, category, item_type, purchase_unit, storage_unit,
                   purchase_cost_cents, purchase_to_storage_ratio, storage_cost_per_unit_cents,
                   current_stock, low_stock_threshold, is_available, created_at, updated_at
            FROM ingredients
            WHERE id = $1
            FOR UPDATE
            "#,
            &[&id],
        )
        .await?
        .ok_or_else(|| AppError::NotFound("Ingredient not found".into()))?;

        let effective_delta = if req.transaction_type == "wastage" {
            -req.delta.abs()
        } else {
            req.delta
        };
        let next_stock = (ing.current_stock + effective_delta).max(0.0);
        let actual_delta = next_stock - ing.current_stock;

        let updated: Ingredient = pg_fetch_one(
            &tx,
            r#"
            UPDATE ingredients
            SET current_stock = $1, updated_at = NOW()
            WHERE id = $2
            RETURNING id, name, category, item_type, purchase_unit, storage_unit,
                      purchase_cost_cents, purchase_to_storage_ratio, storage_cost_per_unit_cents,
                      current_stock, low_stock_threshold, is_available, created_at, updated_at
            "#,
            &[&next_stock, &id],
        )
        .await?;

        let cost_impact = (actual_delta * updated.storage_cost_per_unit_cents).round() as i64;
        let notes = req.notes.trim();
        pg_exec(
            &tx,
            r#"
            INSERT INTO inventory_transactions (
                ingredient_id, actor_user_id, transaction_type, quantity_delta, unit, cost_impact_cents, notes
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
            &[
                &id,
                &actor_id,
                &req.transaction_type,
                &actual_delta,
                &updated.storage_unit,
                &cost_impact,
                &notes,
            ],
        )
        .await?;

        Self::sync_menu_for_ingredients_tx(&tx, &[id]).await?;
        tx.commit().await?;
        Ok(updated)
    }

    pub async fn lock_menu_tx(tx: &impl GenericClient) -> AppResult<()> {
        pg_exec(
            tx,
            "SELECT pg_advisory_xact_lock(hashtextextended('prepos.menu_inventory', 0))",
            &[],
        )
        .await?;
        Ok(())
    }

    pub async fn sync_menu_for_ingredients_tx(
        tx: &impl GenericClient,
        ingredient_ids: &[Uuid],
    ) -> AppResult<()> {
        if ingredient_ids.is_empty() {
            return Ok(());
        }

        let rows = pg_query(
            tx,
            r#"
            SELECT v.menu_item_id
            FROM variant_recipes r
            JOIN menu_variants v ON v.id = r.variant_id
            WHERE r.ingredient_id = ANY($1)
            UNION
            SELECT menu_item_id FROM menu_addons WHERE ingredient_id = ANY($1)
            "#,
            &[&ingredient_ids],
        )
        .await?;
        let mut item_ids = Vec::with_capacity(rows.len());
        for r in rows {
            item_ids.push(col(&r, 0)?);
        }

        Self::sync_menu_items_tx(tx, &item_ids).await
    }

    pub async fn sync_menu_items_tx(tx: &impl GenericClient, item_ids: &[Uuid]) -> AppResult<()> {
        if item_ids.is_empty() {
            return Ok(());
        }

        pg_exec(
            tx,
            r#"
            WITH addon_state AS (
                SELECT a.id,
                       COALESCE(ROUND((a.quantity_required * i.storage_cost_per_unit_cents)::numeric)::bigint, 0) AS cogs,
                       COALESCE(i.is_available AND i.current_stock + 1e-6 >= a.quantity_required,
                                a.ingredient_id IS NULL) AS available
                FROM menu_addons a
                LEFT JOIN ingredients i ON i.id = a.ingredient_id
                WHERE a.menu_item_id = ANY($1)
            )
            UPDATE menu_addons a
            SET calculated_cogs_cents = s.cogs, is_available = s.available
            FROM addon_state s
            WHERE a.id = s.id
              AND (a.calculated_cogs_cents, a.is_available) IS DISTINCT FROM (s.cogs, s.available)
            "#,
            &[&item_ids],
        )
        .await?;

        pg_exec(
            tx,
            r#"
            WITH recipe_state AS (
                SELECT v.id, v.menu_item_id,
                       COALESCE(ROUND(SUM(r.quantity_required * i.storage_cost_per_unit_cents)::numeric)::bigint, 0) AS cogs,
                       MIN(i.name) FILTER (
                           WHERE r.is_essential
                             AND (NOT i.is_available OR i.current_stock + 1e-6 < r.quantity_required)
                       ) AS missing_ingredient
                FROM menu_variants v
                LEFT JOIN variant_recipes r ON r.variant_id = v.id
                LEFT JOIN ingredients i ON i.id = r.ingredient_id
                WHERE v.menu_item_id = ANY($1)
                GROUP BY v.id, v.menu_item_id
            ),
            updated_variants AS (
                UPDATE menu_variants v SET calculated_cogs_cents = r.cogs
                FROM recipe_state r
                WHERE v.id = r.id AND v.calculated_cogs_cents IS DISTINCT FROM r.cogs
            ),
            item_state AS (
                SELECT menu_item_id, BOOL_OR(missing_ingredient IS NULL) AS available,
                       CASE WHEN BOOL_AND(missing_ingredient IS NOT NULL)
                            THEN 'Out of stock: ' || MIN(missing_ingredient)
                       END AS unavailable_reason
                FROM recipe_state
                GROUP BY menu_item_id
            )
            UPDATE menu_items m
            SET is_available = s.available, unavailable_reason = s.unavailable_reason, updated_at = NOW()
            FROM item_state s
            WHERE m.id = s.menu_item_id
              AND (m.is_available, m.unavailable_reason) IS DISTINCT FROM (s.available, s.unavailable_reason)
            "#,
            &[&item_ids],
        )
        .await?;

        Ok(())
    }
}
