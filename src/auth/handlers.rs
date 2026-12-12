use crate::app_state::AppState;
use crate::auth::middleware::{extract_token, require_auth, SESSION_COOKIE_NAME};
use crate::auth::service::{
    AuthService, ChangePasswordRequest, CreateAddressRequest, Disable2faRequest, EmailOnlyRequest,
    LoginOutcome, LoginRequest, RegisterRequest, ResetPasswordRequest, TotpCodeRequest,
    UpdateProfileRequest, Verify2faLoginRequest, VerifyEmailRequest,
};
use crate::error::AppError;
use crate::http_utils::{
    extract_cookie, finish_result, format_cookie, json_accepted, json_created, json_ok,
    parse_json_body, parse_uuid_param, query_map, read_uploaded_image, redirect_found,
    with_set_cookies,
};
use crate::infra::redis_store::RedisStore;
use serde_json::json;
use worker::{Headers, Request, Response, Result as WorkerResult, RouteContext};

const OAUTH_BROWSER_COOKIE: &str = "prepos_oauth_browser";
const OAUTH_MFA_COOKIE: &str = "prepos_oauth_mfa";

fn auth_cookie(
    name: &'static str,
    path: &'static str,
    token: &str,
    state: &AppState,
    max_age_secs: i64,
) -> String {
    format_cookie(name, path, token, state.config.cookie_secure, max_age_secs)
}

fn build_session_cookie(token: &str, state: &AppState, max_age_secs: i64) -> String {
    auth_cookie(SESSION_COOKIE_NAME, "/", token, state, max_age_secs)
}

pub async fn register(mut req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(async {
        let body: RegisterRequest = parse_json_body(&mut req).await?;
        let user = AuthService::register(&ctx.data, body).await?;
        Ok(json_created(&json!({
            "message": "Registration successful. Check your email to verify your account before logging in.",
            "user": user
        }))?)
    }
    .await)
}

pub async fn verify_email_post(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let body: VerifyEmailRequest = parse_json_body(&mut req).await?;
            AuthService::verify_email(&ctx.data, &body.token).await?;
            Ok(json_ok(&json!({
                "message": "Email verified successfully. You may now sign in."
            }))?)
        }
        .await,
    )
}

pub async fn verify_email_get(req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let q = query_map(&req);
            let token = q
                .get("token")
                .ok_or_else(|| AppError::BadRequest("Missing verification token".into()))?;
            AuthService::verify_email(&ctx.data, token).await?;
            Ok(json_ok(&json!({
                "message": "Email verified successfully. You may now sign in."
            }))?)
        }
        .await,
    )
}

pub async fn resend_verification(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(async {
        let body: EmailOnlyRequest = parse_json_body(&mut req).await?;
        AuthService::resend_verification(&ctx.data, &body.email).await?;
        Ok(json_accepted(&json!({
            "message": "If an unverified account exists for that email, a verification email has been queued."
        }))?)
    }
    .await)
}

pub async fn login(mut req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let body: LoginRequest = parse_json_body(&mut req).await?;
            match AuthService::login(&ctx.data, body).await? {
                LoginOutcome::Authenticated(success) => {
                    let cookie = build_session_cookie(
                        &success.session_token,
                        &ctx.data,
                        ctx.data.config.session_ttl_secs as i64,
                    );
                    let resp = json_ok(&json!({
                        "mfa_required": false,
                        "user": success.user,
                        "token": success.session_token
                    }))?;
                    Ok(with_set_cookies(resp, &[cookie])?)
                }
                LoginOutcome::MfaRequired { mfa_token } => Ok(json_ok(&json!({
                    "mfa_required": true,
                    "mfa_token": mfa_token
                }))?),
            }
        }
        .await,
    )
}

pub async fn login_2fa(mut req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let mut body: Verify2faLoginRequest = parse_json_body(&mut req).await?;
            if body.mfa_token.is_empty() {
                body.mfa_token = extract_cookie(&req, OAUTH_MFA_COOKIE).unwrap_or_default();
            }
            let success = AuthService::verify_2fa_login(&ctx.data, body).await?;
            let sess_cookie = build_session_cookie(
                &success.session_token,
                &ctx.data,
                ctx.data.config.session_ttl_secs as i64,
            );
            let clear_mfa =
                auth_cookie(OAUTH_MFA_COOKIE, "/api/v1/auth/login/2fa", "", &ctx.data, 0);
            let resp = json_ok(&json!({
                "user": success.user,
                "token": success.session_token
            }))?;
            Ok(with_set_cookies(resp, &[sess_cookie, clear_mfa])?)
        }
        .await,
    )
}

pub async fn logout(req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            if let Some(token) = extract_token(&req) {
                let _ = ctx.data.redis.delete_session(&token).await;
            }
            let clear_cookie = build_session_cookie("", &ctx.data, 0);
            let resp = json_ok(&json!({ "message": "Signed out" }))?;
            Ok(with_set_cookies(resp, &[clear_cookie])?)
        }
        .await,
    )
}

pub async fn forgot_password(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(async {
        let body: EmailOnlyRequest = parse_json_body(&mut req).await?;
        AuthService::request_password_reset(&ctx.data, &body.email).await?;
        Ok(json_accepted(&json!({
            "message": "If an active verified account exists for that email, a reset link has been queued."
        }))?)
    }
    .await)
}

pub async fn reset_password(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let body: ResetPasswordRequest = parse_json_body(&mut req).await?;
            AuthService::reset_password(&ctx.data, body).await?;
            let clear_cookie = build_session_cookie("", &ctx.data, 0);
            let resp = json_ok(&json!({
                "message": "Password reset successfully. Please sign in with your new password."
            }))?;
            Ok(with_set_cookies(resp, &[clear_cookie])?)
        }
        .await,
    )
}

pub async fn oauth_providers(_req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    let providers = AuthService::list_oauth_providers(&ctx.data);
    json_ok(&json!({ "providers": providers }))
}

pub async fn oauth_start(req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let provider = ctx
                .param("provider")
                .ok_or_else(|| AppError::BadRequest("Missing provider".into()))?
                .clone();
            let q = query_map(&req);
            let browser = extract_cookie(&req, OAUTH_BROWSER_COOKIE)
                .filter(|v| v.len() == 48)
                .unwrap_or_else(|| RedisStore::generate_token(48));

            let auth_url = AuthService::start_oidc_login(
                &ctx.data,
                &provider,
                q.get("redirect_to").map(String::as_str),
                &browser,
            )
            .await?;

            let cookie = auth_cookie(
                OAUTH_BROWSER_COOKIE,
                "/api/v1/auth/oauth",
                &browser,
                &ctx.data,
                600,
            );
            Ok(redirect_found(&auth_url, &[cookie])?)
        }
        .await,
    )
}

pub async fn oauth_callback(req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let provider = ctx
                .param("provider")
                .ok_or_else(|| AppError::BadRequest("Missing provider".into()))?
                .clone();
            let q = query_map(&req);

            if let Some(err) = q.get("error") {
                let target = format!(
                    "{}/auth/login?error={}",
                    ctx.data.config.public_app_url,
                    urlencoding::encode(err)
                );
                return Ok(redirect_found(&target, &[])?);
            }

            let code = q
                .get("code")
                .map(String::as_str)
                .ok_or_else(|| AppError::BadRequest("Missing OAuth authorization code".into()))?;
            let state_param = q
                .get("state")
                .map(String::as_str)
                .ok_or_else(|| AppError::BadRequest("Missing OAuth state".into()))?;

            let browser = extract_cookie(&req, OAUTH_BROWSER_COOKIE).ok_or_else(|| {
                AppError::Unauthorized("OAuth sign-in must finish in the same browser".into())
            })?;

            let (outcome, redirect_to) = AuthService::handle_oidc_callback(
                &ctx.data,
                &provider,
                code,
                state_param,
                &browser,
            )
            .await?;

            let (cookie, target) = match outcome {
                LoginOutcome::Authenticated(success) => (
                    build_session_cookie(
                        &success.session_token,
                        &ctx.data,
                        ctx.data.config.session_ttl_secs as i64,
                    ),
                    format!("{}{}", ctx.data.config.public_app_url, redirect_to),
                ),
                LoginOutcome::MfaRequired { mfa_token } => (
                    auth_cookie(
                        OAUTH_MFA_COOKIE,
                        "/api/v1/auth/login/2fa",
                        &mfa_token,
                        &ctx.data,
                        300,
                    ),
                    format!(
                        "{}/auth/login?oauth_mfa=1&next={}",
                        ctx.data.config.public_app_url,
                        urlencoding::encode(&redirect_to),
                    ),
                ),
            };

            Ok(redirect_found(&target, &[cookie])?)
        }
        .await,
    )
}

pub async fn get_profile(req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let profile = AuthService::get_profile(&ctx.data, auth.user_id).await?;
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
            let profile = AuthService::update_profile(&ctx.data, auth.user_id, body).await?;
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
            let profile = AuthService::update_avatar(&ctx.data, auth.user_id, &bytes).await?;
            Ok(json_ok(&profile)?)
        }
        .await,
    )
}

pub async fn change_password(
    mut req: Request,
    ctx: RouteContext<AppState>,
) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let body: ChangePasswordRequest = parse_json_body(&mut req).await?;
            let new_token = AuthService::change_password(&ctx.data, auth.user_id, body).await?;
            let cookie = build_session_cookie(
                &new_token,
                &ctx.data,
                ctx.data.config.session_ttl_secs as i64,
            );
            let resp = json_ok(&json!({
                "message": "Password changed successfully. Other sessions have been signed out.",
                "token": new_token
            }))?;
            Ok(with_set_cookies(resp, &[cookie])?)
        }
        .await,
    )
}

pub async fn setup_2fa(req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let res = AuthService::setup_2fa(&ctx.data, auth.user_id).await?;
            Ok(json_ok(&res)?)
        }
        .await,
    )
}

pub async fn enable_2fa(mut req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let body: TotpCodeRequest = parse_json_body(&mut req).await?;
            let backup_codes = AuthService::enable_2fa(&ctx.data, auth.user_id, &body.code).await?;
            Ok(json_ok(&json!({
                "message": "Two-factor authentication enabled.",
                "backup_codes": backup_codes
            }))?)
        }
        .await,
    )
}

pub async fn disable_2fa(mut req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let body: Disable2faRequest = parse_json_body(&mut req).await?;
            AuthService::disable_2fa(&ctx.data, auth.user_id, body).await?;
            Ok(json_ok(&json!({
                "message": "Two-factor authentication disabled."
            }))?)
        }
        .await,
    )
}

pub async fn list_addresses(req: Request, ctx: RouteContext<AppState>) -> WorkerResult<Response> {
    finish_result(
        async {
            let auth = require_auth(&ctx.data, &req).await?;
            let addresses = AuthService::list_addresses(&ctx.data, auth.user_id).await?;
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
            let addr = AuthService::create_address(&ctx.data, auth.user_id, body).await?;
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
            let addr = AuthService::set_default_address(&ctx.data, auth.user_id, id).await?;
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
            AuthService::delete_address(&ctx.data, auth.user_id, id).await?;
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
