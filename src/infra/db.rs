use crate::error::{AppError, AppResult};
use bytes::BytesMut;
pub use tokio_postgres::types::{ToSql, Type};
pub use tokio_postgres::{Client as PgClient, GenericClient, Row as PgRow, Transaction as PgTx};

pub trait FromPgRow: Sized {
    fn from_row(row: &PgRow) -> AppResult<Self>;
}

pub fn col<T>(row: &PgRow, idx: usize) -> AppResult<T>
where
    T: for<'a> tokio_postgres::types::FromSql<'a>,
{
    row.try_get(idx).map_err(AppError::from)
}

const CANDIDATE_TYPES: &[Type] = &[
    Type::UUID,
    Type::BOOL,
    Type::INT4,
    Type::INT8,
    Type::FLOAT8,
    Type::TEXT,
    Type::TIMESTAMPTZ,
    Type::DATE,
    Type::JSONB,
    Type::TEXT_ARRAY,
    Type::UUID_ARRAY,
    Type::BYTEA,
];

fn infer_pg_type(param: &(dyn ToSql + Sync)) -> Type {
    let mut scratch = BytesMut::new();
    for ty in CANDIDATE_TYPES {
        scratch.clear();
        if param.to_sql_checked(ty, &mut scratch).is_ok() {
            return ty.clone();
        }
    }
    Type::UNKNOWN
}

fn typed_params<'a>(params: &[&'a (dyn ToSql + Sync)]) -> Vec<(&'a (dyn ToSql + Sync), Type)> {
    params.iter().map(|&p| (p, infer_pg_type(p))).collect()
}

fn map_db_err(op: &str, sql: &str, err: tokio_postgres::Error) -> AppError {
    #[cfg(target_arch = "wasm32")]
    {
        let first_line = sql.trim().lines().next().unwrap_or("");
        worker::console_error!(
            "{}",
            serde_json::json!({
                "event": "pg_query_error",
                "op": op,
                "sql_prefix": first_line,
                "error": err.to_string()
            })
        );
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (op, sql);
    AppError::from(err)
}

pub async fn pg_fetch_all<T: FromPgRow>(
    db: &impl GenericClient,
    sql: &str,
    params: &[&(dyn ToSql + Sync)],
) -> AppResult<Vec<T>> {
    let typed = typed_params(params);
    let rows = db
        .query_typed(sql, &typed)
        .await
        .map_err(|e| map_db_err("pg_fetch_all", sql, e))?;
    rows.iter().map(T::from_row).collect()
}

pub async fn pg_fetch_one<T: FromPgRow>(
    db: &impl GenericClient,
    sql: &str,
    params: &[&(dyn ToSql + Sync)],
) -> AppResult<T> {
    let typed = typed_params(params);
    let row = db
        .query_typed_one(sql, &typed)
        .await
        .map_err(|e| map_db_err("pg_fetch_one", sql, e))?;
    T::from_row(&row)
}

pub async fn pg_fetch_opt<T: FromPgRow>(
    db: &impl GenericClient,
    sql: &str,
    params: &[&(dyn ToSql + Sync)],
) -> AppResult<Option<T>> {
    let typed = typed_params(params);
    match db.query_typed_opt(sql, &typed).await {
        Ok(Some(row)) => Ok(Some(T::from_row(&row)?)),
        Ok(None) => Ok(None),
        Err(e) => Err(map_db_err("pg_fetch_opt", sql, e)),
    }
}

pub async fn pg_query(
    db: &impl GenericClient,
    sql: &str,
    params: &[&(dyn ToSql + Sync)],
) -> AppResult<Vec<PgRow>> {
    let typed = typed_params(params);
    db.query_typed(sql, &typed)
        .await
        .map_err(|e| map_db_err("pg_query", sql, e))
}

pub async fn pg_query_one(
    db: &impl GenericClient,
    sql: &str,
    params: &[&(dyn ToSql + Sync)],
) -> AppResult<PgRow> {
    let typed = typed_params(params);
    db.query_typed_one(sql, &typed)
        .await
        .map_err(|e| map_db_err("pg_query_one", sql, e))
}

pub async fn pg_query_opt(
    db: &impl GenericClient,
    sql: &str,
    params: &[&(dyn ToSql + Sync)],
) -> AppResult<Option<PgRow>> {
    let typed = typed_params(params);
    db.query_typed_opt(sql, &typed)
        .await
        .map_err(|e| map_db_err("pg_query_opt", sql, e))
}

pub async fn pg_exec(
    db: &impl GenericClient,
    sql: &str,
    params: &[&(dyn ToSql + Sync)],
) -> AppResult<u64> {
    let typed = typed_params(params);
    db.execute_typed(sql, &typed)
        .await
        .map_err(|e| map_db_err("pg_exec", sql, e))
}

#[cfg(target_arch = "wasm32")]
pub async fn connect_hyperdrive(env: &worker::Env) -> AppResult<PgClient> {
    let hyperdrive = env
        .hyperdrive("DB")
        .map_err(|e| AppError::Internal(format!("hyperdrive DB binding missing: {e}")))?;

    let socket = hyperdrive
        .connect()
        .map_err(|e| AppError::Internal(format!("hyperdrive socket connect failed: {e}")))?;

    let config = hyperdrive
        .connection_string()
        .parse::<tokio_postgres::Config>()
        .map_err(|e| AppError::Internal(format!("invalid hyperdrive connection string: {e}")))?;

    let (client, connection) = config
        .connect_raw(socket, tokio_postgres::NoTls)
        .await
        .map_err(|e| AppError::Internal(format!("postgres handshake failed: {e}")))?;

    worker::wasm_bindgen_futures::spawn_local(async move {
        if let Err(err) = connection.await {
            worker::console_error!(
                "{}",
                serde_json::json!({
                    "event": "pg_connection_ended",
                    "error": err.to_string()
                })
            );
        }
    });

    Ok(client)
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn connect_hyperdrive(_env: &worker::Env) -> AppResult<PgClient> {
    Err(AppError::Internal(
        "Hyperdrive connections require the wasm32 Cloudflare Workers runtime".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, Utc};
    use uuid::Uuid;

    #[test]
    fn infers_all_prepos_parameter_types() {
        let id = Uuid::new_v4();
        let none_id: Option<Uuid> = None;
        let flag = true;
        let n32 = 42_i32;
        let n64 = 1234_i64;
        let flt = 3.5_f64;
        let text = "PrepOS";
        let now = Utc::now();
        let day = NaiveDate::from_ymd_opt(2026, 12, 12).unwrap();
        let json_val = serde_json::json!({"ok": true});
        let tags = vec!["veg".to_string()];
        let uuids = vec![id];
        let bytes = vec![1_u8, 2, 3];

        assert_eq!(infer_pg_type(&id), Type::UUID);
        assert_eq!(infer_pg_type(&none_id), Type::UUID);
        assert_eq!(infer_pg_type(&flag), Type::BOOL);
        assert_eq!(infer_pg_type(&n32), Type::INT4);
        assert_eq!(infer_pg_type(&n64), Type::INT8);
        assert_eq!(infer_pg_type(&flt), Type::FLOAT8);
        assert_eq!(infer_pg_type(&text), Type::TEXT);
        assert_eq!(infer_pg_type(&now), Type::TIMESTAMPTZ);
        assert_eq!(infer_pg_type(&day), Type::DATE);
        assert_eq!(infer_pg_type(&json_val), Type::JSONB);
        assert_eq!(infer_pg_type(&tags), Type::TEXT_ARRAY);
        assert_eq!(infer_pg_type(&uuids), Type::UUID_ARRAY);
        assert_eq!(infer_pg_type(&bytes), Type::BYTEA);
    }
}
