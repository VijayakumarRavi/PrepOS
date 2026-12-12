use crate::app_state::AppState;
use crate::config::AppConfig;
use crate::error::{AppError, AppResult};
use crate::infra::db::{col, pg_query_opt};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::Deserialize;
use uuid::Uuid;
use worker::{CacheMode, Fetch, Request, RequestInit, RequestRedirect};

#[derive(Debug, Clone)]
pub struct AuthenticatedUser {
    pub user_id: Uuid,
    pub role: String,
    pub has_password: bool,
    pub mfa_enabled: bool,
}

#[derive(Deserialize)]
struct SupabaseUser {
    id: Uuid,
    email: Option<String>,
    email_confirmed_at: Option<String>,
    is_anonymous: bool,
}

#[derive(Deserialize)]
struct SessionClaims {
    sub: Uuid,
    session_id: Uuid,
    aal: String,
    aud: String,
    role: String,
    client_id: Option<String>,
}

fn invalid_session() -> AppError {
    AppError::Unauthorized("Session expired or invalid".into())
}

fn bearer_token(header: &str) -> AppResult<&str> {
    let (scheme, value) = header.split_once(' ').ok_or_else(invalid_session)?;
    if !scheme.eq_ignore_ascii_case("Bearer")
        || value.is_empty()
        || value.len() > 32768
        || value.bytes().any(|b| b.is_ascii_whitespace())
    {
        return Err(invalid_session());
    }
    Ok(value)
}

// /user verifies the signature and expiry of this exact JWT against the configured project.
// Only after that check may we read its session and assurance claims.
async fn verified_user(config: &AppConfig, token: &str) -> AppResult<SupabaseUser> {
    if config.supabase_url.is_empty() || config.supabase_publishable_key.is_empty() {
        return Err(AppError::Internal(
            "Supabase Auth bindings are missing".into(),
        ));
    }
    let mut init = RequestInit::new();
    init.with_redirect(RequestRedirect::Error)
        .with_cache(CacheMode::NoStore);
    init.headers
        .set("apikey", &config.supabase_publishable_key)?;
    init.headers
        .set("Authorization", &format!("Bearer {token}"))?;
    let url = format!("{}/auth/v1/user", config.supabase_url);
    let req = Request::new_with_init(&url, &init)?;
    let mut response = Fetch::Request(req)
        .send()
        .await
        .map_err(|_| AppError::Internal("Supabase Auth is unavailable".into()))?;
    match response.status_code() {
        200 => response
            .json()
            .await
            .map_err(|_| AppError::Internal("Invalid response from Supabase Auth".into())),
        401 | 403 => Err(invalid_session()),
        _ => Err(AppError::Internal("Supabase Auth is unavailable".into())),
    }
}

fn session_claims(token: &str, user: &SupabaseUser) -> AppResult<SessionClaims> {
    let payload = token.split('.').nth(1).ok_or_else(invalid_session)?;
    let bytes = URL_SAFE_NO_PAD
        .decode(payload)
        .map_err(|_| invalid_session())?;
    let claims: SessionClaims = serde_json::from_slice(&bytes).map_err(|_| invalid_session())?;
    if claims.sub != user.id
        || claims.aud != "authenticated"
        || claims.role != "authenticated"
        || claims.client_id.is_some()
        || !matches!(claims.aal.as_str(), "aal1" | "aal2")
        || user.is_anonymous
    {
        return Err(invalid_session());
    }
    if user.email.as_deref().unwrap_or("").is_empty() || user.email_confirmed_at.is_none() {
        return Err(AppError::EmailNotVerified(
            "Please verify your email address before continuing".into(),
        ));
    }
    Ok(claims)
}

fn check_access(active: bool, legacy_mfa: bool, mfa_enabled: bool, aal: &str) -> AppResult<()> {
    if !active {
        return Err(AppError::Forbidden("Account is deactivated".into()));
    }
    if legacy_mfa {
        return Err(AppError::Forbidden(
            "Contact the kitchen to recover your existing two-factor account".into(),
        ));
    }
    if mfa_enabled && aal != "aal2" {
        return Err(AppError::Forbidden(
            "Complete two-factor verification before continuing".into(),
        ));
    }
    Ok(())
}

pub async fn require_auth(state: &AppState, req: &Request) -> AppResult<AuthenticatedUser> {
    let header = req
        .headers()
        .get("Authorization")?
        .ok_or_else(invalid_session)?;
    let token = bearer_token(&header)?;
    let user = verified_user(&state.config, token).await?;
    let claims = session_claims(token, &user)?;

    // Check the live session so sign-out revokes a still-unexpired access token.
    // Hyperdrive query caching is disabled for this connection.
    let db = state.db().await?;
    let row = pg_query_opt(
        &*db,
        "SELECT p.role, p.is_active, p.totp_enabled,
                EXISTS (SELECT 1 FROM auth.mfa_factors f WHERE f.user_id = p.id AND f.status = 'verified'),
                COALESCE(u.encrypted_password <> '', false)
         FROM public.users p
         JOIN auth.users u ON u.id = p.id
         JOIN auth.sessions s ON s.user_id = p.id AND s.id = $2
         WHERE p.id = $1 AND (u.banned_until IS NULL OR u.banned_until <= now())",
        &[&user.id, &claims.session_id],
    ).await?.ok_or_else(invalid_session)?;

    let mfa_enabled = col(&row, 3)?;
    check_access(col(&row, 1)?, col(&row, 2)?, mfa_enabled, &claims.aal)?;
    Ok(AuthenticatedUser {
        user_id: user.id,
        role: col(&row, 0)?,
        mfa_enabled,
        has_password: col(&row, 4)?,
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn verified() -> SupabaseUser {
        SupabaseUser {
            id: Uuid::new_v4(),
            email: Some("chef@example.com".into()),
            email_confirmed_at: Some("2026-01-01T00:00:00Z".into()),
            is_anonymous: false,
        }
    }

    fn token(claims: &Value) -> String {
        format!(
            "header.{}.signature",
            URL_SAFE_NO_PAD.encode(claims.to_string())
        )
    }

    fn claims(user: &SupabaseUser) -> Value {
        json!({"sub": user.id, "session_id": Uuid::new_v4(), "aud": "authenticated",
            "role": "authenticated", "aal": "aal1"})
    }

    #[test]
    fn requires_a_single_bearer_credential() {
        assert_eq!(
            bearer_token("bearer valid.jwt.value").unwrap(),
            "valid.jwt.value"
        );
        for header in [
            "",
            "Basic abc",
            "Bearer ",
            "Bearer two tokens",
            "Bearer one\tmore",
        ] {
            assert!(bearer_token(header).is_err());
        }
    }

    #[test]
    fn only_first_party_user_sessions_match_the_verified_subject() {
        let user = verified();
        let expected = claims(&user);
        let session = session_claims(&token(&expected), &user).unwrap();
        assert_eq!(session.session_id.to_string(), expected["session_id"]);
        for (field, bad) in [
            ("sub", json!(Uuid::new_v4())),
            ("role", json!("service_role")),
            ("aud", json!("some-other-client")),
            ("session_id", Value::Null),
            ("aal", json!("unknown")),
            ("client_id", json!(Uuid::new_v4())),
        ] {
            let mut invalid = expected.clone();
            invalid[field] = bad;
            assert!(session_claims(&token(&invalid), &user).is_err(), "{field}");
        }
        assert!(session_claims("old-opaque-session", &user).is_err());
    }

    #[test]
    fn rejects_anonymous_and_unverified_accounts() {
        let mut user = verified();
        let access = token(&claims(&user));
        user.is_anonymous = true;
        assert_eq!(
            session_claims(&access, &user).err().unwrap().status_code(),
            401
        );
        user.is_anonymous = false;
        user.email_confirmed_at = None;
        assert!(matches!(
            session_claims(&access, &user),
            Err(AppError::EmailNotVerified(_))
        ));
    }

    #[test]
    fn current_and_legacy_mfa_cannot_be_bypassed() {
        assert!(check_access(true, false, false, "aal1").is_ok());
        assert!(check_access(true, false, true, "aal1").is_err());
        assert!(check_access(true, false, true, "aal2").is_ok());
        assert!(check_access(true, true, false, "aal1").is_err());
        assert!(check_access(true, true, true, "aal2").is_err());
        assert!(check_access(false, false, true, "aal2").is_err());
    }
}
