use crate::config::OidcProviderConfig;
use crate::error::{AppError, AppResult};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::Utc;
use rand::{distributions::Alphanumeric, Rng};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OidcDiscovery {
    pub issuer: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub userinfo_endpoint: Option<String>,
    pub jwks_uri: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OidcTokenResponse {
    pub access_token: Option<String>,
    pub id_token: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OidcClaims {
    pub sub: String,
    pub email: Option<String>,
    pub email_verified: Option<bool>,
    pub name: Option<String>,
    pub picture: Option<String>,
    pub nonce: Option<String>,
    pub iss: Option<String>,
    pub aud: Option<serde_json::Value>,
    pub exp: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct VerifiedOidcUser {
    pub provider: String,
    pub subject: String,
    pub email: String,
    pub email_verified: bool,
    pub full_name: String,
}

#[derive(Clone, Default)]
pub struct OidcClient;

impl OidcClient {
    pub fn new() -> Self {
        Self
    }

    pub fn generate_pkce_pair() -> (String, String) {
        let verifier: String = rand::thread_rng()
            .sample_iter(&Alphanumeric)
            .take(64)
            .map(char::from)
            .collect();
        let mut hasher = Sha256::new();
        hasher.update(verifier.as_bytes());
        let challenge = URL_SAFE_NO_PAD.encode(hasher.finalize());
        (verifier, challenge)
    }

    pub async fn discover(&self, cfg: &OidcProviderConfig) -> AppResult<OidcDiscovery> {
        if let (Some(auth), Some(tok)) = (&cfg.auth_endpoint, &cfg.token_endpoint) {
            return Ok(OidcDiscovery {
                issuer: cfg.issuer_url.clone(),
                authorization_endpoint: auth.clone(),
                token_endpoint: tok.clone(),
                userinfo_endpoint: cfg.userinfo_endpoint.clone(),
                jwks_uri: if cfg.provider_id == "google" {
                    Some("https://www.googleapis.com/oauth2/v3/certs".to_string())
                } else {
                    None
                },
            });
        }

        let well_known = format!(
            "{}/.well-known/openid-configuration",
            cfg.issuer_url.trim_end_matches('/')
        );
        let text = fetch_text("GET", &well_known, None, None).await?;
        serde_json::from_str::<OidcDiscovery>(&text)
            .map_err(|e| AppError::Internal(format!("OIDC discovery JSON invalid: {e}")))
    }

    pub fn build_authorize_url(
        &self,
        discovery: &OidcDiscovery,
        cfg: &OidcProviderConfig,
        redirect_uri: &str,
        state: &str,
        nonce: &str,
        pkce_challenge: &str,
    ) -> String {
        format!(
            "{}?response_type=code&client_id={}&redirect_uri={}&scope={}&state={}&nonce={}&code_challenge={}&code_challenge_method=S256",
            discovery.authorization_endpoint,
            urlencoding::encode(&cfg.client_id),
            urlencoding::encode(redirect_uri),
            urlencoding::encode("openid email profile"),
            urlencoding::encode(state),
            urlencoding::encode(nonce),
            urlencoding::encode(pkce_challenge),
        )
    }

    pub async fn exchange_and_verify(
        &self,
        cfg: &OidcProviderConfig,
        code: &str,
        redirect_uri: &str,
        pkce_verifier: &str,
        expected_nonce: &str,
    ) -> AppResult<VerifiedOidcUser> {
        let discovery = self.discover(cfg).await?;
        let form_body = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("grant_type", "authorization_code")
            .append_pair("code", code)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("client_id", &cfg.client_id)
            .append_pair("client_secret", &cfg.client_secret)
            .append_pair("code_verifier", pkce_verifier)
            .finish();

        let token_text = fetch_text(
            "POST",
            &discovery.token_endpoint,
            Some(("Content-Type", "application/x-www-form-urlencoded")),
            Some(&form_body),
        )
        .await
        .map_err(|_| AppError::Unauthorized("OIDC provider rejected authorization code".into()))?;

        let tokens: OidcTokenResponse = serde_json::from_str(&token_text)
            .map_err(|e| AppError::Internal(format!("OIDC token JSON invalid: {e}")))?;

        let claims =
            if let (Some(id_token), Some(jwks_uri)) = (&tokens.id_token, &discovery.jwks_uri) {
                verify_rs256_id_token(
                    id_token,
                    jwks_uri,
                    &discovery.issuer,
                    &cfg.client_id,
                    expected_nonce,
                )
                .await?
            } else if let (Some(access_token), Some(userinfo_url)) =
                (&tokens.access_token, &discovery.userinfo_endpoint)
            {
                let auth_val = format!("Bearer {access_token}");
                let ui_text = fetch_text(
                    "GET",
                    userinfo_url,
                    Some(("Authorization", &auth_val)),
                    None,
                )
                .await
                .map_err(|_| AppError::Unauthorized("OIDC userinfo rejected token".into()))?;
                serde_json::from_str::<OidcClaims>(&ui_text)
                    .map_err(|e| AppError::Internal(format!("OIDC userinfo invalid: {e}")))?
            } else {
                return Err(AppError::Unauthorized(
                    "OIDC provider returned neither verifiable id_token nor userinfo".into(),
                ));
            };

        let email = claims
            .email
            .ok_or_else(|| AppError::Unauthorized("OIDC provider did not return an email".into()))?
            .trim()
            .to_lowercase();

        let email_verified = claims.email_verified.unwrap_or(false);
        if !email_verified {
            return Err(AppError::Forbidden(
                "Your social login email is not verified by the identity provider".into(),
            ));
        }

        let full_name = claims
            .name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| email.split('@').next().unwrap_or("Guest").to_string());

        Ok(VerifiedOidcUser {
            provider: cfg.provider_id.clone(),
            subject: claims.sub,
            email,
            email_verified,
            full_name,
        })
    }
}

#[derive(Deserialize)]
struct JwtHeader {
    alg: Option<String>,
    kid: Option<String>,
}

#[derive(Deserialize)]
struct JwkSet {
    keys: Vec<serde_json::Value>,
}

fn aud_matches(aud: Option<&serde_json::Value>, expected: &str) -> bool {
    match aud {
        Some(serde_json::Value::String(s)) => s == expected,
        Some(serde_json::Value::Array(arr)) => arr.iter().any(|v| v.as_str() == Some(expected)),
        _ => false,
    }
}

async fn verify_rs256_id_token(
    id_token: &str,
    jwks_uri: &str,
    issuer: &str,
    audience: &str,
    expected_nonce: &str,
) -> AppResult<OidcClaims> {
    let mut parts = id_token.split('.');
    let header_b64 = parts
        .next()
        .ok_or_else(|| AppError::Unauthorized("Invalid OIDC ID token".into()))?;
    let claims_b64 = parts
        .next()
        .ok_or_else(|| AppError::Unauthorized("Invalid OIDC ID token".into()))?;
    let sig_b64 = parts
        .next()
        .ok_or_else(|| AppError::Unauthorized("Invalid OIDC ID token".into()))?;
    if parts.next().is_some() {
        return Err(AppError::Unauthorized("Malformed OIDC ID token".into()));
    }

    let header_bytes = URL_SAFE_NO_PAD
        .decode(header_b64)
        .map_err(|_| AppError::Unauthorized("Invalid OIDC ID token header".into()))?;
    let header: JwtHeader = serde_json::from_slice(&header_bytes)
        .map_err(|_| AppError::Unauthorized("Invalid OIDC ID token header".into()))?;
    if header.alg.as_deref() != Some("RS256") {
        return Err(AppError::Unauthorized(
            "Unsupported OIDC ID token algorithm".into(),
        ));
    }
    let kid = header
        .kid
        .ok_or_else(|| AppError::Unauthorized("OIDC ID token missing key id".into()))?;

    let jwks_text = fetch_text("GET", jwks_uri, None, None)
        .await
        .map_err(|e| AppError::Internal(format!("JWKS fetch failed: {e}")))?;
    let jwks: JwkSet = serde_json::from_str(&jwks_text)
        .map_err(|e| AppError::Internal(format!("JWKS parse failed: {e}")))?;
    let jwk = jwks
        .keys
        .into_iter()
        .find(|k| k.get("kid").and_then(|v| v.as_str()) == Some(kid.as_str()))
        .ok_or_else(|| AppError::Unauthorized("Matching OIDC JWK not found".into()))?;

    let signing_input = format!("{header_b64}.{claims_b64}");
    let sig_bytes = URL_SAFE_NO_PAD
        .decode(sig_b64)
        .map_err(|_| AppError::Unauthorized("Invalid OIDC signature".into()))?;
    verify_rs256_with_jwk(&jwk, signing_input.as_bytes(), &sig_bytes).await?;

    let claims_bytes = URL_SAFE_NO_PAD
        .decode(claims_b64)
        .map_err(|_| AppError::Unauthorized("Invalid OIDC claims".into()))?;
    let claims: OidcClaims = serde_json::from_slice(&claims_bytes)
        .map_err(|_| AppError::Unauthorized("Invalid OIDC claims JSON".into()))?;

    let now = Utc::now().timestamp();
    if claims.exp.unwrap_or(0) <= now - 30 {
        return Err(AppError::Unauthorized("OIDC ID token has expired".into()));
    }
    if claims.iss.as_deref() != Some(issuer) {
        return Err(AppError::Unauthorized("OIDC issuer mismatch".into()));
    }
    if !aud_matches(claims.aud.as_ref(), audience) {
        return Err(AppError::Unauthorized("OIDC audience mismatch".into()));
    }
    if claims.nonce.as_deref() != Some(expected_nonce) {
        return Err(AppError::Unauthorized("OIDC nonce mismatch".into()));
    }

    Ok(claims)
}

#[cfg(target_arch = "wasm32")]
async fn fetch_text(
    method: &str,
    target_url: &str,
    extra_header: Option<(&str, &str)>,
    body: Option<&str>,
) -> AppResult<String> {
    use worker::{Fetch, Headers, Method, Request, RequestInit};

    let headers = Headers::new();
    if let Some((k, v)) = extra_header {
        headers
            .set(k, v)
            .map_err(|e| AppError::Internal(e.to_string()))?;
    }
    let m = match method {
        "POST" => Method::Post,
        _ => Method::Get,
    };
    let mut init = RequestInit::new();
    init.with_method(m).with_headers(headers);
    if let Some(b) = body {
        init.with_body(Some(worker::wasm_bindgen::JsValue::from_str(b)));
    }
    let req =
        Request::new_with_init(target_url, &init).map_err(|e| AppError::Internal(e.to_string()))?;
    let mut resp = Fetch::Request(req)
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("HTTP fetch failed: {e}")))?;
    let status = resp.status_code();
    let text = resp
        .text()
        .await
        .map_err(|e| AppError::Internal(format!("HTTP response read failed: {e}")))?;
    if status >= 400 {
        return Err(AppError::Internal(format!("HTTP {status}: {text}")));
    }
    Ok(text)
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_text(
    _method: &str,
    _target_url: &str,
    _extra_header: Option<(&str, &str)>,
    _body: Option<&str>,
) -> AppResult<String> {
    Err(AppError::Internal(
        "OIDC HTTP calls require wasm32 Cloudflare Workers runtime".into(),
    ))
}

#[cfg(target_arch = "wasm32")]
async fn verify_rs256_with_jwk(
    jwk: &serde_json::Value,
    signing_input: &[u8],
    signature: &[u8],
) -> AppResult<()> {
    use js_sys::{Array, Object, Reflect, Uint8Array, JSON};
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{CryptoKey, RsaHashedImportParams, WorkerGlobalScope};

    let global = js_sys::global();
    let crypto = if let Ok(scope) = global.clone().dyn_into::<WorkerGlobalScope>() {
        scope
            .crypto()
            .map_err(|e| AppError::Internal(format!("crypto unavailable: {:?}", e)))?
    } else {
        Reflect::get(&global, &JsValue::from_str("crypto"))
            .map_err(|e| AppError::Internal(format!("crypto lookup failed: {:?}", e)))?
            .dyn_into::<web_sys::Crypto>()
            .map_err(|_| AppError::Internal("Web Crypto missing".into()))?
    };
    let subtle = crypto.subtle();

    let jwk_str = serde_json::to_string(jwk).map_err(|e| AppError::Internal(e.to_string()))?;
    let jwk_obj: Object = JSON::parse(&jwk_str)
        .map_err(|e| AppError::Internal(format!("JWK JSON parse failed: {:?}", e)))?
        .unchecked_into();

    let params = RsaHashedImportParams::new(&JsValue::from_str("SHA-256"));
    Reflect::set(
        &params,
        &JsValue::from_str("name"),
        &JsValue::from_str("RSASSA-PKCS1-v1_5"),
    )
    .map_err(|e| AppError::Internal(format!("JWK alg params set failed: {:?}", e)))?;
    let usages = Array::of1(&JsValue::from_str("verify"));
    let key_promise = subtle
        .import_key_with_object("jwk", &jwk_obj, &params, false, &usages)
        .map_err(|e| AppError::Internal(format!("import JWK failed: {:?}", e)))?;
    let public_key: CryptoKey = JsFuture::from(key_promise)
        .await
        .map_err(|_| AppError::Unauthorized("Invalid OIDC JWK".into()))?
        .unchecked_into();

    let sig_arr = Uint8Array::from(signature);
    let data_arr = Uint8Array::from(signing_input);
    let verify_promise = subtle
        .verify_with_str_and_buffer_source_and_buffer_source(
            "RSASSA-PKCS1-v1_5",
            &public_key,
            &sig_arr,
            &data_arr,
        )
        .map_err(|e| AppError::Internal(format!("JWK verify call failed: {:?}", e)))?;
    let valid = JsFuture::from(verify_promise)
        .await
        .map_err(|_| AppError::Unauthorized("OIDC ID token verification failed".into()))?
        .as_bool()
        .unwrap_or(false);
    if !valid {
        return Err(AppError::Unauthorized(
            "OIDC ID token signature invalid".into(),
        ));
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
async fn verify_rs256_with_jwk(
    _jwk: &serde_json::Value,
    _signing_input: &[u8],
    _signature: &[u8],
) -> AppResult<()> {
    Err(AppError::Unauthorized(
        "OIDC JWK verification requires wasm32 Cloudflare Workers runtime".into(),
    ))
}
