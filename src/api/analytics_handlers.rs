use crate::app_state::AppState;
use crate::auth::middleware::require_admin;
use crate::domain::analytics_service::{AnalyticsService, CreateExpenseRequest};
use crate::error::AppError;
use crate::http_utils::{finish_result, json_created, json_ok, parse_json_body, query_map};
use serde_json::json;
use worker::{Request, Response, Result as WorkerResult, RouteContext};

pub async fn get_sales_analytics(
    req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let _admin = require_admin(&ctx.data, &req).await?;
            let q = query_map(&req);
            let days = q
                .get("days")
                .filter(|v| !v.is_empty())
                .map(|v| v.parse::<i32>())
                .transpose()
                .map_err(|_| AppError::BadRequest("Invalid days parameter".into()))?
                .unwrap_or(30);
            let db = ctx.data.db().await?;
            let report =
                AnalyticsService::get_sales_report(&db, &ctx.data.config.kitchen_timezone, days)
                    .await?;
            Ok(json_ok(&report)?)
        }
        .await,
    )
}

pub async fn list_expenses(req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let _admin = require_admin(&ctx.data, &req).await?;
            let db = ctx.data.db().await?;
            let expenses = AnalyticsService::list_expenses(&db).await?;
            Ok(json_ok(&json!({ "expenses": expenses }))?)
        }
        .await,
    )
}

pub async fn create_expense(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let _admin = require_admin(&ctx.data, &req).await?;
            let body: CreateExpenseRequest = parse_json_body(&mut req).await?;
            let db = ctx.data.db().await?;
            let exp = AnalyticsService::create_expense(&db, body).await?;
            Ok(json_created(&exp)?)
        }
        .await,
    )
}
