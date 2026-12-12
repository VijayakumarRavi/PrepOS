use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::infra::storage::MAX_AVATAR_BYTES;
use serde::{de::DeserializeOwned, Serialize};
use std::collections::HashMap;
use url::Url;
use uuid::Uuid;
use worker::{FormEntry, Headers, Request, Response, Result as WorkerResult};

pub fn json_ok<T: Serialize>(body: &T) -> WorkerResult<Response> {
    Response::from_json(body)
}

pub fn json_created<T: Serialize>(body: &T) -> WorkerResult<Response> {
    Ok(Response::from_json(body)?.with_status(201))
}

pub async fn parse_json_body<T: DeserializeOwned>(req: &mut Request) -> AppResult<T> {
    let text = req
        .text()
        .await
        .map_err(|e| AppError::BadRequest(format!("Invalid request body: {e}")))?;
    serde_json::from_str(&text)
        .map_err(|e| AppError::BadRequest(format!("Invalid JSON payload: {e}")))
}

pub async fn parse_optional_json_body<T: DeserializeOwned>(
    req: &mut Request,
) -> AppResult<Option<T>> {
    let text = req
        .text()
        .await
        .map_err(|e| AppError::BadRequest(format!("Invalid request body: {e}")))?;
    if text.trim().is_empty() {
        return Ok(None);
    }
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|e| AppError::BadRequest(format!("Invalid JSON payload: {e}")))
}

pub async fn read_uploaded_image(req: &mut Request, field_names: &[&str]) -> AppResult<Vec<u8>> {
    let form = req
        .form_data()
        .await
        .map_err(|e| AppError::BadRequest(format!("Multipart error: {e}")))?;

    for name in field_names {
        if let Some(FormEntry::File(file)) = form.get(name) {
            let bytes = file
                .bytes()
                .await
                .map_err(|e| AppError::BadRequest(format!("Failed reading upload: {e}")))?;
            if bytes.len() > MAX_AVATAR_BYTES {
                return Err(AppError::BadRequest("Image exceeds 5 MB limit".into()));
            }
            return Ok(bytes);
        }
    }

    Ok(Vec::new())
}

pub fn query_map(req: &Request) -> HashMap<String, String> {
    req.url()
        .ok()
        .map(|u: Url| u.query_pairs().into_owned().collect())
        .unwrap_or_default()
}

pub fn parse_uuid_param(raw: Option<&String>, label: &str) -> AppResult<Uuid> {
    let s = raw.ok_or_else(|| AppError::BadRequest(format!("Missing {label} parameter")))?;
    Uuid::parse_str(s).map_err(|_| AppError::BadRequest(format!("Invalid {label} UUID")))
}

pub fn with_header(resp: Response, key: &str, value: &str) -> WorkerResult<Response> {
    let headers = Headers::new();
    for (k, v) in resp.headers().entries() {
        let _ = headers.append(&k, &v);
    }
    headers.set(key, value)?;
    Ok(resp.with_headers(headers))
}

pub fn finish_result(res: AppResult<Response>) -> WorkerResult<Response> {
    match res {
        Ok(resp) => Ok(resp),
        Err(err) => err.into_worker_response(),
    }
}

pub fn build_cors_preflight(_req: &Request, state: &AppState) -> WorkerResult<Response> {
    let headers = Headers::new();
    headers.set("Access-Control-Allow-Origin", &state.config.public_app_url)?;
    headers.set(
        "Access-Control-Allow-Methods",
        "GET, POST, PUT, PATCH, DELETE, OPTIONS",
    )?;
    headers.set(
        "Access-Control-Allow-Headers",
        "Authorization, Accept, Content-Type, Idempotency-Key",
    )?;
    headers.set("Access-Control-Allow-Credentials", "true")?;
    headers.set("Access-Control-Max-Age", "3600")?;
    Ok(Response::empty()?.with_status(204).with_headers(headers))
}
