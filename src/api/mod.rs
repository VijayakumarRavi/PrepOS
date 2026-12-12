pub mod analytics_handlers;
pub mod health_handlers;
pub mod inventory_handlers;
pub mod kitchen_handlers;
pub mod menu_handlers;
pub mod order_handlers;
pub mod review_handlers;

use worker::{Headers, Response, Result as WorkerResult};

pub fn sse_fallback_response() -> WorkerResult<Response> {
    let headers = Headers::new();
    headers.set("Content-Type", "text/event-stream")?;
    headers.set("Cache-Control", "no-cache")?;
    headers.set("X-Accel-Buffering", "no")?;
    Ok(Response::ok("retry: 10000\n: workers-stateless\n\n")?.with_headers(headers))
}
