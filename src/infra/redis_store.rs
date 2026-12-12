use crate::error::{AppError, AppResult};
use rand::{distributions::Alphanumeric, Rng};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionData {
    pub user_id: Uuid,
    pub role: String,
    pub email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OidcStateRecord {
    pub provider: String,
    pub pkce_verifier: String,
    pub nonce: String,
    pub redirect_to: String,
}

#[derive(Clone)]
pub struct RedisStore {
    rest_url: String,
    rest_token: String,
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Deserialize)]
struct UpstashResponse<T> {
    result: Option<T>,
    error: Option<String>,
}

impl RedisStore {
    pub fn from_upstash_rest(rest_url: String, rest_token: String) -> Self {
        Self {
            rest_url: rest_url.trim_end_matches('/').to_string(),
            rest_token,
        }
    }

    pub fn generate_token(len: usize) -> String {
        rand::thread_rng()
            .sample_iter(&Alphanumeric)
            .take(len)
            .map(char::from)
            .collect()
    }

    pub fn hash_token(raw: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(raw.as_bytes());
        hex::encode(hasher.finalize())
    }

    async fn exec<T: DeserializeOwned>(&self, command: Vec<Value>) -> AppResult<Option<T>> {
        if self.rest_url.is_empty() || self.rest_token.is_empty() {
            return Err(AppError::Redis(
                "UPSTASH_REDIS_REST_URL or UPSTASH_REDIS_REST_TOKEN is not configured".into(),
            ));
        }

        #[cfg(target_arch = "wasm32")]
        {
            use worker::{Fetch, Headers, Method, Request, RequestInit};

            let body = serde_json::to_string(&command)
                .map_err(|e| AppError::Internal(format!("serialize redis cmd: {e}")))?;
            let headers = Headers::new();
            headers
                .set("Authorization", &format!("Bearer {}", self.rest_token))
                .map_err(|e| AppError::Redis(e.to_string()))?;
            headers
                .set("Content-Type", "application/json")
                .map_err(|e| AppError::Redis(e.to_string()))?;

            let mut init = RequestInit::new();
            init.with_method(Method::Post)
                .with_headers(headers)
                .with_body(Some(worker::wasm_bindgen::JsValue::from_str(&body)));

            let req = Request::new_with_init(&self.rest_url, &init)
                .map_err(|e| AppError::Redis(e.to_string()))?;
            let mut resp = Fetch::Request(req)
                .send()
                .await
                .map_err(|e| AppError::Redis(format!("upstash request failed: {e}")))?;
            let status = resp.status_code();
            let text = resp
                .text()
                .await
                .map_err(|e| AppError::Redis(format!("upstash body error: {e}")))?;
            if status >= 400 {
                return Err(AppError::Redis(format!("upstash HTTP {status}: {text}")));
            }
            let parsed: UpstashResponse<T> = serde_json::from_str(&text)
                .map_err(|e| AppError::Redis(format!("upstash JSON parse error: {e}")))?;
            if let Some(err) = parsed.error {
                return Err(AppError::Redis(err));
            }
            Ok(parsed.result)
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = command;
            Err(AppError::Redis(
                "Upstash REST Fetch requires wasm32 Workers runtime".into(),
            ))
        }
    }

    pub async fn ping(&self) -> AppResult<()> {
        let _: Option<String> = self.exec(vec![json!("PING")]).await?;
        Ok(())
    }

    pub async fn create_session(&self, data: &SessionData, ttl_secs: u64) -> AppResult<String> {
        let raw_token = Self::generate_token(48);
        let token_hash = Self::hash_token(&raw_token);
        let key = format!("sess:{}", token_hash);
        let user_set_key = format!("user_sessions:{}", data.user_id);
        let payload = serde_json::to_string(data)
            .map_err(|e| AppError::Internal(format!("serialize session: {e}")))?;

        let _: Option<String> = self
            .exec(vec![
                json!("SET"),
                json!(key),
                json!(payload),
                json!("EX"),
                json!(ttl_secs),
            ])
            .await?;
        let _: Option<i64> = self
            .exec(vec![json!("SADD"), json!(user_set_key), json!(token_hash)])
            .await?;
        let _: Option<i64> = self
            .exec(vec![json!("EXPIRE"), json!(user_set_key), json!(ttl_secs)])
            .await?;
        Ok(raw_token)
    }

    pub async fn get_session(&self, raw_token: &str) -> AppResult<Option<SessionData>> {
        if raw_token.is_empty() {
            return Ok(None);
        }
        let key = format!("sess:{}", Self::hash_token(raw_token));
        let raw: Option<String> = self.exec(vec![json!("GET"), json!(key)]).await?;
        match raw {
            Some(json_str) => {
                let parsed = serde_json::from_str(&json_str)
                    .map_err(|e| AppError::Internal(format!("corrupt session: {e}")))?;
                Ok(Some(parsed))
            }
            None => Ok(None),
        }
    }

    pub async fn delete_session(&self, raw_token: &str) -> AppResult<()> {
        if raw_token.is_empty() {
            return Ok(());
        }
        let token_hash = Self::hash_token(raw_token);
        let key = format!("sess:{}", token_hash);
        if let Some(sess) = self.get_session(raw_token).await? {
            let user_set_key = format!("user_sessions:{}", sess.user_id);
            let _: Option<i64> = self
                .exec(vec![json!("SREM"), json!(user_set_key), json!(token_hash)])
                .await?;
        }
        let _: Option<i64> = self.exec(vec![json!("DEL"), json!(key)]).await?;
        Ok(())
    }

    pub async fn revoke_all_user_sessions(&self, user_id: Uuid) -> AppResult<()> {
        let user_set_key = format!("user_sessions:{}", user_id);
        let hashes: Vec<String> = self
            .exec(vec![json!("SMEMBERS"), json!(user_set_key)])
            .await?
            .unwrap_or_default();
        if !hashes.is_empty() {
            let mut cmd = vec![json!("DEL")];
            for h in hashes {
                cmd.push(json!(format!("sess:{}", h)));
            }
            let _: Option<i64> = self.exec(cmd).await?;
        }
        let _: Option<i64> = self.exec(vec![json!("DEL"), json!(user_set_key)]).await?;
        Ok(())
    }

    pub async fn create_verification_token(
        &self,
        user_id: Uuid,
        ttl_secs: u64,
    ) -> AppResult<String> {
        let raw = Self::generate_token(48);
        let key = format!("verify:{}", Self::hash_token(&raw));
        let _: Option<String> = self
            .exec(vec![
                json!("SET"),
                json!(key),
                json!(user_id.to_string()),
                json!("EX"),
                json!(ttl_secs),
            ])
            .await?;
        Ok(raw)
    }

    pub async fn consume_verification_token(&self, raw_token: &str) -> AppResult<Option<Uuid>> {
        let key = format!("verify:{}", Self::hash_token(raw_token));
        let val: Option<String> = self.exec(vec![json!("GETDEL"), json!(key)]).await?;
        Ok(val.and_then(|s| Uuid::parse_str(&s).ok()))
    }

    pub async fn create_reset_token(&self, user_id: Uuid, ttl_secs: u64) -> AppResult<String> {
        let raw = Self::generate_token(48);
        let key = format!("reset:{}", Self::hash_token(&raw));
        let _: Option<String> = self
            .exec(vec![
                json!("SET"),
                json!(key),
                json!(user_id.to_string()),
                json!("EX"),
                json!(ttl_secs),
            ])
            .await?;
        Ok(raw)
    }

    pub async fn consume_reset_token(&self, raw_token: &str) -> AppResult<Option<Uuid>> {
        let key = format!("reset:{}", Self::hash_token(raw_token));
        let val: Option<String> = self.exec(vec![json!("GETDEL"), json!(key)]).await?;
        Ok(val.and_then(|s| Uuid::parse_str(&s).ok()))
    }

    pub async fn save_oidc_state(
        &self,
        state: &str,
        browser: &str,
        record: &OidcStateRecord,
        ttl_secs: u64,
    ) -> AppResult<()> {
        let key = format!("oidc:{}:{}", Self::hash_token(browser), state);
        let payload = serde_json::to_string(record)
            .map_err(|e| AppError::Internal(format!("serialize oidc: {e}")))?;
        let _: Option<String> = self
            .exec(vec![
                json!("SET"),
                json!(key),
                json!(payload),
                json!("EX"),
                json!(ttl_secs),
            ])
            .await?;
        Ok(())
    }

    pub async fn consume_oidc_state(
        &self,
        state: &str,
        browser: &str,
    ) -> AppResult<Option<OidcStateRecord>> {
        let key = format!("oidc:{}:{}", Self::hash_token(browser), state);
        let raw: Option<String> = self.exec(vec![json!("GETDEL"), json!(key)]).await?;
        match raw {
            Some(json_str) => {
                let rec = serde_json::from_str(&json_str)
                    .map_err(|e| AppError::Internal(format!("corrupt oidc state: {e}")))?;
                Ok(Some(rec))
            }
            None => Ok(None),
        }
    }

    pub async fn check_rate_limit(
        &self,
        bucket: &str,
        identifier: &str,
        max_requests: u64,
        window_secs: i64,
    ) -> AppResult<bool> {
        let key = format!("rl:{}:{}", bucket, Self::hash_token(identifier));
        let count: u64 = self
            .exec(vec![json!("INCR"), json!(key)])
            .await?
            .unwrap_or(1);
        if count == 1 {
            let _: Option<i64> = self
                .exec(vec![json!("EXPIRE"), json!(key), json!(window_secs)])
                .await?;
        }
        Ok(count <= max_requests)
    }

    pub async fn save_pending_2fa(&self, user_id: Uuid, secret_base32: &str) -> AppResult<()> {
        let key = format!("2fa_setup:{}", user_id);
        let _: Option<String> = self
            .exec(vec![
                json!("SET"),
                json!(key),
                json!(secret_base32),
                json!("EX"),
                json!(600),
            ])
            .await?;
        Ok(())
    }

    pub async fn consume_pending_2fa(&self, user_id: Uuid) -> AppResult<Option<String>> {
        let key = format!("2fa_setup:{}", user_id);
        self.exec(vec![json!("GETDEL"), json!(key)]).await
    }

    pub async fn create_mfa_challenge(&self, user_id: Uuid) -> AppResult<String> {
        let raw = Self::generate_token(40);
        let key = format!("mfa:{}", Self::hash_token(&raw));
        let _: Option<String> = self
            .exec(vec![
                json!("SET"),
                json!(key),
                json!(user_id.to_string()),
                json!("EX"),
                json!(300),
            ])
            .await?;
        Ok(raw)
    }

    pub async fn consume_mfa_challenge(&self, raw_token: &str) -> AppResult<Option<Uuid>> {
        let key = format!("mfa:{}", Self::hash_token(raw_token));
        let val: Option<String> = self.exec(vec![json!("GETDEL"), json!(key)]).await?;
        Ok(val.and_then(|s| Uuid::parse_str(&s).ok()))
    }

    pub async fn claim_totp_step(&self, user_id: Uuid, step: u64) -> AppResult<bool> {
        let key = format!("totp_used:{}:{}", user_id, step);
        let res: Option<String> = self
            .exec(vec![
                json!("SET"),
                json!(key),
                json!("1"),
                json!("EX"),
                json!(90),
                json!("NX"),
            ])
            .await?;
        Ok(res.as_deref() == Some("OK"))
    }
}
