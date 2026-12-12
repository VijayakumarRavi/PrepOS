use crate::app_state::AppState;
use crate::auth::middleware::require_auth;
use crate::domain::order_service::{CancelOrderRequest, OrderService, PlaceOrderRequest};
use crate::error::AppError;
use crate::http_utils::{
    finish_result, json_created, json_ok, parse_json_body, parse_optional_json_body,
    parse_uuid_param,
};
use serde_json::json;
use uuid::Uuid;
use worker::{Request, Response, Result as WorkerResult, RouteContext};

pub async fn place_order(mut req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            if auth.role != "customer" {
                return Err(AppError::Forbidden(
                    "Kitchen staff and owners must log orders via the Partner Console".into(),
                ));
            }
            let key = req
                .headers()
                .get("Idempotency-Key")
                .ok()
                .flatten()
                .filter(|v| !v.trim().is_empty())
                .map(|v| Uuid::parse_str(v.trim()))
                .transpose()
                .map_err(|_| AppError::BadRequest("Idempotency-Key must be a UUID".into()))?;
            let body: PlaceOrderRequest = parse_json_body(&mut req).await?;
            let order =
                OrderService::place_customer_order_with_key(&ctx.data, auth.user_id, body, key)
                    .await?;
            Ok(json_created(&order)?)
        }
        .await,
    )
}

pub async fn list_my_orders(req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            if auth.role != "customer" {
                return Err(AppError::Forbidden(
                    "Customer orders list is separate from the Kitchen Partner Console".into(),
                ));
            }
            let orders = OrderService::list_customer_orders(&ctx.data, auth.user_id).await?;
            Ok(json_ok(&json!({ "orders": orders }))?)
        }
        .await,
    )
}

pub async fn get_order_detail(req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let id = parse_uuid_param(ctx.param("id"), "order")?;
            let order =
                OrderService::get_order_authorized(&ctx.data, id, auth.user_id, &auth.role).await?;
            Ok(json_ok(&order)?)
        }
        .await,
    )
}

pub async fn cancel_my_order(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let id = parse_uuid_param(ctx.param("id"), "order")?;
            let body: Option<CancelOrderRequest> = parse_optional_json_body(&mut req).await?;
            let reason = body
                .and_then(|b| b.reason)
                .unwrap_or_else(|| "Cancelled by customer".into());
            let order =
                OrderService::cancel_order(&ctx.data, auth.user_id, &auth.role, id, reason).await?;
            Ok(json_ok(&order)?)
        }
        .await,
    )
}

pub async fn stream_order_status(
    req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let id = parse_uuid_param(ctx.param("id"), "order")?;
            let _initial =
                OrderService::get_order_authorized(&ctx.data, id, auth.user_id, &auth.role).await?;
            Ok(super::sse_fallback_response()?)
        }
        .await,
    )
}
