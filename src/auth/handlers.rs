use crate::app_state::AppState;
use crate::auth::middleware::require_auth;
use crate::auth::service::{CreateAddressRequest, ProfileService, UpdateProfileRequest};
use crate::error::AppError;
use crate::http_utils::{
    finish_result, json_created, json_ok, parse_json_body, parse_uuid_param, read_uploaded_image,
};
use serde_json::json;
use worker::{Headers, Request, Response, Result as WorkerResult, RouteContext};

pub async fn get_profile(req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let profile = ProfileService::get_profile(&ctx.data, &auth).await?;
            Ok(json_ok(&profile)?)
        }
        .await,
    )
}

pub async fn update_profile(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let body: UpdateProfileRequest = parse_json_body(&mut req).await?;
            let profile = ProfileService::update_profile(&ctx.data, &auth, body).await?;
            Ok(json_ok(&profile)?)
        }
        .await,
    )
}

pub async fn upload_avatar(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let bytes = read_uploaded_image(&mut req, &["avatar", "file"]).await?;
            let profile = ProfileService::update_avatar(&ctx.data, &auth, &bytes).await?;
            Ok(json_ok(&profile)?)
        }
        .await,
    )
}

pub async fn list_addresses(req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let addresses = ProfileService::list_addresses(&ctx.data, auth.user_id).await?;
            Ok(json_ok(&json!({ "addresses": addresses }))?)
        }
        .await,
    )
}

pub async fn create_address(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let body: CreateAddressRequest = parse_json_body(&mut req).await?;
            let addr = ProfileService::create_address(&ctx.data, auth.user_id, body).await?;
            Ok(json_created(&addr)?)
        }
        .await,
    )
}

pub async fn set_default_address(
    req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let id = parse_uuid_param(ctx.param("id"), "address")?;
            let addr = ProfileService::set_default_address(&ctx.data, auth.user_id, id).await?;
            Ok(json_ok(&addr)?)
        }
        .await,
    )
}

pub async fn delete_address(req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let id = parse_uuid_param(ctx.param("id"), "address")?;
            ProfileService::delete_address(&ctx.data, auth.user_id, id).await?;
            Ok(json_ok(&json!({ "message": "Address removed" }))?)
        }
        .await,
    )
}

pub async fn serve_media(_req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let key = ctx
                .param("key")
                .ok_or_else(|| AppError::NotFound("Missing media key".into()))?
                .clone();
            let (bytes, content_type) = ctx.data.storage.get_object(&key).await?;
            let headers = Headers::new();
            headers.set("Content-Type", &content_type)?;
            headers.set("Cache-Control", "public, max-age=31536000, immutable")?;
            headers.set("X-Content-Type-Options", "nosniff")?;
            Ok(Response::from_bytes(bytes)?.with_headers(headers))
        }
        .await,
    )
}
