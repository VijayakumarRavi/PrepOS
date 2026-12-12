use crate::app_state::AppState;
use crate::domain::moderation::{moderate_review_text, ModerationOutcome};
use crate::error::{AppError, AppResult};
use crate::infra::db::{
    col, pg_exec, pg_fetch_all, pg_fetch_opt, pg_query_one, pg_query_opt, FromPgRow, PgRow,
};
use crate::infra::storage::validate_image_bytes;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateReviewRequest {
    pub order_id: Option<Uuid>,
    pub menu_item_id: Option<Uuid>,
    pub rating: i32,
    #[serde(default)]
    pub title: String,
    pub comment: String,
}

#[derive(Debug, Deserialize)]
pub struct ReportReviewRequest {
    #[serde(default = "default_report_reason")]
    pub reason: String,
}

#[derive(Debug, Deserialize)]
pub struct ModerateReviewRequest {
    pub moderation_status: String,
    pub moderation_reason: Option<String>,
    pub is_featured: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct ReplyReviewRequest {
    pub reply: String,
}

fn default_report_reason() -> String {
    "nsfw_or_abuse".to_string()
}

struct ReviewRow {
    id: Uuid,
    user_id: Uuid,
    author_name: String,
    author_avatar_r2_key: Option<String>,
    order_id: Option<Uuid>,
    order_number: Option<String>,
    menu_item_id: Option<Uuid>,
    dish_name: Option<String>,
    verified_purchase: bool,
    rating: i32,
    title: String,
    comment: String,
    image_r2_keys: serde_json::Value,
    moderation_status: String,
    moderation_reason: Option<String>,
    report_count: i32,
    is_featured: bool,
    owner_reply: Option<String>,
    owner_replied_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

impl FromPgRow for ReviewRow {
    fn from_row(row: &PgRow) -> AppResult<Self> {
        Ok(Self {
            id: col(row, 0)?,
            user_id: col(row, 1)?,
            author_name: col(row, 2)?,
            author_avatar_r2_key: col(row, 3)?,
            order_id: col(row, 4)?,
            order_number: col(row, 5)?,
            menu_item_id: col(row, 6)?,
            dish_name: col(row, 7)?,
            verified_purchase: col(row, 8)?,
            rating: col(row, 9)?,
            title: col(row, 10)?,
            comment: col(row, 11)?,
            image_r2_keys: col(row, 12)?,
            moderation_status: col(row, 13)?,
            moderation_reason: col(row, 14)?,
            report_count: col(row, 15)?,
            is_featured: col(row, 16)?,
            owner_reply: col(row, 17)?,
            owner_replied_at: col(row, 18)?,
            created_at: col(row, 19)?,
        })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ReviewDto {
    pub id: Uuid,
    pub user_id: Uuid,
    pub author_name: String,
    pub author_avatar_url: Option<String>,
    pub order_id: Option<Uuid>,
    pub order_number: Option<String>,
    pub menu_item_id: Option<Uuid>,
    pub dish_name: Option<String>,
    pub verified_purchase: bool,
    pub rating: i32,
    pub title: String,
    pub comment: String,
    pub image_urls: Vec<String>,
    pub moderation_status: String,
    pub moderation_reason: Option<String>,
    pub report_count: i32,
    pub is_featured: bool,
    pub owner_reply: Option<String>,
    pub owner_replied_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct PublicReviewsResponse {
    pub average_rating: f64,
    pub total_reviews: i64,
    pub reviews: Vec<ReviewDto>,
}

pub struct ReviewService;

const REVIEW_SELECT: &str = r#"
    SELECT r.id, r.user_id, u.full_name AS author_name, u.avatar_r2_key AS author_avatar_r2_key,
           r.order_id, o.order_number AS order_number, r.menu_item_id, m.name AS dish_name,
           COALESCE(o.customer_id = r.user_id AND o.status = 'delivered', FALSE)
               AND (r.menu_item_id IS NULL OR EXISTS (
                   SELECT 1 FROM order_items oi
                   WHERE oi.order_id = o.id AND oi.menu_item_id = r.menu_item_id
               )) AS verified_purchase,
           r.rating, r.title, r.comment, r.image_r2_keys,
           r.moderation_status, r.moderation_reason, r.report_count, r.is_featured,
           r.owner_reply, r.owner_replied_at, r.created_at
    FROM reviews r
    JOIN users u ON u.id = r.user_id
    LEFT JOIN orders o ON o.id = r.order_id
    LEFT JOIN menu_items m ON m.id = r.menu_item_id
"#;

impl ReviewService {
    fn to_dto(state: &AppState, r: ReviewRow) -> ReviewDto {
        let keys: Vec<String> = serde_json::from_value(r.image_r2_keys).unwrap_or_default();
        let image_urls = keys
            .into_iter()
            .map(|k| {
                state
                    .storage
                    .public_url_for(&k, &state.config.public_api_url)
            })
            .collect();
        let author_avatar_url = r.author_avatar_r2_key.as_deref().map(|k| {
            state
                .storage
                .public_url_for(k, &state.config.public_api_url)
        });

        ReviewDto {
            id: r.id,
            user_id: r.user_id,
            author_name: r.author_name,
            author_avatar_url,
            order_id: r.order_id,
            order_number: r.order_number,
            menu_item_id: r.menu_item_id,
            dish_name: r.dish_name,
            verified_purchase: r.verified_purchase,
            rating: r.rating,
            title: r.title,
            comment: r.comment,
            image_urls,
            moderation_status: r.moderation_status,
            moderation_reason: r.moderation_reason,
            report_count: r.report_count,
            is_featured: r.is_featured,
            owner_reply: r.owner_reply,
            owner_replied_at: r.owner_replied_at,
            created_at: r.created_at,
        }
    }

    pub async fn list_public(
        state: &AppState,
        menu_item_id: Option<Uuid>,
    ) -> AppResult<PublicReviewsResponse> {
        let db = state.db().await?;
        let query = format!(
            "{REVIEW_SELECT}
             WHERE r.moderation_status = 'approved' AND ($1::uuid IS NULL OR r.menu_item_id = $1)
             ORDER BY r.is_featured DESC, r.created_at DESC
             LIMIT 50"
        );
        let rows: Vec<ReviewRow> = pg_fetch_all(&*db, &query, &[&menu_item_id]).await?;

        let stats = pg_query_one(
            &*db,
            "SELECT COUNT(*)::BIGINT, AVG(rating)::DOUBLE PRECISION FROM reviews WHERE moderation_status = 'approved'",
            &[],
        )
        .await?;
        let total_reviews: i64 = col(&stats, 0)?;
        let avg_rating: Option<f64> = col(&stats, 1)?;

        Ok(PublicReviewsResponse {
            average_rating: avg_rating.map(|a| (a * 10.0).round() / 10.0).unwrap_or(0.0),
            total_reviews,
            reviews: rows.into_iter().map(|r| Self::to_dto(state, r)).collect(),
        })
    }

    pub async fn create_review(
        state: &AppState,
        user_id: Uuid,
        req: CreateReviewRequest,
    ) -> AppResult<ReviewDto> {
        if !(1..=5).contains(&req.rating) {
            return Err(AppError::BadRequest(
                "Rating must be between 1 and 5 stars".into(),
            ));
        }
        let comment = req.comment.trim();
        if comment.len() < 4 || comment.len() > 1200 {
            return Err(AppError::BadRequest(
                "Review comment must be between 4 and 1200 characters".into(),
            ));
        }
        let title = req.title.trim();

        let (moderation_status, moderation_reason) = match moderate_review_text(title, comment) {
            ModerationOutcome::Approved => ("approved", None),
            ModerationOutcome::FlaggedNsfw { reason } => ("flagged_nsfw", Some(reason)),
        };

        let new_id: Uuid = {
            let db = state.db().await?;
            let inserted = pg_query_opt(
                &*db,
                r#"
                INSERT INTO reviews (user_id, order_id, menu_item_id, rating, title, comment, moderation_status, moderation_reason)
                SELECT $1, $2, $3, $4, $5, $6, $7, $8
                WHERE $2::uuid IS NULL OR EXISTS (
                    SELECT 1 FROM orders o
                    WHERE o.id = $2 AND o.customer_id = $1 AND o.status = 'delivered'
                      AND ($3::uuid IS NULL OR EXISTS (
                          SELECT 1 FROM order_items oi
                          WHERE oi.order_id = o.id AND oi.menu_item_id = $3
                      ))
                )
                RETURNING id
                "#,
                &[
                    &user_id,
                    &req.order_id,
                    &req.menu_item_id,
                    &req.rating,
                    &title,
                    &comment,
                    &moderation_status,
                    &moderation_reason,
                ],
            )
            .await?
            .ok_or_else(|| {
                AppError::Forbidden(
                    "Link the review to your own delivered order and choose a dish from that order"
                        .into(),
                )
            })?;
            col(&inserted, 0)?
        };

        Self::get_by_id(state, new_id).await
    }

    pub async fn attach_image(
        state: &AppState,
        user_id: Uuid,
        review_id: Uuid,
        bytes: &[u8],
    ) -> AppResult<ReviewDto> {
        let validated = validate_image_bytes(bytes)?;
        let mut keys: Vec<String> = {
            let db = state.db().await?;
            let row = pg_query_opt(
                &*db,
                "SELECT user_id, image_r2_keys FROM reviews WHERE id = $1",
                &[&review_id],
            )
            .await?
            .ok_or_else(|| AppError::NotFound("Review not found".into()))?;
            let owner_id: Uuid = col(&row, 0)?;
            if owner_id != user_id {
                return Err(AppError::Forbidden(
                    "You can only upload images to your own review".into(),
                ));
            }
            let keys_val: serde_json::Value = col(&row, 1)?;
            serde_json::from_value(keys_val).unwrap_or_default()
        };

        if keys.len() >= 3 {
            return Err(AppError::BadRequest(
                "A review can include at most 3 photos".into(),
            ));
        }

        let key = format!(
            "reviews/{}/{}.{}",
            review_id,
            Uuid::new_v4(),
            validated.extension
        );
        state
            .storage
            .put_object(&key, bytes, validated.content_type)
            .await?;
        keys.push(key);

        let updated_json = serde_json::to_value(&keys)
            .map_err(|e| AppError::Internal(format!("serialize review keys: {e}")))?;
        {
            let db = state.db().await?;
            pg_exec(
                &*db,
                "UPDATE reviews SET image_r2_keys = $1, updated_at = NOW() WHERE id = $2",
                &[&updated_json, &review_id],
            )
            .await?;
        }

        Self::get_by_id(state, review_id).await
    }

    pub async fn report_review(
        state: &AppState,
        reporter_id: Uuid,
        review_id: Uuid,
        reason: &str,
    ) -> AppResult<()> {
        let trimmed = reason.trim();
        let mut db = state.db().await?;
        let tx = db.transaction().await?;
        let inserted = pg_exec(
            &tx,
            r#"
            INSERT INTO review_reports (review_id, reporter_user_id, reason)
            VALUES ($1, $2, $3)
            ON CONFLICT (review_id, reporter_user_id) DO NOTHING
            "#,
            &[&review_id, &reporter_id, &trimmed],
        )
        .await?;

        if inserted > 0 {
            pg_exec(
                &tx,
                r#"
                UPDATE reviews
                SET report_count = report_count + 1,
                    moderation_status = CASE WHEN report_count + 1 >= 2 THEN 'flagged_nsfw' ELSE moderation_status END,
                    moderation_reason = CASE WHEN report_count + 1 >= 2 THEN COALESCE(moderation_reason, 'Flagged by customer reports for NSFW/abuse review') ELSE moderation_reason END,
                    updated_at = NOW()
                WHERE id = $1
                "#,
                &[&review_id],
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn list_admin(state: &AppState) -> AppResult<Vec<ReviewDto>> {
        let db = state.db().await?;
        let query = format!(
            "{REVIEW_SELECT}
             ORDER BY CASE WHEN r.moderation_status = 'flagged_nsfw' THEN 0 ELSE 1 END ASC,
                      r.created_at DESC
             LIMIT 100"
        );
        let rows: Vec<ReviewRow> = pg_fetch_all(&*db, &query, &[]).await?;
        Ok(rows.into_iter().map(|r| Self::to_dto(state, r)).collect())
    }

    pub async fn reply_admin(
        state: &AppState,
        review_id: Uuid,
        reply: &str,
    ) -> AppResult<ReviewDto> {
        let trimmed = reply.trim();
        if trimmed.len() < 2 || trimmed.len() > 800 {
            return Err(AppError::BadRequest(
                "Reply must be between 2 and 800 characters".into(),
            ));
        }

        let updated = {
            let db = state.db().await?;
            pg_exec(
                &*db,
                "UPDATE reviews SET owner_reply = $1, owner_replied_at = NOW(), updated_at = NOW() WHERE id = $2",
                &[&trimmed, &review_id],
            )
            .await?
        };
        if updated == 0 {
            return Err(AppError::NotFound("Review not found".into()));
        }

        Self::get_by_id(state, review_id).await
    }

    pub async fn moderate_admin(
        state: &AppState,
        review_id: Uuid,
        req: ModerateReviewRequest,
    ) -> AppResult<ReviewDto> {
        if !matches!(
            req.moderation_status.as_str(),
            "approved" | "flagged_nsfw" | "rejected"
        ) {
            return Err(AppError::BadRequest(
                "moderation_status must be 'approved', 'flagged_nsfw', or 'rejected'".into(),
            ));
        }

        let updated = {
            let db = state.db().await?;
            pg_exec(
                &*db,
                r#"
                UPDATE reviews
                SET moderation_status = $1,
                    moderation_reason = COALESCE($2, moderation_reason),
                    is_featured = COALESCE($3, is_featured),
                    updated_at = NOW()
                WHERE id = $4
                "#,
                &[
                    &req.moderation_status,
                    &req.moderation_reason,
                    &req.is_featured,
                    &review_id,
                ],
            )
            .await?
        };
        if updated == 0 {
            return Err(AppError::NotFound("Review not found".into()));
        }

        Self::get_by_id(state, review_id).await
    }

    async fn get_by_id(state: &AppState, id: Uuid) -> AppResult<ReviewDto> {
        let db = state.db().await?;
        let query = format!("{REVIEW_SELECT} WHERE r.id = $1");
        let row: ReviewRow = pg_fetch_opt(&*db, &query, &[&id])
            .await?
            .ok_or_else(|| AppError::NotFound("Review not found".into()))?;
        Ok(Self::to_dto(state, row))
    }
}
