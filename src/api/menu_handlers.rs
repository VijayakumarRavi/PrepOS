use crate::app_state::AppState;
use crate::auth::middleware::require_admin;
use crate::domain::menu_service::{
    CreateCategoryRequest, CreateMenuItemRequest, MenuService, UpdateMenuItemRequest,
};
use crate::domain::order_service::OrderService;
use crate::http_utils::{
    finish_result, json_created, json_ok, parse_json_body, parse_uuid_param, read_uploaded_image,
    with_header,
};
use serde_json::json;
use worker::{Request, Response, Result as WorkerResult, RouteContext};

pub async fn get_public_menu(_req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let categories = MenuService::list_categories(&ctx.data).await?;
            let items = MenuService::list_menu(&ctx.data, false, false).await?;
            let settings = OrderService::get_settings(&ctx.data).await?;

            let resp = json_ok(&json!({
                "kitchen": {
                    "name": settings.kitchen_name,
                    "is_accepting_orders": settings.is_accepting_orders,
                    "default_prep_minutes": settings.default_prep_minutes,
                    "packaging_fee_cents": settings.packaging_fee_cents,
                    "delivery_fee_cents": settings.delivery_fee_cents,
                    "tax_rate_bps": settings.tax_rate_bps,
                },
                "categories": categories,
                "items": items
            }))?;
            Ok(with_header(
                resp,
                "Cache-Control",
                "public, max-age=10, s-maxage=15",
            )?)
        }
        .await,
    )
}

pub async fn get_admin_menu(req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let _admin = require_admin(&ctx.data, &req).await?;
            let categories = MenuService::list_categories(&ctx.data).await?;
            let items = MenuService::list_menu(&ctx.data, true, true).await?;
            Ok(json_ok(&json!({
                "categories": categories,
                "items": items
            }))?)
        }
        .await,
    )
}

pub async fn create_category(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let _admin = require_admin(&ctx.data, &req).await?;
            let body: CreateCategoryRequest = parse_json_body(&mut req).await?;
            let cat = MenuService::create_category(&ctx.data, body).await?;
            Ok(json_created(&cat)?)
        }
        .await,
    )
}

pub async fn create_menu_item(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let _admin = require_admin(&ctx.data, &req).await?;
            let body: CreateMenuItemRequest = parse_json_body(&mut req).await?;
            let item = MenuService::create_menu_item(&ctx.data, body).await?;
            Ok(json_created(&item)?)
        }
        .await,
    )
}

pub async fn update_menu_item(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let _admin = require_admin(&ctx.data, &req).await?;
            let id = parse_uuid_param(ctx.param("id"), "menu item")?;
            let body: UpdateMenuItemRequest = parse_json_body(&mut req).await?;
            let item = MenuService::update_menu_item(&ctx.data, id, body).await?;
            Ok(json_ok(&item)?)
        }
        .await,
    )
}

pub async fn upload_menu_item_image(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let _admin = require_admin(&ctx.data, &req).await?;
            let id = parse_uuid_param(ctx.param("id"), "menu item")?;
            let bytes = read_uploaded_image(&mut req, &["image", "file"]).await?;
            let item = MenuService::upload_dish_image(&ctx.data, id, &bytes).await?;
            Ok(json_ok(&item)?)
        }
        .await,
    )
}
