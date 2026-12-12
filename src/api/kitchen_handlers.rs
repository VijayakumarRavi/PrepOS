use crate::app_state::AppState;
use crate::auth::middleware::{require_admin, require_staff};
use crate::domain::order_service::{
    OrderHistoryQuery, OrderService, PartnerOrderRequest, UpdateKitchenSettingsRequest,
    UpdateOrderStatusRequest,
};
use crate::error::AppError;
use crate::http_utils::{
    finish_result, json_created, json_ok, parse_json_body, parse_uuid_param, query_map,
};
use chrono::{DateTime, Utc};
use serde_json::json;
use worker::{Headers, Request, Response, Result as WorkerResult, RouteContext};

fn parse_history_query(req: &Request) -> crate::error::AppResult<OrderHistoryQuery> {
    let q = query_map(req);
    let from = q
        .get("from")
        .filter(|v| !v.is_empty())
        .map(|v| DateTime::parse_from_rfc3339(v).map(|dt| dt.with_timezone(&Utc)))
        .transpose()
        .map_err(|_| AppError::BadRequest("Invalid 'from' RFC3339 timestamp".into()))?;
    let offset = q
        .get("offset")
        .filter(|v| !v.is_empty())
        .map(|v| v.parse::<u32>())
        .transpose()
        .map_err(|_| AppError::BadRequest("Invalid offset parameter".into()))?;
    let limit = q
        .get("limit")
        .filter(|v| !v.is_empty())
        .map(|v| v.parse::<u32>())
        .transpose()
        .map_err(|_| AppError::BadRequest("Invalid limit parameter".into()))?;

    Ok(OrderHistoryQuery {
        q: q.get("q").cloned(),
        status: q.get("status").cloned(),
        from,
        offset,
        limit,
        format: q.get("format").cloned(),
    })
}

pub async fn order_history(req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let _staff = require_staff(&ctx.data, &req).await?;
            let query = parse_history_query(&req)?;
            if query.format.as_deref() == Some("csv") {
                let csv_bytes = OrderService::export_order_history_csv(&ctx.data, &query).await?;
                let headers = Headers::new();
                headers.set("Content-Type", "text/csv; charset=utf-8")?;
                headers.set(
                    "Content-Disposition",
                    "attachment; filename=\"prepos-order-history.csv\"",
                )?;
                headers.set("Cache-Control", "no-store")?;
                return Ok(Response::from_bytes(csv_bytes)?.with_headers(headers));
            }

            let (orders, has_more) = OrderService::list_order_history(&ctx.data, &query).await?;
            Ok(json_ok(&json!({ "orders": orders, "has_more": has_more }))?)
        }
        .await,
    )
}

pub async fn list_kitchen_orders(
    req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let _staff = require_staff(&ctx.data, &req).await?;
            let q = query_map(&req);
            let status = q.get("status").map(String::as_str);
            let orders = OrderService::list_kitchen_orders(&ctx.data, status).await?;
            let batch = OrderService::kds_batch_summary(&ctx.data).await?;
            let settings = OrderService::get_settings(&ctx.data).await?;
            Ok(json_ok(&json!({
                "orders": orders,
                "batch_summary": batch,
                "settings": settings
            }))?)
        }
        .await,
    )
}

pub async fn create_partner_order(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let staff = require_staff(&ctx.data, &req).await?;
            let body: PartnerOrderRequest = parse_json_body(&mut req).await?;
            let order = OrderService::create_partner_order(&ctx.data, staff.user_id, body).await?;
            Ok(json_created(&order)?)
        }
        .await,
    )
}

pub async fn update_kitchen_order_status(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let staff = require_staff(&ctx.data, &req).await?;
            let id = parse_uuid_param(ctx.param("id"), "order")?;
            let body: UpdateOrderStatusRequest = parse_json_body(&mut req).await?;
            let order = OrderService::advance_status(&ctx.data, staff.user_id, id, body).await?;
            Ok(json_ok(&order)?)
        }
        .await,
    )
}

pub async fn get_kitchen_settings(
    req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let _staff = require_staff(&ctx.data, &req).await?;
            let settings = OrderService::get_settings(&ctx.data).await?;
            Ok(json_ok(&settings)?)
        }
        .await,
    )
}

pub async fn update_kitchen_settings(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let _admin = require_admin(&ctx.data, &req).await?;
            let body: UpdateKitchenSettingsRequest = parse_json_body(&mut req).await?;
            let settings = OrderService::update_settings(&ctx.data, body).await?;
            Ok(json_ok(&settings)?)
        }
        .await,
    )
}

pub async fn stream_kitchen_events(
    req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let _staff = require_staff(&ctx.data, &req).await?;
            Ok(super::sse_fallback_response()?)
        }
        .await,
    )
}
