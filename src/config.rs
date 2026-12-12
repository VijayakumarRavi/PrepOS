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
pub struct AppConfig {
    pub public_app_url: String,
    pub public_api_url: String,
    pub supabase_url: String,
    pub supabase_publishable_key: String,
    pub kitchen_timezone: String,
    pub email: EmailConfig,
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

        Self {
            public_app_url,
            public_api_url,
            supabase_url: read_binding(env, "SUPABASE_URL")
                .unwrap_or_default()
                .trim_end_matches('/')
                .into(),
            supabase_publishable_key: read_binding(env, "SUPABASE_PUBLISHABLE_KEY")
                .unwrap_or_default(),
            kitchen_timezone: read_binding(env, "KITCHEN_TIME_ZONE")
                .unwrap_or_else(|| "Asia/Kolkata".to_string()),
            email,
        }
    }

    pub fn validate_production(&self, is_prod: bool) -> Result<(), &'static str> {
        if !is_prod {
            return Ok(());
        }
        for raw_url in [
            &self.public_app_url,
            &self.public_api_url,
            &self.supabase_url,
        ] {
            if !url::Url::parse(raw_url).is_ok_and(|u| {
                u.scheme() == "https"
                    && u.host_str().is_some_and(|host| host != "localhost")
                    && u.username().is_empty()
                    && u.password().is_none()
                    && u.path() == "/"
                    && u.query().is_none()
                    && u.fragment().is_none()
            }) {
                return Err("production public URLs must be HTTPS origins");
            }
        }
        if !self.supabase_publishable_key.starts_with("sb_publishable_") {
            return Err("production requires SUPABASE_PUBLISHABLE_KEY");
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
            supabase_url: "https://test.supabase.co".into(),
            supabase_publishable_key: "sb_publishable_test".into(),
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
        }
    }

    #[test]
    fn validate_production_checks_secrets_and_urls() {
        assert!(prod_cfg().validate_production(true).is_ok());

        for url in [
            "http://test.supabase.co",
            "https://test.supabase.co/path",
            "https://user@host",
        ] {
            let mut cfg = prod_cfg();
            cfg.supabase_url = url.into();
            assert!(cfg.validate_production(true).is_err());
        }
        let mut cfg = prod_cfg();
        cfg.supabase_publishable_key = "sb_secret_test".into();
        assert!(cfg.validate_production(true).is_err());
    }
}
