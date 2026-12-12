use crate::error::{AppError, AppResult};
use minijinja::{AutoEscape, Environment};
use serde::Serialize;

const VERIFY_EMAIL_HTML: &str = include_str!("../../templates/emails/verify_email.html");
const RESET_PASSWORD_HTML: &str = include_str!("../../templates/emails/reset_password.html");
const ORDER_INVOICE_HTML: &str = include_str!("../../templates/emails/order_invoice.html");

#[derive(Clone)]
pub struct TemplateRenderer {
    env: Environment<'static>,
}

impl TemplateRenderer {
    pub fn new() -> AppResult<Self> {
        let mut env = Environment::new();
        env.set_auto_escape_callback(|name| {
            if name.ends_with(".html") {
                AutoEscape::Html
            } else {
                AutoEscape::None
            }
        });
        env.add_template("verify_email.html", VERIFY_EMAIL_HTML)
            .map_err(|e| AppError::Internal(format!("template load failed: {}", e)))?;
        env.add_template("reset_password.html", RESET_PASSWORD_HTML)
            .map_err(|e| AppError::Internal(format!("template load failed: {}", e)))?;
        env.add_template("order_invoice.html", ORDER_INVOICE_HTML)
            .map_err(|e| AppError::Internal(format!("template load failed: {}", e)))?;

        Ok(Self { env })
    }

    pub fn render<C: Serialize>(&self, name: &str, ctx: &C) -> AppResult<String> {
        let tmpl = self
            .env
            .get_template(name)
            .map_err(|e| AppError::Internal(format!("template '{}' missing: {}", name, e)))?;
        tmpl.render(ctx)
            .map_err(|e| AppError::Internal(format!("template '{}' render error: {}", name, e)))
    }
}
