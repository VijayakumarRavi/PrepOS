use crate::app_state::AppState;
use crate::domain::inventory_service::InventoryService;
use crate::domain::models::{
    MenuAddonDto, MenuCategory, MenuItemDto, MenuVariantDto, RecipeIngredientDto,
};
use crate::error::{AppError, AppResult};
use crate::infra::db::{
    col, pg_exec, pg_fetch_all, pg_fetch_one, pg_query, pg_query_one, FromPgRow, GenericClient,
    PgRow,
};
use crate::infra::storage::validate_image_bytes;
use serde::Deserialize;
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct RecipeLineInput {
    pub ingredient_id: Uuid,
    pub quantity_required: f64,
    #[serde(default = "default_true")]
    pub is_essential: bool,
}

#[derive(Debug, Deserialize)]
pub struct VariantInput {
    pub id: Option<Uuid>,
    pub name: String,
    pub price_direct_cents: i64,
    pub price_aggregator_cents: i64,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    pub recipe: Vec<RecipeLineInput>,
}

#[derive(Debug, Deserialize)]
pub struct AddonInput {
    pub id: Option<Uuid>,
    pub name: String,
    pub price_cents: i64,
    pub ingredient_id: Option<Uuid>,
    #[serde(default)]
    pub quantity_required: f64,
}

#[derive(Debug, Deserialize)]
pub struct CreateMenuItemRequest {
    pub category_id: Uuid,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub dietary_tags: Vec<String>,
    #[serde(default = "default_prep_time")]
    pub prep_time_minutes: i32,
    #[serde(default = "default_true")]
    pub is_veg: bool,
    #[serde(default = "default_true")]
    pub is_active: bool,
    pub variants: Vec<VariantInput>,
    #[serde(default)]
    pub add_ons: Vec<AddonInput>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateMenuItemRequest {
    pub category_id: Option<Uuid>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub dietary_tags: Option<Vec<String>>,
    pub prep_time_minutes: Option<i32>,
    pub is_veg: Option<bool>,
    pub is_active: Option<bool>,
    pub variants: Option<Vec<VariantInput>>,
    pub add_ons: Option<Vec<AddonInput>>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCategoryRequest {
    pub name: String,
    pub slug: Option<String>,
    #[serde(default)]
    pub sort_order: i32,
}

fn default_true() -> bool {
    true
}
fn default_prep_time() -> i32 {
    15
}

struct MenuItemRow {
    id: Uuid,
    category_id: Uuid,
    category_name: String,
    category_slug: String,
    name: String,
    description: String,
    image_r2_key: Option<String>,
    dietary_tags: Vec<String>,
    prep_time_minutes: i32,
    is_veg: bool,
    is_active: bool,
    is_available: bool,
    unavailable_reason: Option<String>,
}

impl FromPgRow for MenuItemRow {
    fn from_row(row: &PgRow) -> AppResult<Self> {
        Ok(Self {
            id: col(row, 0)?,
            category_id: col(row, 1)?,
            category_name: col(row, 2)?,
            category_slug: col(row, 3)?,
            name: col(row, 4)?,
            description: col(row, 5)?,
            image_r2_key: col(row, 6)?,
            dietary_tags: col(row, 7)?,
            prep_time_minutes: col(row, 8)?,
            is_veg: col(row, 9)?,
            is_active: col(row, 10)?,
            is_available: col(row, 11)?,
            unavailable_reason: col(row, 12)?,
        })
    }
}

pub struct MenuService;

impl MenuService {
    pub async fn list_categories(state: &AppState) -> AppResult<Vec<MenuCategory>> {
        let db = state.db().await?;
        pg_fetch_all(
            &*db,
            "SELECT id, name, slug, sort_order FROM menu_categories ORDER BY sort_order ASC, name ASC",
            &[],
        )
        .await
    }

    pub async fn create_category(
        state: &AppState,
        req: CreateCategoryRequest,
    ) -> AppResult<MenuCategory> {
        let name = req.name.trim();
        if name.is_empty() {
            return Err(AppError::BadRequest("Category name is required".into()));
        }
        let slug = req
            .slug
            .unwrap_or_else(|| name.to_lowercase().replace(' ', "-"))
            .trim()
            .to_string();

        let db = state.db().await?;
        pg_fetch_one(
            &*db,
            r#"
            INSERT INTO menu_categories (name, slug, sort_order)
            VALUES ($1, $2, $3)
            RETURNING id, name, slug, sort_order
            "#,
            &[&name, &slug, &req.sort_order],
        )
        .await
        .map_err(|_| AppError::Conflict("Category with this name or slug already exists".into()))
    }

    pub async fn list_menu(
        state: &AppState,
        include_inactive: bool,
        include_internal_costs: bool,
    ) -> AppResult<Vec<MenuItemDto>> {
        let db = state.db().await?;
        Self::list_menu_with(state, &*db, include_inactive, include_internal_costs).await
    }

    async fn list_menu_with(
        state: &AppState,
        db: &impl GenericClient,
        include_inactive: bool,
        include_internal_costs: bool,
    ) -> AppResult<Vec<MenuItemDto>> {
        let items_sql = if include_inactive {
            r#"
            SELECT m.id, m.category_id, c.name AS category_name, c.slug AS category_slug,
                   m.name, m.description, m.image_r2_key, m.dietary_tags,
                   m.prep_time_minutes, m.is_veg, m.is_active, m.is_available, m.unavailable_reason
            FROM menu_items m
            JOIN menu_categories c ON c.id = m.category_id
            ORDER BY c.sort_order ASC, m.name ASC
            "#
        } else {
            r#"
            SELECT m.id, m.category_id, c.name AS category_name, c.slug AS category_slug,
                   m.name, m.description, m.image_r2_key, m.dietary_tags,
                   m.prep_time_minutes, m.is_veg, m.is_active, m.is_available, m.unavailable_reason
            FROM menu_items m
            JOIN menu_categories c ON c.id = m.category_id
            WHERE m.is_active = TRUE
            ORDER BY c.sort_order ASC, m.name ASC
            "#
        };
        let items: Vec<MenuItemRow> = pg_fetch_all(db, items_sql, &[]).await?;

        let variant_rows = pg_query(
            db,
            r#"
            SELECT id, menu_item_id, name, price_direct_cents, price_aggregator_cents,
                   calculated_cogs_cents, is_default
            FROM menu_variants
            ORDER BY is_default DESC, price_direct_cents ASC
            "#,
            &[],
        )
        .await?;

        let mut recipes_by_variant: HashMap<Uuid, Vec<RecipeIngredientDto>> = HashMap::new();
        if include_internal_costs {
            let recipe_rows = pg_query(
                db,
                r#"
                SELECT vr.variant_id, vr.ingredient_id, i.name AS ingredient_name, i.storage_unit,
                       vr.quantity_required, vr.is_essential, i.current_stock, i.is_available
                FROM variant_recipes vr
                JOIN ingredients i ON i.id = vr.ingredient_id
                ORDER BY i.name ASC
                "#,
                &[],
            )
            .await?;

            for r in recipe_rows {
                let variant_id: Uuid = col(&r, 0)?;
                recipes_by_variant
                    .entry(variant_id)
                    .or_default()
                    .push(RecipeIngredientDto {
                        ingredient_id: col(&r, 1)?,
                        ingredient_name: col(&r, 2)?,
                        storage_unit: col(&r, 3)?,
                        quantity_required: col(&r, 4)?,
                        is_essential: col(&r, 5)?,
                        current_stock: col(&r, 6)?,
                        is_available: col(&r, 7)?,
                    });
            }
        }

        let mut variants_by_item: HashMap<Uuid, Vec<MenuVariantDto>> = HashMap::new();
        for v in variant_rows {
            let id: Uuid = col(&v, 0)?;
            let menu_item_id: Uuid = col(&v, 1)?;
            let cogs: i64 = col(&v, 5)?;
            variants_by_item
                .entry(menu_item_id)
                .or_default()
                .push(MenuVariantDto {
                    id,
                    menu_item_id,
                    name: col(&v, 2)?,
                    price_direct_cents: col(&v, 3)?,
                    price_aggregator_cents: col(&v, 4)?,
                    calculated_cogs_cents: if include_internal_costs {
                        Some(cogs)
                    } else {
                        None
                    },
                    is_default: col(&v, 6)?,
                    recipe: recipes_by_variant.remove(&id).unwrap_or_default(),
                });
        }

        let addon_rows = pg_query(
            db,
            r#"
            SELECT id, menu_item_id, name, price_cents, ingredient_id, quantity_required,
                   calculated_cogs_cents, is_available
            FROM menu_addons
            ORDER BY price_cents ASC
            "#,
            &[],
        )
        .await?;

        let mut addons_by_item: HashMap<Uuid, Vec<MenuAddonDto>> = HashMap::new();
        for a in addon_rows {
            let menu_item_id: Uuid = col(&a, 1)?;
            let cogs: i64 = col(&a, 6)?;
            addons_by_item
                .entry(menu_item_id)
                .or_default()
                .push(MenuAddonDto {
                    id: col(&a, 0)?,
                    menu_item_id,
                    name: col(&a, 2)?,
                    price_cents: col(&a, 3)?,
                    ingredient_id: col(&a, 4)?,
                    quantity_required: col(&a, 5)?,
                    calculated_cogs_cents: if include_internal_costs {
                        Some(cogs)
                    } else {
                        None
                    },
                    is_available: col(&a, 7)?,
                });
        }

        Ok(items
            .into_iter()
            .map(|m| MenuItemDto {
                id: m.id,
                category_id: m.category_id,
                category_name: m.category_name,
                category_slug: m.category_slug,
                name: m.name,
                description: m.description,
                image_url: m.image_r2_key.as_deref().map(|k| {
                    state
                        .storage
                        .public_url_for(k, &state.config.public_api_url)
                }),
                dietary_tags: m.dietary_tags,
                prep_time_minutes: m.prep_time_minutes,
                is_veg: m.is_veg,
                is_active: m.is_active,
                is_available: m.is_available,
                unavailable_reason: m.unavailable_reason,
                variants: variants_by_item.remove(&m.id).unwrap_or_default(),
                add_ons: addons_by_item.remove(&m.id).unwrap_or_default(),
            })
            .collect())
    }

    pub async fn get_menu_item_with(
        state: &AppState,
        db: &impl GenericClient,
        id: Uuid,
        include_internal_costs: bool,
    ) -> AppResult<MenuItemDto> {
        let all = Self::list_menu_with(state, db, true, include_internal_costs).await?;
        all.into_iter()
            .find(|i| i.id == id)
            .ok_or_else(|| AppError::NotFound("Menu item not found".into()))
    }

    pub async fn create_menu_item(
        state: &AppState,
        req: CreateMenuItemRequest,
    ) -> AppResult<MenuItemDto> {
        if req.name.trim().is_empty() || req.variants.is_empty() {
            return Err(AppError::BadRequest(
                "Menu item requires a name and at least one variant".into(),
            ));
        }

        let mut db = state.db().await?;
        let tx = db.transaction().await?;
        InventoryService::lock_menu_tx(&tx).await?;

        let name = req.name.trim();
        let description = req.description.trim();
        let prep_time = req.prep_time_minutes.max(1);
        let row = pg_query_one(
            &tx,
            r#"
            INSERT INTO menu_items (category_id, name, description, dietary_tags, prep_time_minutes, is_veg, is_active)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING id
            "#,
            &[
                &req.category_id,
                &name,
                &description,
                &req.dietary_tags,
                &prep_time,
                &req.is_veg,
                &req.is_active,
            ],
        )
        .await?;
        let item_id: Uuid = col(&row, 0)?;

        Self::replace_variants(&tx, item_id, &req.variants).await?;
        Self::replace_addons(&tx, item_id, &req.add_ons).await?;
        InventoryService::sync_menu_items_tx(&tx, &[item_id]).await?;
        tx.commit().await?;

        Self::get_menu_item_with(state, &*db, item_id, true).await
    }

    pub async fn update_menu_item(
        state: &AppState,
        item_id: Uuid,
        req: UpdateMenuItemRequest,
    ) -> AppResult<MenuItemDto> {
        let mut db = state.db().await?;
        let tx = db.transaction().await?;
        InventoryService::lock_menu_tx(&tx).await?;

        let name_opt = req.name.as_deref().map(str::trim);
        let desc_opt = req.description.as_deref().map(str::trim);
        let prep_opt = req.prep_time_minutes.map(|m| m.max(1));
        let updated = pg_exec(
            &tx,
            r#"
            UPDATE menu_items
            SET category_id = COALESCE($1, category_id),
                name = COALESCE($2, name),
                description = COALESCE($3, description),
                dietary_tags = COALESCE($4, dietary_tags),
                prep_time_minutes = COALESCE($5, prep_time_minutes),
                is_veg = COALESCE($6, is_veg),
                is_active = COALESCE($7, is_active),
                updated_at = NOW()
            WHERE id = $8
            "#,
            &[
                &req.category_id,
                &name_opt,
                &desc_opt,
                &req.dietary_tags,
                &prep_opt,
                &req.is_veg,
                &req.is_active,
                &item_id,
            ],
        )
        .await?;

        if updated == 0 {
            return Err(AppError::NotFound("Menu item not found".into()));
        }

        let refresh_menu = req.variants.is_some() || req.add_ons.is_some();
        if let Some(variants) = req.variants {
            if variants.is_empty() {
                return Err(AppError::BadRequest(
                    "Menu item must keep at least one variant".into(),
                ));
            }
            Self::replace_variants(&tx, item_id, &variants).await?;
        }
        if let Some(addons) = req.add_ons {
            Self::replace_addons(&tx, item_id, &addons).await?;
        }
        if refresh_menu {
            InventoryService::sync_menu_items_tx(&tx, &[item_id]).await?;
        }

        tx.commit().await?;
        Self::get_menu_item_with(state, &*db, item_id, true).await
    }

    pub async fn upload_dish_image(
        state: &AppState,
        item_id: Uuid,
        bytes: &[u8],
    ) -> AppResult<MenuItemDto> {
        let validated = validate_image_bytes(bytes)?;
        let key = format!(
            "menu/{}/{}.{}",
            item_id,
            Uuid::new_v4(),
            validated.extension
        );
        state
            .storage
            .put_object(&key, bytes, validated.content_type)
            .await?;

        let db = state.db().await?;
        pg_exec(
            &*db,
            "UPDATE menu_items SET image_r2_key = $1, updated_at = NOW() WHERE id = $2",
            &[&key, &item_id],
        )
        .await?;

        Self::get_menu_item_with(state, &*db, item_id, true).await
    }

    async fn replace_variants(
        tx: &impl GenericClient,
        item_id: Uuid,
        variants: &[VariantInput],
    ) -> AppResult<()> {
        let retained: Vec<Uuid> = variants.iter().filter_map(|v| v.id).collect();
        if !retained.is_empty() {
            let updated = pg_exec(
                tx,
                "UPDATE menu_variants SET name = gen_random_uuid()::text WHERE menu_item_id = $1 AND id = ANY($2)",
                &[&item_id, &retained],
            )
            .await?;
            if updated != retained.len() as u64 {
                return Err(AppError::BadRequest(
                    "Variant IDs must be unique and belong to this menu item".into(),
                ));
            }
        }
        pg_exec(
            tx,
            "DELETE FROM menu_variants WHERE menu_item_id = $1 AND id <> ALL($2)",
            &[&item_id, &retained],
        )
        .await?;
        if !retained.is_empty() {
            pg_exec(
                tx,
                "DELETE FROM variant_recipes WHERE variant_id = ANY($1)",
                &[&retained],
            )
            .await?;
        }

        for (idx, v) in variants.iter().enumerate() {
            let variant_id = v.id.unwrap_or_else(Uuid::new_v4);
            let v_name = v.name.trim();
            let direct_cents = v.price_direct_cents.max(0);
            let agg_cents = v.price_aggregator_cents.max(0);
            let is_default = v.is_default || idx == 0;
            pg_exec(
                tx,
                r#"
                INSERT INTO menu_variants (id, menu_item_id, name, price_direct_cents, price_aggregator_cents, is_default)
                VALUES ($1, $2, $3, $4, $5, $6)
                ON CONFLICT (id) DO UPDATE
                SET name = EXCLUDED.name, price_direct_cents = EXCLUDED.price_direct_cents,
                    price_aggregator_cents = EXCLUDED.price_aggregator_cents,
                    is_default = EXCLUDED.is_default
                "#,
                &[
                    &variant_id,
                    &item_id,
                    &v_name,
                    &direct_cents,
                    &agg_cents,
                    &is_default,
                ],
            )
            .await?;

            for line in &v.recipe {
                if line.quantity_required <= 0.0 {
                    return Err(AppError::BadRequest(
                        "Recipe quantity_required must be > 0".into(),
                    ));
                }
                pg_exec(
                    tx,
                    r#"
                    INSERT INTO variant_recipes (variant_id, ingredient_id, quantity_required, is_essential)
                    VALUES ($1, $2, $3, $4)
                    "#,
                    &[
                        &variant_id,
                        &line.ingredient_id,
                        &line.quantity_required,
                        &line.is_essential,
                    ],
                )
                .await?;
            }
        }
        Ok(())
    }

    async fn replace_addons(
        tx: &impl GenericClient,
        item_id: Uuid,
        addons: &[AddonInput],
    ) -> AppResult<()> {
        let retained: Vec<Uuid> = addons.iter().filter_map(|a| a.id).collect();
        if !retained.is_empty() {
            let row = pg_query_one(
                tx,
                "SELECT COUNT(*) FROM menu_addons WHERE menu_item_id = $1 AND id = ANY($2)",
                &[&item_id, &retained],
            )
            .await?;
            let count: i64 = col(&row, 0)?;
            if count != retained.len() as i64 {
                return Err(AppError::BadRequest(
                    "Add-on IDs must be unique and belong to this menu item".into(),
                ));
            }
        }
        pg_exec(
            tx,
            "DELETE FROM menu_addons WHERE menu_item_id = $1 AND id <> ALL($2)",
            &[&item_id, &retained],
        )
        .await?;
        for a in addons {
            let id = a.id.unwrap_or_else(Uuid::new_v4);
            let name = a.name.trim();
            let price = a.price_cents.max(0);
            let qty = a.quantity_required.max(0.0);
            pg_exec(
                tx,
                r#"
                INSERT INTO menu_addons (id, menu_item_id, name, price_cents, ingredient_id, quantity_required)
                VALUES ($1, $2, $3, $4, $5, $6)
                ON CONFLICT (id) DO UPDATE
                SET name = EXCLUDED.name, price_cents = EXCLUDED.price_cents,
                    ingredient_id = EXCLUDED.ingredient_id, quantity_required = EXCLUDED.quantity_required
                "#,
                &[&id, &item_id, &name, &price, &a.ingredient_id, &qty],
            )
            .await?;
        }
        Ok(())
    }
}
