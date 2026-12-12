use crate::app_state::AppState;
use crate::auth::oidc::{OidcClient, VerifiedOidcUser};
use crate::auth::password::{dummy_verify, hash_password, verify_password};
use crate::auth::totp::{
    build_otpauth_and_svg, consume_backup_code, current_totp_step, generate_backup_codes,
    generate_totp_secret_base32, verify_totp_code,
};
use crate::config::OidcProviderConfig;
use crate::domain::seed::bootstrap_admin_if_configured;
use crate::error::{AppError, AppResult};
use crate::infra::db::{
    col, pg_exec, pg_fetch_all, pg_fetch_one, pg_fetch_opt, pg_query_one, pg_query_opt, FromPgRow,
};
use crate::infra::mailer::{EmailJob, EmailKind};
use crate::infra::redis_store::{OidcStateRecord, RedisStore, SessionData};
use crate::infra::storage::validate_image_bytes;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio_postgres::Row as PgRow;
use uuid::Uuid;

const USER_SELECT_COLS: &str = "id, email, password_hash, full_name, phone, default_address, address_label,
    address_details, default_lat, default_lng, delivery_notes,
    role, email_verified, avatar_r2_key, is_active, totp_secret, totp_enabled, totp_backup_codes, created_at";

const ADDRESS_SELECT_COLS: &str = "id, user_id, label, map_address, address_details, lat, lng,
    receiver_name, receiver_phone, is_default, created_at";

#[derive(Debug, Clone)]
struct UserRow {
    id: Uuid,
    email: String,
    password_hash: Option<String>,
    full_name: String,
    phone: String,
    default_address: String,
    address_label: String,
    address_details: String,
    default_lat: Option<f64>,
    default_lng: Option<f64>,
    delivery_notes: String,
    role: String,
    email_verified: bool,
    avatar_r2_key: Option<String>,
    is_active: bool,
    totp_secret: Option<String>,
    totp_enabled: bool,
    totp_backup_codes: serde_json::Value,
    created_at: DateTime<Utc>,
}

impl FromPgRow for UserRow {
    fn from_row(row: &PgRow) -> AppResult<Self> {
        Ok(Self {
            id: col(row, 0)?,
            email: col(row, 1)?,
            password_hash: col(row, 2)?,
            full_name: col(row, 3)?,
            phone: col(row, 4)?,
            default_address: col(row, 5)?,
            address_label: col(row, 6)?,
            address_details: col(row, 7)?,
            default_lat: col(row, 8)?,
            default_lng: col(row, 9)?,
            delivery_notes: col(row, 10)?,
            role: col(row, 11)?,
            email_verified: col(row, 12)?,
            avatar_r2_key: col(row, 13)?,
            is_active: col(row, 14)?,
            totp_secret: col(row, 15)?,
            totp_enabled: col(row, 16)?,
            totp_backup_codes: col(row, 17)?,
            created_at: col(row, 18)?,
        })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct UserProfileDto {
    pub id: Uuid,
    pub email: String,
    pub full_name: String,
    pub phone: String,
    pub default_address: String,
    pub address_label: String,
    pub address_details: String,
    pub default_lat: Option<f64>,
    pub default_lng: Option<f64>,
    pub delivery_notes: String,
    pub role: String,
    pub email_verified: bool,
    pub has_password: bool,
    pub totp_enabled: bool,
    pub avatar_url: Option<String>,
    pub avatar_storage_backend: &'static str,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub email: String,
    pub password: String,
    pub full_name: String,
    #[serde(default)]
    pub phone: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct EmailOnlyRequest {
    pub email: String,
}

#[derive(Debug, Deserialize)]
pub struct VerifyEmailRequest {
    pub token: String,
}

#[derive(Debug, Deserialize)]
pub struct ResetPasswordRequest {
    pub token: String,
    pub new_password: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProfileRequest {
    pub full_name: Option<String>,
    pub phone: Option<String>,
    pub default_address: Option<String>,
    pub address_label: Option<String>,
    pub address_details: Option<String>,
    pub default_lat: Option<f64>,
    pub default_lng: Option<f64>,
    pub delivery_notes: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct OAuthProviderDto {
    pub id: String,
    pub name: String,
    pub start_url: String,
}

#[derive(Debug, Deserialize)]
pub struct Verify2faLoginRequest {
    #[serde(default)]
    pub mfa_token: String,
    pub code: String,
}

#[derive(Debug, Deserialize)]
pub struct ChangePasswordRequest {
    pub current_password: Option<String>,
    pub new_password: String,
}

#[derive(Debug, Deserialize)]
pub struct TotpCodeRequest {
    pub code: String,
}

#[derive(Debug, Deserialize)]
pub struct Disable2faRequest {
    pub current_password: Option<String>,
    pub code: String,
}

#[derive(Debug, Serialize)]
pub struct Setup2faResponse {
    pub secret: String,
    pub otpauth_uri: String,
    pub qr_svg: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SavedAddressDto {
    pub id: Uuid,
    pub user_id: Uuid,
    pub label: String,
    pub map_address: String,
    pub address_details: String,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
    pub receiver_name: String,
    pub receiver_phone: String,
    pub is_default: bool,
    pub created_at: DateTime<Utc>,
}

impl FromPgRow for SavedAddressDto {
    fn from_row(row: &PgRow) -> AppResult<Self> {
        Ok(Self {
            id: col(row, 0)?,
            user_id: col(row, 1)?,
            label: col(row, 2)?,
            map_address: col(row, 3)?,
            address_details: col(row, 4)?,
            lat: col(row, 5)?,
            lng: col(row, 6)?,
            receiver_name: col(row, 7)?,
            receiver_phone: col(row, 8)?,
            is_default: col(row, 9)?,
            created_at: col(row, 10)?,
        })
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateAddressRequest {
    #[serde(default = "default_address_label")]
    pub label: String,
    pub map_address: String,
    #[serde(default)]
    pub address_details: String,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
    #[serde(default)]
    pub receiver_name: String,
    #[serde(default)]
    pub receiver_phone: String,
    #[serde(default)]
    pub is_default: bool,
}

fn default_address_label() -> String {
    "Home".to_string()
}

pub enum LoginOutcome {
    Authenticated(Box<LoginSuccess>),
    MfaRequired { mfa_token: String },
}

pub struct LoginSuccess {
    pub user: UserProfileDto,
    pub session_token: String,
}

pub struct AuthService;

impl AuthService {
    pub fn normalize_email(raw: &str) -> AppResult<String> {
        let email = raw.trim().to_lowercase();
        let parts: Vec<&str> = email.split('@').collect();
        if parts.len() != 2
            || parts[0].is_empty()
            || !parts[1].contains('.')
            || parts[1].starts_with('.')
            || parts[1].ends_with('.')
            || email.len() > 254
        {
            return Err(AppError::BadRequest("Invalid email address format".into()));
        }
        Ok(email)
    }

    fn to_profile_dto(state: &AppState, row: UserRow) -> UserProfileDto {
        let avatar_url = row.avatar_r2_key.as_deref().map(|k| {
            state
                .storage
                .public_url_for(k, &state.config.public_api_url)
        });
        let has_password = row.password_hash.is_some();
        UserProfileDto {
            id: row.id,
            email: row.email,
            full_name: row.full_name,
            phone: row.phone,
            default_address: row.default_address,
            address_label: row.address_label,
            address_details: row.address_details,
            default_lat: row.default_lat,
            default_lng: row.default_lng,
            delivery_notes: row.delivery_notes,
            role: row.role,
            email_verified: row.email_verified,
            has_password,
            totp_enabled: row.totp_enabled,
            avatar_url,
            avatar_storage_backend: if state.storage.is_configured() {
                "cloudflare_r2"
            } else {
                "local_fallback"
            },
            created_at: row.created_at,
        }
    }

    pub async fn register(state: &AppState, req: RegisterRequest) -> AppResult<UserProfileDto> {
        let email = Self::normalize_email(&req.email)?;
        let full_name = req.full_name.trim().to_string();
        if full_name.is_empty() || full_name.len() > 120 {
            return Err(AppError::BadRequest(
                "Full name must be between 1 and 120 characters".into(),
            ));
        }

        let password_hash = hash_password(&req.password).await?;
        let phone = req.phone.trim().to_string();

        let user = {
            let db = state.db().await?;
            let existing = pg_query_opt(
                &*db,
                "SELECT id FROM users WHERE LOWER(email) = LOWER($1)",
                &[&email],
            )
            .await?;
            if existing.is_some() {
                return Err(AppError::Conflict(
                    "An account with this email address already exists".into(),
                ));
            }

            let sql = format!(
                "INSERT INTO users (email, password_hash, full_name, phone, role, email_verified)
                 VALUES ($1, $2, $3, $4, 'customer', FALSE)
                 RETURNING {USER_SELECT_COLS}"
            );
            pg_fetch_one::<UserRow>(&*db, &sql, &[&email, &password_hash, &full_name, &phone])
                .await?
        };

        Self::dispatch_verification_email(state, user.id, &user.email, &user.full_name).await?;
        Ok(Self::to_profile_dto(state, user))
    }

    async fn dispatch_verification_email(
        state: &AppState,
        user_id: Uuid,
        email: &str,
        full_name: &str,
    ) -> AppResult<()> {
        let token = state
            .redis
            .create_verification_token(user_id, state.config.verify_ttl_secs)
            .await?;
        let verify_url = format!(
            "{}/auth/verify-email?token={}",
            state.config.public_app_url,
            urlencoding::encode(&token)
        );
        state
            .mailer
            .enqueue(EmailJob {
                to_email: email.to_string(),
                kind: EmailKind::VerifyEmail {
                    full_name: full_name.to_string(),
                    kitchen_name: "PrepOS Cloud Kitchen".to_string(),
                    verify_url,
                    expires_hours: state.config.verify_ttl_secs / 3600,
                },
            })
            .await?;
        Ok(())
    }

    pub async fn verify_email(state: &AppState, raw_token: &str) -> AppResult<()> {
        let user_id = state
            .redis
            .consume_verification_token(raw_token.trim())
            .await?
            .ok_or_else(|| {
                AppError::BadRequest("Verification token is invalid or has expired".into())
            })?;

        let db = state.db().await?;
        let updated = pg_exec(
            &*db,
            "UPDATE users
             SET email_verified = TRUE, email_verified_at = COALESCE(email_verified_at, NOW()), updated_at = NOW()
             WHERE id = $1",
            &[&user_id],
        )
        .await?;

        if updated == 0 {
            return Err(AppError::NotFound("User not found".into()));
        }
        Ok(())
    }

    pub async fn resend_verification(state: &AppState, raw_email: &str) -> AppResult<()> {
        let Ok(email) = Self::normalize_email(raw_email) else {
            return Ok(());
        };

        let row = {
            let db = state.db().await?;
            pg_query_opt(
                &*db,
                "SELECT id, full_name, email_verified FROM users WHERE LOWER(email) = LOWER($1)",
                &[&email],
            )
            .await?
        };

        if let Some(r) = row {
            let user_id: Uuid = col(&r, 0)?;
            let full_name: String = col(&r, 1)?;
            let email_verified: bool = col(&r, 2)?;
            if !email_verified
                && Self::dispatch_verification_email(state, user_id, &email, &full_name)
                    .await
                    .is_err()
            {
                worker::console_error!(
                    "{}",
                    serde_json::json!({
                        "event": "verification_email_queue_failed",
                        "user_id": user_id.to_string()
                    })
                );
            }
        }
        Ok(())
    }

    pub async fn login(state: &AppState, req: LoginRequest) -> AppResult<LoginOutcome> {
        let email = Self::normalize_email(&req.email)?;

        if state
            .config
            .bootstrap_admin_email
            .as_deref()
            .map(|b| b.eq_ignore_ascii_case(&email))
            .unwrap_or(false)
        {
            bootstrap_admin_if_configured(state).await?;
        }

        let allowed = state
            .redis
            .check_rate_limit("login", &email, 15, 300)
            .await?;
        if !allowed {
            return Err(AppError::TooManyRequests(
                "Too many login attempts. Please wait a few minutes.".into(),
            ));
        }

        let maybe_user = {
            let db = state.db().await?;
            let sql =
                format!("SELECT {USER_SELECT_COLS} FROM users WHERE LOWER(email) = LOWER($1)");
            pg_fetch_opt::<UserRow>(&*db, &sql, &[&email]).await?
        };

        let Some(user) = maybe_user else {
            dummy_verify(&req.password).await;
            return Err(AppError::Unauthorized("Invalid email or password".into()));
        };

        let Some(ref stored_hash) = user.password_hash else {
            dummy_verify(&req.password).await;
            return Err(AppError::Unauthorized(
                "This account uses social login or has no password set".into(),
            ));
        };

        if !verify_password(&req.password, stored_hash).await {
            return Err(AppError::Unauthorized("Invalid email or password".into()));
        }

        Self::finish_primary_auth(state, user).await
    }

    async fn finish_primary_auth(state: &AppState, user: UserRow) -> AppResult<LoginOutcome> {
        if !user.is_active {
            return Err(AppError::Forbidden("This account is deactivated".into()));
        }

        if !user.email_verified {
            return Err(AppError::EmailNotVerified(
                "Please verify your email address before logging in".into(),
            ));
        }

        if user.totp_enabled {
            let mfa_token = state.redis.create_mfa_challenge(user.id).await?;
            return Ok(LoginOutcome::MfaRequired { mfa_token });
        }

        Ok(LoginOutcome::Authenticated(Box::new(
            Self::issue_session(state, user).await?,
        )))
    }

    pub async fn verify_2fa_login(
        state: &AppState,
        req: Verify2faLoginRequest,
    ) -> AppResult<LoginSuccess> {
        let user_id = state
            .redis
            .consume_mfa_challenge(req.mfa_token.trim())
            .await?
            .ok_or_else(|| {
                AppError::Unauthorized(
                    "2FA challenge expired or invalid. Please sign in again.".into(),
                )
            })?;

        let user = {
            let db = state.db().await?;
            let sql = format!("SELECT {USER_SELECT_COLS} FROM users WHERE id = $1");
            pg_fetch_opt::<UserRow>(&*db, &sql, &[&user_id])
                .await?
                .ok_or_else(|| AppError::Unauthorized("Account not found".into()))?
        };

        if !user.is_active || !user.email_verified {
            return Err(AppError::Forbidden(
                "Account not permitted to sign in".into(),
            ));
        }

        Self::verify_user_second_factor(state, &user, &req.code).await?;
        Self::issue_session(state, user).await
    }

    async fn issue_session(state: &AppState, user: UserRow) -> AppResult<LoginSuccess> {
        let sess_token = state
            .redis
            .create_session(
                &SessionData {
                    user_id: user.id,
                    role: user.role.clone(),
                    email: user.email.clone(),
                },
                state.config.session_ttl_secs,
            )
            .await?;

        Ok(LoginSuccess {
            user: Self::to_profile_dto(state, user),
            session_token: sess_token,
        })
    }

    async fn verify_user_second_factor(
        state: &AppState,
        user: &UserRow,
        code: &str,
    ) -> AppResult<()> {
        let Some(ref secret) = user.totp_secret else {
            return Err(AppError::BadRequest("2FA is not configured".into()));
        };
        if verify_totp_code(secret, &user.email, code)? {
            let step = current_totp_step();
            if !state.redis.claim_totp_step(user.id, step).await? {
                return Err(AppError::Unauthorized(
                    "This 2FA code was already used. Wait for the next code.".into(),
                ));
            }
            return Ok(());
        }

        let mut backup_hashes: Vec<String> =
            serde_json::from_value(user.totp_backup_codes.clone()).unwrap_or_default();
        if consume_backup_code(&mut backup_hashes, code) {
            let next_val =
                serde_json::to_value(&backup_hashes).unwrap_or_else(|_| serde_json::json!([]));
            let db = state.db().await?;
            pg_exec(
                &*db,
                "UPDATE users SET totp_backup_codes = $1, updated_at = NOW() WHERE id = $2",
                &[&next_val, &user.id],
            )
            .await?;
            return Ok(());
        }

        Err(AppError::Unauthorized(
            "Invalid 2FA verification code".into(),
        ))
    }

    pub async fn request_password_reset(state: &AppState, raw_email: &str) -> AppResult<()> {
        let Ok(email) = Self::normalize_email(raw_email) else {
            return Ok(());
        };
        let allowed = state
            .redis
            .check_rate_limit("reset", &email, 5, 300)
            .await?;
        if !allowed {
            return Ok(());
        }

        let row = {
            let db = state.db().await?;
            pg_query_opt(
                &*db,
                "SELECT id, full_name, email_verified, is_active FROM users WHERE LOWER(email) = LOWER($1)",
                &[&email],
            )
            .await?
        };

        if let Some(r) = row {
            let user_id: Uuid = col(&r, 0)?;
            let full_name: String = col(&r, 1)?;
            let email_verified: bool = col(&r, 2)?;
            let is_active: bool = col(&r, 3)?;
            if email_verified && is_active {
                let queued: AppResult<()> = async {
                    let token = state
                        .redis
                        .create_reset_token(user_id, state.config.reset_ttl_secs)
                        .await?;
                    let reset_url = format!(
                        "{}/auth/reset-password?token={}",
                        state.config.public_app_url,
                        urlencoding::encode(&token)
                    );
                    state
                        .mailer
                        .enqueue(EmailJob {
                            to_email: email,
                            kind: EmailKind::ResetPassword {
                                full_name,
                                kitchen_name: "PrepOS Cloud Kitchen".to_string(),
                                reset_url,
                                expires_minutes: state.config.reset_ttl_secs / 60,
                            },
                        })
                        .await
                }
                .await;
                if queued.is_err() {
                    worker::console_error!(
                        "{}",
                        serde_json::json!({
                            "event": "reset_email_queue_failed",
                            "user_id": user_id.to_string()
                        })
                    );
                }
            }
        }
        Ok(())
    }

    pub async fn reset_password(state: &AppState, req: ResetPasswordRequest) -> AppResult<()> {
        let new_hash = hash_password(&req.new_password).await?;
        let user_id = state
            .redis
            .consume_reset_token(req.token.trim())
            .await?
            .ok_or_else(|| {
                AppError::BadRequest("Password reset token is invalid or has expired".into())
            })?;

        let updated = {
            let db = state.db().await?;
            pg_exec(
                &*db,
                "UPDATE users SET password_hash = $1, updated_at = NOW() WHERE id = $2 AND is_active = TRUE",
                &[&new_hash, &user_id],
            )
            .await?
        };

        if updated == 0 {
            return Err(AppError::NotFound("Account not found or inactive".into()));
        }

        // Security invariant: password reset revokes every existing session for this account.
        state.redis.revoke_all_user_sessions(user_id).await?;
        Ok(())
    }

    pub fn list_oauth_providers(state: &AppState) -> Vec<OAuthProviderDto> {
        let mut providers = Vec::new();
        if let Some(ref g) = state.config.google_oidc {
            providers.push(OAuthProviderDto {
                id: g.provider_id.clone(),
                name: g.display_name.clone(),
                start_url: format!("/api/v1/auth/oauth/{}/start", g.provider_id),
            });
        }
        if let Some(ref c) = state.config.custom_oidc {
            providers.push(OAuthProviderDto {
                id: c.provider_id.clone(),
                name: c.display_name.clone(),
                start_url: format!("/api/v1/auth/oauth/{}/start", c.provider_id),
            });
        }
        providers
    }

    fn resolve_provider<'a>(
        state: &'a AppState,
        provider: &str,
    ) -> AppResult<&'a OidcProviderConfig> {
        match provider {
            "google" => state.config.google_oidc.as_ref().ok_or_else(|| {
                AppError::BadRequest("Google OAuth login is not configured on this server".into())
            }),
            "oidc" => state.config.custom_oidc.as_ref().ok_or_else(|| {
                AppError::BadRequest("Custom OAuth login is not configured on this server".into())
            }),
            _ => Err(AppError::NotFound(format!(
                "Unknown OAuth provider '{}'",
                provider
            ))),
        }
    }

    pub async fn start_oidc_login(
        state: &AppState,
        provider: &str,
        redirect_to: Option<&str>,
        browser: &str,
    ) -> AppResult<String> {
        let cfg = Self::resolve_provider(state, provider)?;
        let oidc = OidcClient::new();
        let discovery = oidc.discover(cfg).await?;
        let state_token = RedisStore::generate_token(32);
        let nonce = RedisStore::generate_token(32);
        let (pkce_verifier, pkce_challenge) = OidcClient::generate_pkce_pair();

        let safe_redirect = redirect_to
            .filter(|r| {
                r.starts_with('/')
                    && !r.starts_with("//")
                    && !r.contains('\\')
                    && !r.chars().any(char::is_control)
            })
            .unwrap_or("/menu")
            .to_string();

        state
            .redis
            .save_oidc_state(
                &state_token,
                browser,
                &OidcStateRecord {
                    provider: provider.to_string(),
                    pkce_verifier,
                    nonce: nonce.clone(),
                    redirect_to: safe_redirect,
                },
                600,
            )
            .await?;

        let callback_url = format!(
            "{}/api/v1/auth/oauth/{}/callback",
            state.config.public_app_url, provider
        );

        Ok(oidc.build_authorize_url(
            &discovery,
            cfg,
            &callback_url,
            &state_token,
            &nonce,
            &pkce_challenge,
        ))
    }

    pub async fn handle_oidc_callback(
        state: &AppState,
        provider: &str,
        code: &str,
        state_param: &str,
        browser: &str,
    ) -> AppResult<(LoginOutcome, String)> {
        let cfg = Self::resolve_provider(state, provider)?;
        let oidc_state = state
            .redis
            .consume_oidc_state(state_param, browser)
            .await?
            .ok_or_else(|| AppError::Unauthorized("Invalid or expired OAuth state".into()))?;

        if oidc_state.provider != provider {
            return Err(AppError::Unauthorized("OAuth provider mismatch".into()));
        }

        let callback_url = format!(
            "{}/api/v1/auth/oauth/{}/callback",
            state.config.public_app_url, provider
        );
        let oidc = OidcClient::new();
        let verified = oidc
            .exchange_and_verify(
                cfg,
                code,
                &callback_url,
                &oidc_state.pkce_verifier,
                &oidc_state.nonce,
            )
            .await?;

        let login = Self::complete_oidc_login(state, verified).await?;
        Ok((login, oidc_state.redirect_to))
    }

    pub async fn complete_oidc_login(
        state: &AppState,
        verified: VerifiedOidcUser,
    ) -> AppResult<LoginOutcome> {
        if !verified.email_verified {
            return Err(AppError::Forbidden(
                "Social login requires a verified email from the identity provider".into(),
            ));
        }

        let user = {
            let mut db = state.db().await?;
            let tx = db.transaction().await?;

            // 1. Check existing OAuth link first
            let linked_sql = "SELECT u.id, u.email, u.password_hash, u.full_name, u.phone, u.default_address,
                    u.address_label, u.address_details, u.default_lat, u.default_lng, u.delivery_notes,
                    u.role, u.email_verified, u.avatar_r2_key, u.is_active, u.totp_secret, u.totp_enabled, u.totp_backup_codes, u.created_at
                FROM oauth_accounts oa
                JOIN users u ON u.id = oa.user_id
                WHERE oa.provider = $1 AND oa.provider_subject = $2";
            let linked_user =
                pg_fetch_opt::<UserRow>(&tx, linked_sql, &[&verified.provider, &verified.subject])
                    .await?;

            let target = if let Some(u) = linked_user {
                u
            } else {
                // 2. Link by verified email or create a new verified customer account
                let existing_sql = format!(
                    "SELECT {USER_SELECT_COLS} FROM users WHERE LOWER(email) = LOWER($1) FOR UPDATE"
                );
                let existing =
                    pg_fetch_opt::<UserRow>(&tx, &existing_sql, &[&verified.email]).await?;

                let target_user = if let Some(mut u) = existing {
                    if !u.email_verified {
                        pg_exec(
                            &tx,
                            "UPDATE users SET password_hash = NULL, email_verified = TRUE, email_verified_at = NOW(), updated_at = NOW() WHERE id = $1",
                            &[&u.id],
                        )
                        .await?;
                        u.password_hash = None;
                        u.email_verified = true;
                    }
                    u
                } else {
                    let insert_sql = format!(
                        "INSERT INTO users (email, password_hash, full_name, role, email_verified, email_verified_at)
                         VALUES ($1, NULL, $2, 'customer', TRUE, NOW())
                         RETURNING {USER_SELECT_COLS}"
                    );
                    pg_fetch_one::<UserRow>(
                        &tx,
                        &insert_sql,
                        &[&verified.email, &verified.full_name],
                    )
                    .await?
                };

                pg_exec(
                    &tx,
                    "INSERT INTO oauth_accounts (user_id, provider, provider_subject, provider_email)
                     VALUES ($1, $2, $3, $4)
                     ON CONFLICT (provider, provider_subject) DO NOTHING",
                    &[&target_user.id, &verified.provider, &verified.subject, &verified.email],
                )
                .await?;

                target_user
            };

            tx.commit().await?;
            target
        };

        Self::finish_primary_auth(state, user).await
    }

    pub async fn get_profile(state: &AppState, user_id: Uuid) -> AppResult<UserProfileDto> {
        let user = {
            let db = state.db().await?;
            let sql = format!("SELECT {USER_SELECT_COLS} FROM users WHERE id = $1");
            pg_fetch_opt::<UserRow>(&*db, &sql, &[&user_id])
                .await?
                .ok_or_else(|| AppError::NotFound("User not found".into()))?
        };

        Ok(Self::to_profile_dto(state, user))
    }

    pub async fn update_profile(
        state: &AppState,
        user_id: Uuid,
        req: UpdateProfileRequest,
    ) -> AppResult<UserProfileDto> {
        let updated = {
            let mut db = state.db().await?;
            let tx = db.transaction().await?;
            let lock_sql =
                format!("SELECT {USER_SELECT_COLS} FROM users WHERE id = $1 FOR NO KEY UPDATE");
            let current = pg_fetch_opt::<UserRow>(&tx, &lock_sql, &[&user_id])
                .await?
                .ok_or_else(|| AppError::NotFound("User not found".into()))?;

            let address_update = req.default_address.is_some()
                || req.address_label.is_some()
                || req.address_details.is_some()
                || req.default_lat.is_some()
                || req.default_lng.is_some();
            let full_name = req
                .full_name
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or(current.full_name);
            if full_name.len() > 120 {
                return Err(AppError::BadRequest("Full name too long".into()));
            }
            let phone = req
                .phone
                .map(|s| s.trim().to_string())
                .unwrap_or(current.phone);
            let default_address = req
                .default_address
                .map(|s| s.trim().to_string())
                .unwrap_or(current.default_address);
            let address_label = req
                .address_label
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or(current.address_label);
            let address_details = req
                .address_details
                .map(|s| s.trim().to_string())
                .unwrap_or(current.address_details);
            let default_lat = req.default_lat.or(current.default_lat);
            let default_lng = req.default_lng.or(current.default_lng);
            let delivery_notes = req
                .delivery_notes
                .map(|s| s.trim().to_string())
                .unwrap_or(current.delivery_notes);

            if address_update {
                if default_address.is_empty() {
                    let row = pg_query_one(
                        &tx,
                        "SELECT EXISTS(SELECT 1 FROM customer_addresses WHERE user_id = $1)",
                        &[&user_id],
                    )
                    .await?;
                    let has_saved: bool = col(&row, 0)?;
                    if has_saved {
                        return Err(AppError::BadRequest(
                            "Remove a saved address from the address book".into(),
                        ));
                    }
                } else {
                    pg_exec(
                        &tx,
                        "INSERT INTO customer_addresses (
                            user_id, label, map_address, address_details, lat, lng,
                            receiver_name, receiver_phone, is_default
                        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, TRUE)
                        ON CONFLICT (user_id) WHERE is_default DO UPDATE SET
                            label = EXCLUDED.label, map_address = EXCLUDED.map_address,
                            address_details = EXCLUDED.address_details, lat = EXCLUDED.lat, lng = EXCLUDED.lng",
                        &[
                            &user_id,
                            &address_label,
                            &default_address,
                            &address_details,
                            &default_lat,
                            &default_lng,
                            &full_name,
                            &phone,
                        ],
                    )
                    .await?;
                }
            }

            let update_sql = format!(
                "UPDATE users
                 SET full_name = $1, phone = $2, default_address = $3, address_label = $4,
                     address_details = $5, default_lat = $6, default_lng = $7,
                     delivery_notes = $8, updated_at = NOW()
                 WHERE id = $9
                 RETURNING {USER_SELECT_COLS}"
            );
            let row = pg_fetch_one::<UserRow>(
                &tx,
                &update_sql,
                &[
                    &full_name,
                    &phone,
                    &default_address,
                    &address_label,
                    &address_details,
                    &default_lat,
                    &default_lng,
                    &delivery_notes,
                    &user_id,
                ],
            )
            .await?;

            tx.commit().await?;
            row
        };

        Ok(Self::to_profile_dto(state, updated))
    }

    pub async fn update_avatar(
        state: &AppState,
        user_id: Uuid,
        bytes: &[u8],
    ) -> AppResult<UserProfileDto> {
        let validated = validate_image_bytes(bytes)?;
        let old_key = {
            let db = state.db().await?;
            pg_query_opt(
                &*db,
                "SELECT avatar_r2_key FROM users WHERE id = $1",
                &[&user_id],
            )
            .await?
            .map(|r| col::<Option<String>>(&r, 0))
            .transpose()?
            .flatten()
        };

        let new_key = format!(
            "avatars/{}/{}.{}",
            user_id,
            Uuid::new_v4(),
            validated.extension
        );
        state
            .storage
            .put_object(&new_key, bytes, validated.content_type)
            .await?;

        let updated = {
            let db = state.db().await?;
            let sql = format!(
                "UPDATE users SET avatar_r2_key = $1, updated_at = NOW() WHERE id = $2 RETURNING {USER_SELECT_COLS}"
            );
            pg_fetch_one::<UserRow>(&*db, &sql, &[&new_key, &user_id]).await?
        };

        if let Some(prev) = old_key {
            if prev != new_key {
                let _ = state.storage.delete_object(&prev).await;
            }
        }

        Ok(Self::to_profile_dto(state, updated))
    }

    pub async fn change_password(
        state: &AppState,
        user_id: Uuid,
        req: ChangePasswordRequest,
    ) -> AppResult<String> {
        let new_hash = hash_password(&req.new_password).await?;
        let user = {
            let db = state.db().await?;
            let sql = format!("SELECT {USER_SELECT_COLS} FROM users WHERE id = $1");
            pg_fetch_opt::<UserRow>(&*db, &sql, &[&user_id])
                .await?
                .ok_or_else(|| AppError::NotFound("User not found".into()))?
        };

        if let Some(ref existing_hash) = user.password_hash {
            let cur = req.current_password.as_deref().unwrap_or("");
            if !verify_password(cur, existing_hash).await {
                return Err(AppError::Unauthorized(
                    "Current password is incorrect".into(),
                ));
            }
        }

        {
            let db = state.db().await?;
            pg_exec(
                &*db,
                "UPDATE users SET password_hash = $1, updated_at = NOW() WHERE id = $2",
                &[&new_hash, &user_id],
            )
            .await?;
        }

        // Rotate all sessions and issue a fresh session token for the active caller
        state.redis.revoke_all_user_sessions(user_id).await?;
        let new_sess = state
            .redis
            .create_session(
                &SessionData {
                    user_id: user.id,
                    role: user.role,
                    email: user.email,
                },
                state.config.session_ttl_secs,
            )
            .await?;
        Ok(new_sess)
    }

    pub async fn setup_2fa(state: &AppState, user_id: Uuid) -> AppResult<Setup2faResponse> {
        let user = Self::get_profile(state, user_id).await?;
        if user.totp_enabled {
            return Err(AppError::BadRequest(
                "2FA is already enabled on this account".into(),
            ));
        }
        let secret = generate_totp_secret_base32();
        let (otpauth_uri, qr_svg) = build_otpauth_and_svg(&secret, &user.email)?;
        state.redis.save_pending_2fa(user_id, &secret).await?;
        Ok(Setup2faResponse {
            secret,
            otpauth_uri,
            qr_svg,
        })
    }

    pub async fn enable_2fa(state: &AppState, user_id: Uuid, code: &str) -> AppResult<Vec<String>> {
        let user = Self::get_profile(state, user_id).await?;
        let secret = state
            .redis
            .consume_pending_2fa(user_id)
            .await?
            .ok_or_else(|| {
                AppError::BadRequest("2FA setup expired. Please start setup again.".into())
            })?;

        if !verify_totp_code(&secret, &user.email, code)? {
            // Re-save pending secret briefly so user can retry typo without restarting QR scan
            let _ = state.redis.save_pending_2fa(user_id, &secret).await;
            return Err(AppError::BadRequest(
                "Invalid 6-digit authenticator code".into(),
            ));
        }

        let (plain_codes, hashed_codes) = generate_backup_codes(8);
        let backup_json = serde_json::to_value(&hashed_codes)
            .map_err(|e| AppError::Internal(format!("serialize backup codes: {}", e)))?;

        {
            let db = state.db().await?;
            pg_exec(
                &*db,
                "UPDATE users
                 SET totp_secret = $1, totp_enabled = TRUE, totp_backup_codes = $2, updated_at = NOW()
                 WHERE id = $3",
                &[&secret, &backup_json, &user_id],
            )
            .await?;
        }

        Ok(plain_codes)
    }

    pub async fn disable_2fa(
        state: &AppState,
        user_id: Uuid,
        req: Disable2faRequest,
    ) -> AppResult<()> {
        let user = {
            let db = state.db().await?;
            let sql = format!("SELECT {USER_SELECT_COLS} FROM users WHERE id = $1");
            pg_fetch_opt::<UserRow>(&*db, &sql, &[&user_id])
                .await?
                .ok_or_else(|| AppError::NotFound("User not found".into()))?
        };

        if !user.totp_enabled {
            return Err(AppError::BadRequest("2FA is not currently enabled".into()));
        }

        if let Some(ref existing_hash) = user.password_hash {
            let cur = req.current_password.as_deref().unwrap_or("");
            if !verify_password(cur, existing_hash).await {
                return Err(AppError::Unauthorized(
                    "Current password is incorrect".into(),
                ));
            }
        }

        Self::verify_user_second_factor(state, &user, &req.code).await?;

        {
            let db = state.db().await?;
            pg_exec(
                &*db,
                "UPDATE users
                 SET totp_secret = NULL, totp_enabled = FALSE, totp_backup_codes = '[]'::jsonb, updated_at = NOW()
                 WHERE id = $1",
                &[&user_id],
            )
            .await?;
        }

        Ok(())
    }

    pub async fn list_addresses(
        state: &AppState,
        user_id: Uuid,
    ) -> AppResult<Vec<SavedAddressDto>> {
        let db = state.db().await?;
        let sql = format!(
            "SELECT {ADDRESS_SELECT_COLS}
             FROM customer_addresses
             WHERE user_id = $1
             ORDER BY is_default DESC, created_at DESC"
        );
        pg_fetch_all::<SavedAddressDto>(&*db, &sql, &[&user_id]).await
    }

    pub async fn create_address(
        state: &AppState,
        user_id: Uuid,
        req: CreateAddressRequest,
    ) -> AppResult<SavedAddressDto> {
        let map_address = req.map_address.trim().to_string();
        let address_details = req.address_details.trim().to_string();
        if map_address.is_empty() || address_details.is_empty() {
            return Err(AppError::BadRequest(
                "Please select a map location and enter house/flat details".into(),
            ));
        }

        let label = match req.label.trim() {
            "Work" => "Work".to_string(),
            "Other" => "Other".to_string(),
            _ => "Home".to_string(),
        };
        let receiver_name = req.receiver_name.trim().to_string();
        let receiver_phone = req.receiver_phone.trim().to_string();

        let mut db = state.db().await?;
        let tx = db.transaction().await?;
        Self::lock_address_book(&tx, user_id).await?;
        let row = pg_query_one(
            &tx,
            "SELECT EXISTS(SELECT 1 FROM customer_addresses WHERE user_id = $1 AND is_default)",
            &[&user_id],
        )
        .await?;
        let has_default: bool = col(&row, 0)?;
        let make_default = req.is_default || !has_default;

        if make_default {
            pg_exec(
                &tx,
                "UPDATE customer_addresses SET is_default = FALSE WHERE user_id = $1",
                &[&user_id],
            )
            .await?;
        }

        let insert_sql = format!(
            "INSERT INTO customer_addresses
                (user_id, label, map_address, address_details, lat, lng, receiver_name, receiver_phone, is_default)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
             RETURNING {ADDRESS_SELECT_COLS}"
        );
        let created = pg_fetch_one::<SavedAddressDto>(
            &tx,
            &insert_sql,
            &[
                &user_id,
                &label,
                &map_address,
                &address_details,
                &req.lat,
                &req.lng,
                &receiver_name,
                &receiver_phone,
                &make_default,
            ],
        )
        .await?;

        if make_default {
            Self::sync_user_default_address(&tx, user_id, &created).await?;
        }

        tx.commit().await?;
        Ok(created)
    }

    pub async fn set_default_address(
        state: &AppState,
        user_id: Uuid,
        address_id: Uuid,
    ) -> AppResult<SavedAddressDto> {
        let mut db = state.db().await?;
        let tx = db.transaction().await?;
        Self::lock_address_book(&tx, user_id).await?;
        let select_sql = format!(
            "SELECT {ADDRESS_SELECT_COLS} FROM customer_addresses WHERE id = $1 AND user_id = $2"
        );
        let mut addr = pg_fetch_opt::<SavedAddressDto>(&tx, &select_sql, &[&address_id, &user_id])
            .await?
            .ok_or_else(|| AppError::NotFound("Saved address not found".into()))?;

        pg_exec(
            &tx,
            "UPDATE customer_addresses SET is_default = FALSE WHERE user_id = $1",
            &[&user_id],
        )
        .await?;

        pg_exec(
            &tx,
            "UPDATE customer_addresses SET is_default = TRUE WHERE id = $1 AND user_id = $2",
            &[&address_id, &user_id],
        )
        .await?;

        addr.is_default = true;
        Self::sync_user_default_address(&tx, user_id, &addr).await?;
        tx.commit().await?;
        Ok(addr)
    }

    pub async fn delete_address(
        state: &AppState,
        user_id: Uuid,
        address_id: Uuid,
    ) -> AppResult<()> {
        let mut db = state.db().await?;
        let tx = db.transaction().await?;
        Self::lock_address_book(&tx, user_id).await?;
        let del_sql = format!(
            "DELETE FROM customer_addresses WHERE id = $1 AND user_id = $2 RETURNING {ADDRESS_SELECT_COLS}"
        );
        let removed = pg_fetch_opt::<SavedAddressDto>(&tx, &del_sql, &[&address_id, &user_id])
            .await?
            .ok_or_else(|| AppError::NotFound("Saved address not found".into()))?;

        if removed.is_default {
            let next_sql = format!(
                "SELECT {ADDRESS_SELECT_COLS}
                 FROM customer_addresses
                 WHERE user_id = $1
                 ORDER BY created_at DESC, id DESC
                 LIMIT 1"
            );
            let next = pg_fetch_opt::<SavedAddressDto>(&tx, &next_sql, &[&user_id]).await?;

            if let Some(mut replacement) = next {
                pg_exec(
                    &tx,
                    "UPDATE customer_addresses SET is_default = TRUE WHERE id = $1",
                    &[&replacement.id],
                )
                .await?;
                replacement.is_default = true;
                Self::sync_user_default_address(&tx, user_id, &replacement).await?;
            } else {
                pg_exec(
                    &tx,
                    "UPDATE users
                     SET default_address = '', address_details = '', address_label = 'Home',
                         default_lat = NULL, default_lng = NULL, updated_at = NOW()
                     WHERE id = $1",
                    &[&user_id],
                )
                .await?;
            }
        }

        tx.commit().await?;
        Ok(())
    }

    async fn lock_address_book(
        tx: &tokio_postgres::Transaction<'_>,
        user_id: Uuid,
    ) -> AppResult<()> {
        pg_query_opt(
            tx,
            "SELECT id FROM users WHERE id = $1 FOR NO KEY UPDATE",
            &[&user_id],
        )
        .await?
        .ok_or_else(|| AppError::NotFound("User not found".into()))?;
        Ok(())
    }

    async fn sync_user_default_address(
        tx: &tokio_postgres::Transaction<'_>,
        user_id: Uuid,
        addr: &SavedAddressDto,
    ) -> AppResult<()> {
        pg_exec(
            tx,
            "UPDATE users
             SET default_address = $1,
                 address_label = $2,
                 address_details = $3,
                 default_lat = $4,
                 default_lng = $5,
                 updated_at = NOW()
             WHERE id = $6",
            &[
                &addr.map_address,
                &addr.label,
                &addr.address_details,
                &addr.lat,
                &addr.lng,
                &user_id,
            ],
        )
        .await?;
        Ok(())
    }
}
