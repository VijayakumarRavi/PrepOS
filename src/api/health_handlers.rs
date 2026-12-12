use crate::app_state::AppState;
use crate::infra::db::pg_query_one;
use serde_json::json;
use worker::{Request, Response, Result as WorkerResult, RouteContext};

pub async fn health_check(_req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    let db_ok = match ctx.data.db().await {
        Ok(db) => pg_query_one(&*db, "SELECT 1", &[]).await.is_ok(),
        Err(_) => false,
    };
    let redis_ok = ctx.data.redis.ping().await.is_ok();
    let status = if db_ok && redis_ok { 200 } else { 503 };

    Ok(Response::from_json(&json!({
        "status": if db_ok && redis_ok { "ok" } else { "degraded" },
        "database": db_ok,
        "cache": redis_ok
    }))?
    .with_status(status))
}
