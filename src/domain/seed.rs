use crate::app_state::AppState;
use crate::auth::password::hash_password;
use crate::error::{AppError, AppResult};
use crate::infra::db::{col, pg_exec, pg_query_one, pg_query_opt};

/// Bootstraps the initial verified owner (`admin`) account if zero admins exist
/// and `BOOTSTRAP_ADMIN_EMAIL` + `BOOTSTRAP_ADMIN_PASSWORD` secrets are configured.
pub async fn bootstrap_admin_if_configured(state: &AppState) -> AppResult<()> {
    let Some(email) = state.config.bootstrap_admin_email.clone() else {
        return Ok(());
    };
    let Some(password) = state.config.bootstrap_admin_password.clone() else {
        return Ok(());
    };

    if password.len() < 12 {
        return Err(AppError::BadRequest(
            "BOOTSTRAP_ADMIN_PASSWORD must be at least 12 characters".into(),
        ));
    }

    let db = state.db().await?;
    let row = pg_query_one(&*db, "SELECT COUNT(*) FROM users WHERE role = 'admin'", &[]).await?;
    let admin_count: i64 = col(&row, 0)?;
    if admin_count > 0 {
        return Ok(());
    }

    let full_name = state
        .config
        .bootstrap_admin_name
        .clone()
        .unwrap_or_else(|| "Kitchen Owner".to_string());
    let password_hash = hash_password(&password).await?;

    let existing = pg_query_opt(
        &*db,
        "SELECT id FROM users WHERE LOWER(email) = LOWER($1)",
        &[&email],
    )
    .await?;

    if let Some(row) = existing {
        let user_id: uuid::Uuid = col(&row, 0)?;
        pg_exec(
            &*db,
            "UPDATE users
             SET role = 'admin', password_hash = $2, full_name = $3,
                 email_verified = TRUE, email_verified_at = COALESCE(email_verified_at, NOW()),
                 updated_at = NOW()
             WHERE id = $1",
            &[&user_id, &password_hash, &full_name],
        )
        .await?;
    } else {
        pg_exec(
            &*db,
            "INSERT INTO users (email, password_hash, full_name, role, email_verified, email_verified_at)
             VALUES ($1, $2, $3, 'admin', TRUE, NOW())",
            &[&email, &password_hash, &full_name],
        )
        .await?;
    }

    Ok(())
}
