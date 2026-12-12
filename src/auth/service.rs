use crate::app_state::AppState;
use crate::auth::middleware::AuthenticatedUser;
use crate::error::{AppError, AppResult};
use crate::infra::db::{
    col, pg_exec, pg_fetch_all, pg_fetch_one, pg_fetch_opt, pg_query_one, pg_query_opt, FromPgRow,
};
use crate::infra::storage::validate_image_bytes;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio_postgres::Row as PgRow;
use uuid::Uuid;

const USER_SELECT_COLS: &str = "id, email, full_name, phone, default_address, address_label,
    address_details, default_lat, default_lng, delivery_notes,
    role, email_verified, avatar_r2_key, created_at";

const ADDRESS_SELECT_COLS: &str = "id, user_id, label, map_address, address_details, lat, lng,
    receiver_name, receiver_phone, is_default, created_at";

#[derive(Debug, Clone)]
struct UserRow {
    id: Uuid,
    email: String,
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
    created_at: DateTime<Utc>,
}

impl FromPgRow for UserRow {
    fn from_row(row: &PgRow) -> AppResult<Self> {
        Ok(Self {
            id: col(row, 0)?,
            email: col(row, 1)?,
            full_name: col(row, 2)?,
            phone: col(row, 3)?,
            default_address: col(row, 4)?,
            address_label: col(row, 5)?,
            address_details: col(row, 6)?,
            default_lat: col(row, 7)?,
            default_lng: col(row, 8)?,
            delivery_notes: col(row, 9)?,
            role: col(row, 10)?,
            email_verified: col(row, 11)?,
            avatar_r2_key: col(row, 12)?,
            created_at: col(row, 13)?,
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

pub struct ProfileService;

impl ProfileService {
    fn to_profile_dto(state: &AppState, auth: &AuthenticatedUser, row: UserRow) -> UserProfileDto {
        let avatar_url = row.avatar_r2_key.as_deref().map(|k| {
            state
                .storage
                .public_url_for(k, &state.config.public_api_url)
        });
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
            has_password: auth.has_password,
            totp_enabled: auth.mfa_enabled,
            avatar_url,
            avatar_storage_backend: if state.storage.is_configured() {
                "cloudflare_r2"
            } else {
                "local_fallback"
            },
            created_at: row.created_at,
        }
    }

    pub async fn get_profile(
        state: &AppState,
        auth: &AuthenticatedUser,
    ) -> AppResult<UserProfileDto> {
        let user_id = auth.user_id;
        let user = {
            let db = state.db().await?;
            let sql = format!("SELECT {USER_SELECT_COLS} FROM users WHERE id = $1");
            pg_fetch_opt::<UserRow>(&*db, &sql, &[&user_id])
                .await?
                .ok_or_else(|| AppError::NotFound("User not found".into()))?
        };

        Ok(Self::to_profile_dto(state, auth, user))
    }

    pub async fn update_profile(
        state: &AppState,
        auth: &AuthenticatedUser,
        req: UpdateProfileRequest,
    ) -> AppResult<UserProfileDto> {
        let user_id = auth.user_id;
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

        Ok(Self::to_profile_dto(state, auth, updated))
    }

    pub async fn update_avatar(
        state: &AppState,
        auth: &AuthenticatedUser,
        bytes: &[u8],
    ) -> AppResult<UserProfileDto> {
        let user_id = auth.user_id;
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

        Ok(Self::to_profile_dto(state, auth, updated))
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
