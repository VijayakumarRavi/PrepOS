use crate::config::EmailConfig;
use crate::error::AppResult;
use crate::infra::templates::TemplateRenderer;
#[cfg(target_arch = "wasm32")]
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceLineItem {
    pub item_name: String,
    pub variant_name: String,
    pub addons_text: String,
    pub quantity: i32,
    pub line_total_formatted: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderInvoiceData {
    pub customer_name: String,
    pub order_number: String,
    pub delivered_at: String,
    pub delivery_address: String,
    pub payment_method: String,
    pub payment_status: String,
    pub items: Vec<InvoiceLineItem>,
    pub subtotal_formatted: String,
    pub discount_formatted: Option<String>,
    pub packaging_formatted: String,
    pub delivery_formatted: String,
    pub tax_formatted: String,
    pub total_formatted: String,
    pub tracking_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EmailKind {
    VerifyEmail {
        full_name: String,
        kitchen_name: String,
        verify_url: String,
        expires_hours: u64,
    },
    ResetPassword {
        full_name: String,
        kitchen_name: String,
        reset_url: String,
        expires_minutes: u64,
    },
    OrderInvoice(Box<OrderInvoiceData>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailJob {
    pub to_email: String,
    pub kind: EmailKind,
}

#[derive(Debug, Clone)]
pub struct CapturedEmail {
    pub to_email: String,
    pub subject: String,
    pub html_body: String,
    pub text_body: String,
}

#[derive(Clone)]
pub struct MailQueue {
    cfg: EmailConfig,
    templates: TemplateRenderer,
    ctx: Option<Arc<worker::Context>>,
    capture: Option<Arc<Mutex<Vec<CapturedEmail>>>>,
}

impl MailQueue {
    pub fn from_worker(
        cfg: EmailConfig,
        templates: TemplateRenderer,
        ctx: worker::Context,
    ) -> Self {
        Self {
            cfg,
            templates,
            ctx: Some(Arc::new(ctx)),
            capture: None,
        }
    }

    pub fn new_capture(cfg: EmailConfig, templates: TemplateRenderer) -> Self {
        Self {
            cfg,
            templates,
            ctx: None,
            capture: Some(Arc::new(Mutex::new(Vec::new()))),
        }
    }

    /// Dispatches email asynchronously via `ctx.wait_until` so HTTP latency stays minimal.
    pub async fn enqueue(&self, job: EmailJob) -> AppResult<()> {
        let rendered = render_job(&self.templates, &job)?;

        if let Some(ref sink) = self.capture {
            let mut guard = sink.lock().expect("mail capture mutex poisoned");
            guard.push(rendered);
            return Ok(());
        }

        #[cfg(target_arch = "wasm32")]
        {
            let cfg = self.cfg.clone();
            let fut = async move {
                if let Err(err) = deliver_email(&cfg, &rendered).await {
                    worker::console_error!(
                        "{}",
                        serde_json::json!({
                            "event": "email_delivery_failed",
                            "to": rendered.to_email,
                            "subject": rendered.subject,
                            "error": err
                        })
                    );
                }
            };
            if let Some(ref ctx) = self.ctx {
                ctx.wait_until(fut);
            } else {
                fut.await;
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (&self.cfg, &self.ctx, rendered);
        }

        Ok(())
    }

    pub fn take_captured(&self) -> Vec<CapturedEmail> {
        let Some(ref sink) = self.capture else {
            return Vec::new();
        };
        let mut guard = sink.lock().expect("mail capture mutex poisoned");
        std::mem::take(&mut *guard)
    }
}

#[derive(Serialize)]
struct VerifyCtx<'a> {
    full_name: &'a str,
    kitchen_name: &'a str,
    verify_url: &'a str,
    expires_hours: u64,
}

#[derive(Serialize)]
struct ResetCtx<'a> {
    full_name: &'a str,
    kitchen_name: &'a str,
    reset_url: &'a str,
    expires_minutes: u64,
}

#[derive(Serialize)]
struct InvoiceCtx<'a> {
    customer_name: &'a str,
    order_number: &'a str,
    delivered_at: &'a str,
    delivery_address: &'a str,
    payment_method: &'a str,
    payment_status: &'a str,
    items: &'a [InvoiceLineItem],
    subtotal_formatted: &'a str,
    discount_formatted: &'a Option<String>,
    packaging_formatted: &'a str,
    delivery_formatted: &'a str,
    tax_formatted: &'a str,
    total_formatted: &'a str,
    tracking_url: &'a str,
}

fn render_job(templates: &TemplateRenderer, job: &EmailJob) -> AppResult<CapturedEmail> {
    let (subject, html_body, text_body) = match &job.kind {
        EmailKind::VerifyEmail {
            full_name,
            kitchen_name,
            verify_url,
            expires_hours,
        } => {
            let html = templates.render(
                "verify_email.html",
                &VerifyCtx {
                    full_name,
                    kitchen_name,
                    verify_url,
                    expires_hours: *expires_hours,
                },
            )?;
            let text = format!(
                "Hi {},\n\nVerify your {} email address using this link (expires in {} hours):\n{}\n",
                full_name, kitchen_name, expires_hours, verify_url
            );
            (format!("Verify your {} account", kitchen_name), html, text)
        }
        EmailKind::ResetPassword {
            full_name,
            kitchen_name,
            reset_url,
            expires_minutes,
        } => {
            let html = templates.render(
                "reset_password.html",
                &ResetCtx {
                    full_name,
                    kitchen_name,
                    reset_url,
                    expires_minutes: *expires_minutes,
                },
            )?;
            let text = format!(
                "Hi {},\n\nReset your {} password using this link (expires in {} minutes):\n{}\n",
                full_name, kitchen_name, expires_minutes, reset_url
            );
            (format!("Reset your {} password", kitchen_name), html, text)
        }
        EmailKind::OrderInvoice(inv) => {
            let html = templates.render(
                "order_invoice.html",
                &InvoiceCtx {
                    customer_name: &inv.customer_name,
                    order_number: &inv.order_number,
                    delivered_at: &inv.delivered_at,
                    delivery_address: &inv.delivery_address,
                    payment_method: &inv.payment_method,
                    payment_status: &inv.payment_status,
                    items: &inv.items,
                    subtotal_formatted: &inv.subtotal_formatted,
                    discount_formatted: &inv.discount_formatted,
                    packaging_formatted: &inv.packaging_formatted,
                    delivery_formatted: &inv.delivery_formatted,
                    tax_formatted: &inv.tax_formatted,
                    total_formatted: &inv.total_formatted,
                    tracking_url: &inv.tracking_url,
                },
            )?;
            let items_txt: String = inv
                .items
                .iter()
                .map(|i| {
                    format!(
                        "- {}x {} ({}) = {}",
                        i.quantity, i.item_name, i.variant_name, i.line_total_formatted
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            let text = format!(
                "Hi {},\n\nYour order {} has been delivered ({}).\n\nItems:\n{}\n\nSubtotal: {}\nPackaging: {}\nDelivery: {}\nTax: {}\nTotal Paid: {}\n\nView order & leave a review: {}\n",
                inv.customer_name,
                inv.order_number,
                inv.delivered_at,
                items_txt,
                inv.subtotal_formatted,
                inv.packaging_formatted,
                inv.delivery_formatted,
                inv.tax_formatted,
                inv.total_formatted,
                inv.tracking_url
            );
            (
                format!("Order {} Delivered — Summary & Invoice", inv.order_number),
                html,
                text,
            )
        }
    };

    Ok(CapturedEmail {
        to_email: job.to_email.clone(),
        subject,
        html_body,
        text_body,
    })
}

#[cfg(target_arch = "wasm32")]
fn extract_email_addr(mailbox: &str) -> &str {
    if let (Some(start), Some(end)) = (mailbox.find('<'), mailbox.rfind('>')) {
        if end > start + 1 {
            return mailbox[start + 1..end].trim();
        }
    }
    mailbox.trim()
}

#[cfg(target_arch = "wasm32")]
async fn deliver_email(cfg: &EmailConfig, mail: &CapturedEmail) -> Result<(), String> {
    if let Some(ref api_key) = cfg.resend_api_key {
        return send_resend(api_key, &cfg.from, mail).await;
    }
    if let Some(ref api_key) = cfg.brevo_api_key {
        return send_brevo(api_key, &cfg.from, mail).await;
    }
    if let Some(ref host) = cfg.smtp_host {
        return send_smtp_socket(cfg, host, mail).await;
    }
    Err("No email provider configured (set RESEND_API_KEY, BREVO_API_KEY, or SMTP_HOST)".into())
}

#[cfg(target_arch = "wasm32")]
async fn send_resend(api_key: &str, from: &str, mail: &CapturedEmail) -> Result<(), String> {
    let payload = serde_json::json!({
        "from": from,
        "to": [mail.to_email],
        "subject": mail.subject,
        "html": mail.html_body,
        "text": mail.text_body
    });
    post_json_email(
        "https://api.resend.com/emails",
        "Authorization",
        &format!("Bearer {api_key}"),
        &payload,
    )
    .await
}

#[cfg(target_arch = "wasm32")]
async fn send_brevo(api_key: &str, from: &str, mail: &CapturedEmail) -> Result<(), String> {
    let payload = serde_json::json!({
        "sender": { "email": extract_email_addr(from), "name": "PrepOS Kitchen" },
        "to": [{ "email": mail.to_email }],
        "subject": mail.subject,
        "htmlContent": mail.html_body,
        "textContent": mail.text_body
    });
    post_json_email(
        "https://api.brevo.com/v3/smtp/email",
        "api-key",
        api_key,
        &payload,
    )
    .await
}

#[cfg(target_arch = "wasm32")]
async fn post_json_email(
    url: &str,
    auth_header: &str,
    auth_value: &str,
    payload: &serde_json::Value,
) -> Result<(), String> {
    use worker::{Fetch, Headers, Method, Request, RequestInit};

    let headers = Headers::new();
    headers
        .set(auth_header, auth_value)
        .map_err(|e| e.to_string())?;
    headers
        .set("Content-Type", "application/json")
        .map_err(|e| e.to_string())?;
    let body = serde_json::to_string(payload).map_err(|e| e.to_string())?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(worker::wasm_bindgen::JsValue::from_str(&body)));
    let req = Request::new_with_init(url, &init).map_err(|e| e.to_string())?;
    let mut resp = Fetch::Request(req)
        .send()
        .await
        .map_err(|e| format!("email HTTP request failed: {e}"))?;
    let status = resp.status_code();
    if status >= 400 {
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("email API returned HTTP {status}: {text}"));
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn send_smtp_socket(
    cfg: &EmailConfig,
    host: &str,
    mail: &CapturedEmail,
) -> Result<(), String> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use worker::{SecureTransport, Socket};

    async fn read_smtp_reply<R: AsyncBufReadExt + Unpin>(
        reader: &mut R,
        expected_prefix: &str,
    ) -> Result<String, String> {
        let mut full = String::new();
        loop {
            let mut line = String::new();
            let n = reader
                .read_line(&mut line)
                .await
                .map_err(|e| format!("smtp read error: {e}"))?;
            if n == 0 {
                return Err("smtp connection closed unexpectedly".into());
            }
            full.push_str(&line);
            if line.len() >= 4 && line.as_bytes()[3] == b' ' {
                if !line.starts_with(expected_prefix) {
                    return Err(format!("smtp unexpected reply: {}", full.trim()));
                }
                return Ok(full);
            }
        }
    }

    let use_starttls = cfg.smtp_port == 587;
    let transport = if !cfg.smtp_use_tls {
        SecureTransport::Off
    } else if use_starttls {
        SecureTransport::StartTls
    } else {
        SecureTransport::On
    };

    let socket = Socket::builder()
        .secure_transport(transport)
        .connect(host, cfg.smtp_port)
        .map_err(|e| format!("smtp socket connect error: {e}"))?;

    let mut reader = BufReader::new(socket);
    read_smtp_reply(&mut reader, "220").await?;
    reader
        .get_mut()
        .write_all(b"EHLO prepos.workers.dev\r\n")
        .await
        .map_err(|e| e.to_string())?;
    read_smtp_reply(&mut reader, "250").await?;

    if cfg.smtp_use_tls && use_starttls {
        reader
            .get_mut()
            .write_all(b"STARTTLS\r\n")
            .await
            .map_err(|e| e.to_string())?;
        read_smtp_reply(&mut reader, "220").await?;
        let plain_socket = reader.into_inner();
        let tls_socket = plain_socket.start_tls();
        reader = BufReader::new(tls_socket);
        reader
            .get_mut()
            .write_all(b"EHLO prepos.workers.dev\r\n")
            .await
            .map_err(|e| e.to_string())?;
        read_smtp_reply(&mut reader, "250").await?;
    }

    if let (Some(u), Some(p)) = (&cfg.smtp_username, &cfg.smtp_password) {
        let auth_plain = format!("\0{}\0{}", u, p);
        let encoded = STANDARD.encode(auth_plain.as_bytes());
        let cmd = format!("AUTH PLAIN {encoded}\r\n");
        reader
            .get_mut()
            .write_all(cmd.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        read_smtp_reply(&mut reader, "235").await?;
    }

    let from_addr = extract_email_addr(&cfg.from);
    let to_addr = extract_email_addr(&mail.to_email);
    reader
        .get_mut()
        .write_all(format!("MAIL FROM:<{from_addr}>\r\n").as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    read_smtp_reply(&mut reader, "250").await?;

    reader
        .get_mut()
        .write_all(format!("RCPT TO:<{to_addr}>\r\n").as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    read_smtp_reply(&mut reader, "250").await?;

    reader
        .get_mut()
        .write_all(b"DATA\r\n")
        .await
        .map_err(|e| e.to_string())?;
    read_smtp_reply(&mut reader, "354").await?;

    let boundary = "----=_Part_PrepOS_Boundary_98421";
    let safe_subject = mail.subject.replace(['\r', '\n'], " ");
    let mime = format!(
        "From: {}\r\nTo: {}\r\nSubject: {}\r\nMIME-Version: 1.0\r\nContent-Type: multipart/alternative; boundary=\"{}\"\r\n\r\n--{}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{}\r\n\r\n--{}\r\nContent-Type: text/html; charset=utf-8\r\n\r\n{}\r\n\r\n--{}--\r\n.\r\n",
        cfg.from,
        mail.to_email,
        safe_subject,
        boundary,
        boundary,
        mail.text_body.replace("\r\n.", "\r\n..").replace("\n.", "\n.."),
        boundary,
        mail.html_body.replace("\r\n.", "\r\n..").replace("\n.", "\n.."),
        boundary
    );
    reader
        .get_mut()
        .write_all(mime.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    read_smtp_reply(&mut reader, "250").await?;

    let _ = reader.get_mut().write_all(b"QUIT\r\n").await;
    Ok(())
}
