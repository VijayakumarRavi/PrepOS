use crate::error::{AppError, AppResult};
use std::path::Component;

pub const MAX_AVATAR_BYTES: usize = 5 * 1024 * 1024; // 5 MB

#[derive(Debug, Clone)]
pub struct ValidatedImage {
    pub extension: &'static str,
    pub content_type: &'static str,
}

/// Validates image magic bytes so untrusted uploads cannot masquerade as images.
pub fn validate_image_bytes(bytes: &[u8]) -> AppResult<ValidatedImage> {
    if bytes.is_empty() {
        return Err(AppError::BadRequest("Uploaded image is empty".into()));
    }
    if bytes.len() > MAX_AVATAR_BYTES {
        return Err(AppError::BadRequest(
            "Image exceeds maximum allowed size of 5 MB".into(),
        ));
    }

    if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Ok(ValidatedImage {
            extension: "png",
            content_type: "image/png",
        });
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Ok(ValidatedImage {
            extension: "jpg",
            content_type: "image/jpeg",
        });
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Ok(ValidatedImage {
            extension: "webp",
            content_type: "image/webp",
        });
    }

    Err(AppError::BadRequest(
        "Unsupported image format. Please upload PNG, JPEG, or WebP.".into(),
    ))
}

#[derive(Clone)]
pub struct ObjectStorage {
    bucket: Option<worker::Bucket>,
}

impl ObjectStorage {
    pub fn from_worker_env(env: &worker::Env) -> Self {
        Self {
            bucket: env.bucket("MEDIA_BUCKET").ok(),
        }
    }

    pub fn is_configured(&self) -> bool {
        self.bucket.is_some()
    }

    pub fn public_url_for(&self, key: &str, api_base: &str) -> String {
        format!(
            "{}/api/v1/media/{}",
            api_base.trim_end_matches('/'),
            key.trim_start_matches('/')
        )
    }

    pub async fn put_object(&self, key: &str, bytes: &[u8], content_type: &str) -> AppResult<()> {
        let clean_key = sanitize_key(key)?;
        let bucket = self
            .bucket
            .as_ref()
            .ok_or_else(|| AppError::Internal("MEDIA_BUCKET R2 binding missing".into()))?;

        let meta = worker::HttpMetadata {
            content_type: Some(content_type.to_string()),
            cache_control: Some("public, max-age=86400".to_string()),
            ..Default::default()
        };
        bucket
            .put(&clean_key, bytes.to_vec())
            .http_metadata(meta)
            .execute()
            .await
            .map_err(|e| AppError::Internal(format!("R2 put failed: {e}")))?;
        Ok(())
    }

    pub async fn get_object(&self, key: &str) -> AppResult<(Vec<u8>, String)> {
        let clean_key = sanitize_key(key)?;
        let bucket = self
            .bucket
            .as_ref()
            .ok_or_else(|| AppError::Internal("MEDIA_BUCKET R2 binding missing".into()))?;

        let obj = bucket
            .get(&clean_key)
            .execute()
            .await
            .map_err(|e| AppError::Internal(format!("R2 get failed: {e}")))?
            .ok_or_else(|| AppError::NotFound("Media object not found".into()))?;

        let ct = obj
            .http_metadata()
            .content_type
            .unwrap_or_else(|| "application/octet-stream".to_string());
        let body = obj
            .body()
            .ok_or_else(|| AppError::NotFound("Media object body missing".into()))?
            .bytes()
            .await
            .map_err(|e| AppError::Internal(format!("R2 read body failed: {e}")))?;
        Ok((body, ct))
    }

    pub async fn delete_object(&self, key: &str) -> AppResult<()> {
        let clean_key = sanitize_key(key)?;
        let Some(bucket) = self.bucket.as_ref() else {
            return Ok(());
        };
        let _ = bucket.delete(&clean_key).await;
        Ok(())
    }
}

fn sanitize_key(key: &str) -> AppResult<String> {
    let trimmed = key.trim_start_matches('/');
    let p = std::path::Path::new(trimmed);
    let mut parts = Vec::new();
    for comp in p.components() {
        match comp {
            Component::Normal(s) => {
                let text = s
                    .to_str()
                    .ok_or_else(|| AppError::BadRequest("Invalid key".into()))?;
                parts.push(text.to_string());
            }
            _ => return Err(AppError::BadRequest("Invalid media key path".into())),
        }
    }
    if parts.is_empty() {
        return Err(AppError::BadRequest("Empty media key".into()));
    }
    Ok(parts.join("/"))
}
