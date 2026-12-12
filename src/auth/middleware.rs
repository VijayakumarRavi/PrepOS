use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::http_utils::extract_cookie;
use crate::infra::db::{col, pg_query_opt};
use uuid::Uuid;
use worker::Request;

pub const SESSION_COOKIE_NAME: &str = "prepos_session";

#[derive(Debug, Clone)]
pub struct AuthenticatedUser {
    pub user_id: Uuid,
    pub email: String,
    pub role: String,
    pub session_token: String,
}

pub fn extract_token(req: &Request) -> Option<String> {
    if let Some(cookie) = extract_cookie(req, SESSION_COOKIE_NAME) {
        return Some(cookie);
    }
    if let Ok(Some(auth_hdr)) = req.headers().get("Authorization") {
        if let Some(bearer) = auth_hdr.strip_prefix("Bearer ") {
            let val = bearer.trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

pub async fn require_auth(state: &AppState, req: &Request) -> AppResult<AuthenticatedUser> {
    let token = extract_token(req)
        .ok_or_else(|| AppError::Unauthorized("Authentication required".into()))?;

    let sess = state
        .redis
        .get_session(&token)
        .await?
        .ok_or_else(|| AppError::Unauthorized("Session expired or invalid".into()))?;

    let db = state.db().await?;
    let row = pg_query_opt(
        &*db,
        "SELECT role, email_verified, is_active FROM users WHERE id = $1",
        &[&sess.user_id],
    )
    .await?
    .ok_or_else(|| AppError::Unauthorized("Account no longer exists".into()))?;

    let role: String = col(&row, 0)?;
    let email_verified: bool = col(&row, 1)?;
    let is_active: bool = col(&row, 2)?;

    if !is_active {
        return Err(AppError::Forbidden("Account is deactivated".into()));
    }
    if !email_verified {
        return Err(AppError::EmailNotVerified(
            "Please verify your email address before continuing".into(),
        ));
    }

    Ok(AuthenticatedUser {
        user_id: sess.user_id,
        email: sess.email,
        role,
        session_token: token,
    })
}

pub async fn require_staff(state: &AppState, req: &Request) -> AppResult<AuthenticatedUser> {
    let user = require_auth(state, req).await?;
    if user.role != "kitchen_staff" && user.role != "admin" {
        return Err(AppError::Forbidden(
            "Kitchen staff or admin role required".into(),
        ));
    }
    Ok(user)
}

pub async fn require_admin(state: &AppState, req: &Request) -> AppResult<AuthenticatedUser> {
    let user = require_auth(state, req).await?;
    if user.role != "admin" {
        return Err(AppError::Forbidden("Admin privileges required".into()));
    }
    Ok(user)
}
