pub mod api;
pub mod app_state;
pub mod auth;
pub mod config;
pub mod domain;
pub mod error;
pub mod http_utils;
pub mod infra;

use crate::app_state::AppState;
use crate::error::AppError;
use crate::http_utils::build_cors_preflight;
use worker::{
    event, Context, Env, Headers, Method, Request, Response, Result as WorkerResult, Router,
};

fn request_origin_from_url(req: &Request) -> String {
    let Ok(url) = req.url() else {
        return "http://localhost:8787".to_string();
    };
    let scheme = url.scheme();
    let host = url.host_str().unwrap_or("localhost");
    match url.port() {
        Some(port) => format!("{scheme}://{host}:{port}"),
        None => format!("{scheme}://{host}"),
    }
}

fn is_mutating_method(method: &Method) -> bool {
    matches!(
        method,
        Method::Post | Method::Put | Method::Patch | Method::Delete
    )
}

fn client_ip(req: &Request) -> String {
    req.headers()
        .get("CF-Connecting-IP")
        .ok()
        .flatten()
        .or_else(|| {
            req.headers()
                .get("X-Forwarded-For")
                .ok()
                .flatten()
                .and_then(|v| v.split(',').next().map(|s| s.trim().to_string()))
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

fn check_csrf_headers(req: &Request, state: &AppState, is_prod: bool) -> Result<(), AppError> {
    if !is_prod || !is_mutating_method(&req.method()) {
        return Ok(());
    }
    if let Ok(Some(origin)) = req.headers().get("Origin") {
        if origin.trim_end_matches('/') != state.config.public_app_url {
            return Err(AppError::Forbidden("Cross-origin request rejected".into()));
        }
    }
    if let Ok(Some(sec_fetch_site)) = req.headers().get("Sec-Fetch-Site") {
        if sec_fetch_site.eq_ignore_ascii_case("cross-site") {
            return Err(AppError::Forbidden(
                "Cross-site mutation request rejected".into(),
            ));
        }
    }
    Ok(())
}

async fn apply_public_ip_rate_limit(req: &Request, state: &AppState) -> Result<(), AppError> {
    if req.method() != Method::Post {
        return Ok(());
    }
    let path = req.path();
    let limit = match path.as_str() {
        "/api/v1/auth/register" | "/api/v1/auth/resend-verification" => {
            Some(("auth_email_ip", 8_u64, 300_i64))
        }
        "/api/v1/auth/forgot-password" => Some(("auth_reset_ip", 8_u64, 300_i64)),
        "/api/v1/auth/reset-password" | "/api/v1/auth/verify-email" | "/api/v1/auth/login/2fa" => {
            Some(("auth_token_ip", 20_u64, 300_i64))
        }
        _ => None,
    };
    if let Some((bucket, max, window)) = limit {
        let ip = client_ip(req);
        if !state
            .redis
            .check_rate_limit(bucket, &ip, max, window)
            .await?
        {
            return Err(AppError::TooManyRequests(
                "Too many requests from this network. Please try again shortly.".into(),
            ));
        }
    }
    Ok(())
}

fn apply_api_security_headers(resp: Response) -> WorkerResult<Response> {
    let headers = Headers::new();
    let mut has_cache_control = false;
    for (k, v) in resp.headers().entries() {
        if k.eq_ignore_ascii_case("cache-control") {
            has_cache_control = true;
        }
        let _ = headers.append(&k, &v);
    }
    if !has_cache_control {
        headers.set(
            "Cache-Control",
            "no-store, no-cache, must-revalidate, private",
        )?;
        headers.set("Pragma", "no-cache")?;
    }
    headers.set("X-Content-Type-Options", "nosniff")?;
    headers.set("X-Frame-Options", "DENY")?;
    headers.set("Referrer-Policy", "strict-origin-when-cross-origin")?;
    Ok(resp.with_headers(headers))
}

#[event(fetch)]
pub async fn main(req: Request, env: Env, ctx: Context) -> WorkerResult<Response> {
    let origin = request_origin_from_url(&req);
    let is_prod = env
        .var("ENVIRONMENT")
        .ok()
        .is_some_and(|v| v.to_string() == "production");

    let state = match AppState::from_worker(env.clone(), ctx, &origin) {
        Ok(s) => s,
        Err(err) => return err.into_worker_response(),
    };

    if req.method() == Method::Options {
        return build_cors_preflight(&req, &state);
    }

    if req.path() != "/api/v1/health" {
        if let Err(msg) = state.config.validate_production(is_prod) {
            return apply_api_security_headers(
                AppError::Internal(format!("Invalid production config: {msg}"))
                    .into_worker_response()?,
            );
        }
    }

    if let Err(err) = check_csrf_headers(&req, &state, is_prod) {
        return apply_api_security_headers(err.into_worker_response()?);
    }

    if let Err(err) = apply_public_ip_rate_limit(&req, &state).await {
        return apply_api_security_headers(err.into_worker_response()?);
    }

    let router = Router::with_data(state)
        .get_async("/api/v1/health", api::health_handlers::health_check)
        // Auth & Identity
        .post_async("/api/v1/auth/register", auth::handlers::register)
        .post_async(
            "/api/v1/auth/verify-email",
            auth::handlers::verify_email_post,
        )
        .get_async(
            "/api/v1/auth/verify-email",
            auth::handlers::verify_email_get,
        )
        .post_async(
            "/api/v1/auth/resend-verification",
            auth::handlers::resend_verification,
        )
        .post_async("/api/v1/auth/login", auth::handlers::login)
        .post_async("/api/v1/auth/login/2fa", auth::handlers::login_2fa)
        .post_async("/api/v1/auth/logout", auth::handlers::logout)
        .post_async(
            "/api/v1/auth/forgot-password",
            auth::handlers::forgot_password,
        )
        .post_async(
            "/api/v1/auth/reset-password",
            auth::handlers::reset_password,
        )
        .get_async("/api/v1/auth/providers", auth::handlers::oauth_providers)
        .get_async(
            "/api/v1/auth/oauth/:provider/start",
            auth::handlers::oauth_start,
        )
        .get_async(
            "/api/v1/auth/oauth/:provider/callback",
            auth::handlers::oauth_callback,
        )
        // Protected Profile & R2 Media
        .get_async("/api/v1/profile", auth::handlers::get_profile)
        .patch_async("/api/v1/profile", auth::handlers::update_profile)
        .post_async("/api/v1/profile/avatar", auth::handlers::upload_avatar)
        .post_async(
            "/api/v1/profile/change-password",
            auth::handlers::change_password,
        )
        .post_async("/api/v1/profile/2fa/setup", auth::handlers::setup_2fa)
        .post_async("/api/v1/profile/2fa/enable", auth::handlers::enable_2fa)
        .post_async("/api/v1/profile/2fa/disable", auth::handlers::disable_2fa)
        .get_async("/api/v1/profile/addresses", auth::handlers::list_addresses)
        .post_async("/api/v1/profile/addresses", auth::handlers::create_address)
        .patch_async(
            "/api/v1/profile/addresses/:id/default",
            auth::handlers::set_default_address,
        )
        .delete_async(
            "/api/v1/profile/addresses/:id",
            auth::handlers::delete_address,
        )
        .get_async("/api/v1/media/*key", auth::handlers::serve_media)
        // Customer Menu & Orders
        .get_async("/api/v1/menu", api::menu_handlers::get_public_menu)
        .post_async("/api/v1/orders", api::order_handlers::place_order)
        .get_async("/api/v1/orders", api::order_handlers::list_my_orders)
        .get_async("/api/v1/orders/:id", api::order_handlers::get_order_detail)
        .post_async(
            "/api/v1/orders/:id/cancel",
            api::order_handlers::cancel_my_order,
        )
        .get_async(
            "/api/v1/orders/:id/stream",
            api::order_handlers::stream_order_status,
        )
        // Kitchen / Partner Console
        .get_async(
            "/api/v1/kitchen/orders",
            api::kitchen_handlers::list_kitchen_orders,
        )
        .get_async(
            "/api/v1/kitchen/order-history",
            api::kitchen_handlers::order_history,
        )
        .post_async(
            "/api/v1/kitchen/orders",
            api::kitchen_handlers::create_partner_order,
        )
        .patch_async(
            "/api/v1/kitchen/orders/:id/status",
            api::kitchen_handlers::update_kitchen_order_status,
        )
        .get_async(
            "/api/v1/kitchen/settings",
            api::kitchen_handlers::get_kitchen_settings,
        )
        .patch_async(
            "/api/v1/kitchen/settings",
            api::kitchen_handlers::update_kitchen_settings,
        )
        .get_async(
            "/api/v1/kitchen/stream",
            api::kitchen_handlers::stream_kitchen_events,
        )
        // Inventory & Ledger
        .get_async(
            "/api/v1/inventory",
            api::inventory_handlers::list_ingredients,
        )
        .post_async(
            "/api/v1/inventory",
            api::inventory_handlers::create_ingredient,
        )
        .patch_async(
            "/api/v1/inventory/:id",
            api::inventory_handlers::update_ingredient,
        )
        .post_async(
            "/api/v1/inventory/:id/adjust",
            api::inventory_handlers::adjust_ingredient_stock,
        )
        .get_async(
            "/api/v1/inventory/transactions",
            api::inventory_handlers::list_inventory_transactions,
        )
        // Admin Menu, Sales & Expenses
        .get_async("/api/v1/admin/menu", api::menu_handlers::get_admin_menu)
        .post_async(
            "/api/v1/admin/categories",
            api::menu_handlers::create_category,
        )
        .post_async("/api/v1/admin/menu", api::menu_handlers::create_menu_item)
        .patch_async(
            "/api/v1/admin/menu/:id",
            api::menu_handlers::update_menu_item,
        )
        .post_async(
            "/api/v1/admin/menu/:id/image",
            api::menu_handlers::upload_menu_item_image,
        )
        .get_async(
            "/api/v1/admin/analytics",
            api::analytics_handlers::get_sales_analytics,
        )
        .get_async(
            "/api/v1/admin/expenses",
            api::analytics_handlers::list_expenses,
        )
        .post_async(
            "/api/v1/admin/expenses",
            api::analytics_handlers::create_expense,
        )
        // Reviews & NSFW Moderation
        .get_async("/api/v1/reviews", api::review_handlers::list_public_reviews)
        .post_async("/api/v1/reviews", api::review_handlers::create_review)
        .post_async(
            "/api/v1/reviews/:id/images",
            api::review_handlers::upload_review_image,
        )
        .post_async(
            "/api/v1/reviews/:id/report",
            api::review_handlers::report_review,
        )
        .get_async(
            "/api/v1/admin/reviews",
            api::review_handlers::list_admin_reviews,
        )
        .patch_async(
            "/api/v1/admin/reviews/:id/moderate",
            api::review_handlers::moderate_review,
        )
        .post_async(
            "/api/v1/admin/reviews/:id/reply",
            api::review_handlers::reply_to_review,
        );

    let resp = router.run(req, env).await?;
    apply_api_security_headers(resp)
}
