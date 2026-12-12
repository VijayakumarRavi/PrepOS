use crate::app_state::AppState;
use crate::auth::middleware::require_staff;
use crate::domain::inventory_service::{
    AdjustStockRequest, CreateIngredientRequest, InventoryService, UpdateIngredientRequest,
};
use crate::error::AppError;
use crate::http_utils::{
    finish_result, json_created, json_ok, parse_json_body, parse_uuid_param, query_map,
};
use serde_json::json;
use uuid::Uuid;
use worker::{Request, Response, Result as WorkerResult, RouteContext};

pub async fn list_ingredients(req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let _staff = require_staff(&ctx.data, &req).await?;
            let db = ctx.data.db().await?;
            let ingredients = InventoryService::list(&db).await?;
            let low_stock = InventoryService::list_low_stock(&db).await?;
            Ok(json_ok(&json!({
                "ingredients": ingredients,
                "low_stock": low_stock
            }))?)
        }
        .await,
    )
}

pub async fn create_ingredient(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let staff = require_staff(&ctx.data, &req).await?;
            let body: CreateIngredientRequest = parse_json_body(&mut req).await?;
            let mut db = ctx.data.db().await?;
            let ing = InventoryService::create(&mut db, staff.user_id, body).await?;
            Ok(json_created(&ing)?)
        }
        .await,
    )
}

pub async fn update_ingredient(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let staff = require_staff(&ctx.data, &req).await?;
            let id = parse_uuid_param(ctx.param("id"), "ingredient")?;
            let body: UpdateIngredientRequest = parse_json_body(&mut req).await?;
            let mut db = ctx.data.db().await?;
            let ing = InventoryService::update(&mut db, staff.user_id, id, body).await?;
            Ok(json_ok(&ing)?)
        }
        .await,
    )
}

pub async fn adjust_ingredient_stock(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let staff = require_staff(&ctx.data, &req).await?;
            let id = parse_uuid_param(ctx.param("id"), "ingredient")?;
            let body: AdjustStockRequest = parse_json_body(&mut req).await?;
            let mut db = ctx.data.db().await?;
            let ing = InventoryService::adjust_stock(&mut db, staff.user_id, id, body).await?;
            Ok(json_ok(&ing)?)
        }
        .await,
    )
}

pub async fn list_inventory_transactions(
    req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let _staff = require_staff(&ctx.data, &req).await?;
            let q = query_map(&req);
            let ingredient_id = q
                .get("ingredient_id")
                .filter(|v| !v.is_empty())
                .map(|v| Uuid::parse_str(v))
                .transpose()
                .map_err(|_| AppError::BadRequest("Invalid ingredient_id UUID".into()))?;
            let limit = q
                .get("limit")
                .filter(|v| !v.is_empty())
                .map(|v| v.parse::<i64>())
                .transpose()
                .map_err(|_| AppError::BadRequest("Invalid limit parameter".into()))?
                .unwrap_or(80);
            let db = ctx.data.db().await?;
            let transactions =
                InventoryService::list_transactions(&db, ingredient_id, limit).await?;
            Ok(json_ok(&json!({ "transactions": transactions }))?)
        }
        .await,
    )
}
