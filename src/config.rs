use worker::Env;

#[derive(Debug, Clone)]
pub struct EmailConfig {
    pub from: String,
    pub resend_api_key: Option<String>,
    pub brevo_api_key: Option<String>,
    pub smtp_host: Option<String>,
    pub smtp_port: u16,
    pub smtp_username: Option<String>,
    pub smtp_password: Option<String>,
    pub smtp_use_tls: bool,
}

#[derive(Debug, Clone)]
pub struct OidcProviderConfig {
    pub provider_id: String,
    pub display_name: String,
    pub issuer_url: String,
    pub client_id: String,
    pub client_secret: String,
    pub auth_endpoint: Option<String>,
    pub token_endpoint: Option<String>,
    pub userinfo_endpoint: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub public_app_url: String,
    pub public_api_url: String,
    pub upstash_rest_url: String,
    pub upstash_rest_token: String,
    pub session_secret: String,
    pub cookie_secure: bool,
    pub session_ttl_secs: u64,
    pub verify_ttl_secs: u64,
    pub reset_ttl_secs: u64,
    pub kitchen_timezone: String,
    pub email: EmailConfig,
    pub bootstrap_admin_email: Option<String>,
    pub bootstrap_admin_password: Option<String>,
    pub bootstrap_admin_name: Option<String>,
    pub google_oidc: Option<OidcProviderConfig>,
    pub custom_oidc: Option<OidcProviderConfig>,
}

fn read_binding(env: &Env, key: &str) -> Option<String> {
    env.secret(key)
        .ok()
        .map(|s| s.to_string())
        .or_else(|| env.var(key).ok().map(|v| v.to_string()))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

impl AppConfig {
    pub fn from_worker_env(env: &Env, request_origin: &str) -> Self {
        let public_app_url = read_binding(env, "PUBLIC_APP_URL")
            .unwrap_or_else(|| request_origin.trim_end_matches('/').to_string())
            .trim_end_matches('/')
            .to_string();

        let public_api_url = read_binding(env, "PUBLIC_API_URL")
            .unwrap_or_else(|| public_app_url.clone())
            .trim_end_matches('/')
            .to_string();

        let upstash_rest_url = read_binding(env, "UPSTASH_REDIS_REST_URL")
            .unwrap_or_default()
            .trim_end_matches('/')
            .to_string();
        let upstash_rest_token = read_binding(env, "UPSTASH_REDIS_REST_TOKEN").unwrap_or_default();

        let session_secret = read_binding(env, "SESSION_SECRET")
            .unwrap_or_else(|| "dev-only-session-secret-change-before-production".to_string());

        let cookie_secure = read_binding(env, "COOKIE_SECURE")
            .map(|v| v == "true" || v == "1")
            .unwrap_or_else(|| public_app_url.starts_with("https://"));

        let email = EmailConfig {
            from: read_binding(env, "SMTP_FROM")
                .unwrap_or_else(|| "PrepOS Kitchen <no-reply@localhost>".to_string()),
            resend_api_key: read_binding(env, "RESEND_API_KEY"),
            brevo_api_key: read_binding(env, "BREVO_API_KEY"),
            smtp_host: read_binding(env, "SMTP_HOST"),
            smtp_port: read_binding(env, "SMTP_PORT")
                .and_then(|v| v.parse().ok())
                .unwrap_or(465),
            smtp_username: read_binding(env, "SMTP_USERNAME"),
            smtp_password: read_binding(env, "SMTP_PASSWORD"),
            smtp_use_tls: read_binding(env, "SMTP_USE_TLS")
                .map(|v| v == "true" || v == "1")
                .unwrap_or(true),
        };

        let google_oidc = match (
            read_binding(env, "GOOGLE_CLIENT_ID"),
            read_binding(env, "GOOGLE_CLIENT_SECRET"),
        ) {
            (Some(client_id), Some(client_secret)) => Some(OidcProviderConfig {
                provider_id: "google".to_string(),
                display_name: "Google".to_string(),
                issuer_url: "https://accounts.google.com".to_string(),
                client_id,
                client_secret,
                auth_endpoint: Some("https://accounts.google.com/o/oauth2/v2/auth".to_string()),
                token_endpoint: Some("https://oauth2.googleapis.com/token".to_string()),
                userinfo_endpoint: Some(
                    "https://openidconnect.googleapis.com/v1/userinfo".to_string(),
                ),
            }),
            _ => None,
        };

        let custom_oidc = match (
            read_binding(env, "OIDC_CLIENT_ID"),
            read_binding(env, "OIDC_CLIENT_SECRET"),
            read_binding(env, "OIDC_ISSUER_URL"),
        ) {
            (Some(client_id), Some(client_secret), Some(issuer)) => Some(OidcProviderConfig {
                provider_id: "oidc".to_string(),
                display_name: read_binding(env, "OIDC_PROVIDER_NAME")
                    .unwrap_or_else(|| "Enterprise SSO".to_string()),
                issuer_url: issuer.trim_end_matches('/').to_string(),
                client_id,
                client_secret,
                auth_endpoint: read_binding(env, "OIDC_AUTH_ENDPOINT"),
                token_endpoint: read_binding(env, "OIDC_TOKEN_ENDPOINT"),
                userinfo_endpoint: read_binding(env, "OIDC_USERINFO_ENDPOINT"),
            }),
            _ => None,
        };

        Self {
            public_app_url,
            public_api_url,
            upstash_rest_url,
            upstash_rest_token,
            session_secret,
            cookie_secure,
            session_ttl_secs: 60 * 60 * 24 * 7,
            verify_ttl_secs: 60 * 60 * 24,
            reset_ttl_secs: 60 * 30,
            kitchen_timezone: read_binding(env, "KITCHEN_TIME_ZONE")
                .unwrap_or_else(|| "Asia/Kolkata".to_string()),
            email,
            bootstrap_admin_email: read_binding(env, "BOOTSTRAP_ADMIN_EMAIL")
                .map(|s| s.to_lowercase()),
            bootstrap_admin_password: read_binding(env, "BOOTSTRAP_ADMIN_PASSWORD"),
            bootstrap_admin_name: read_binding(env, "BOOTSTRAP_ADMIN_NAME"),
            google_oidc,
            custom_oidc,
        }
    }

    pub fn validate_production(&self, is_prod: bool) -> Result<(), &'static str> {
        if !is_prod {
            return Ok(());
        }
        for raw_url in [&self.public_app_url, &self.public_api_url] {
            if !url::Url::parse(raw_url).is_ok_and(|u| {
                u.scheme() == "https"
                    && u.host_str().is_some_and(|host| host != "localhost")
                    && u.path() == "/"
                    && u.query().is_none()
                    && u.fragment().is_none()
            }) {
                return Err("production public URLs must be HTTPS origins");
            }
        }
        if !self.cookie_secure {
            return Err("production requires COOKIE_SECURE=true");
        }
        if self.session_secret.starts_with("dev-only-") || self.session_secret.len() < 32 {
            return Err("production requires a random SESSION_SECRET of at least 32 characters");
        }
        if !self.upstash_rest_url.starts_with("https://") || self.upstash_rest_token.is_empty() {
            return Err(
                "production requires HTTPS UPSTASH_REDIS_REST_URL and UPSTASH_REDIS_REST_TOKEN",
            );
        }
        if self.email.from.contains(".local") || !self.email.from.contains('@') {
            return Err("production requires a valid non-.local SMTP_FROM address");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prod_cfg() -> AppConfig {
        AppConfig {
            public_app_url: "https://shop.example.com".into(),
            public_api_url: "https://shop.example.com".into(),
            upstash_rest_url: "https://redis.upstash.io".into(),
            upstash_rest_token: "token123".into(),
            session_secret: "a".repeat(64),
            cookie_secure: true,
            session_ttl_secs: 604800,
            verify_ttl_secs: 86400,
            reset_ttl_secs: 1800,
            kitchen_timezone: "Asia/Kolkata".into(),
            email: EmailConfig {
                from: "Kitchen <no-reply@example.com>".into(),
                resend_api_key: Some("re_123".into()),
                brevo_api_key: None,
                smtp_host: None,
                smtp_port: 465,
                smtp_username: None,
                smtp_password: None,
                smtp_use_tls: true,
            },
            bootstrap_admin_email: None,
            bootstrap_admin_password: None,
            bootstrap_admin_name: None,
            google_oidc: None,
            custom_oidc: None,
        }
    }

    #[test]
    fn validate_production_checks_secrets_and_urls() {
        assert!(prod_cfg().validate_production(true).is_ok());

        let mut bad_secret = prod_cfg();
        bad_secret.session_secret = "dev-only-short".into();
        assert!(bad_secret.validate_production(true).is_err());

        let mut bad_upstash = prod_cfg();
        bad_upstash.upstash_rest_url = "http://localhost:8079".into();
        assert!(bad_upstash.validate_production(true).is_err());
    }
}
