use prepos::config::EmailConfig;
use prepos::domain::moderation::{moderate_review_text, ModerationOutcome};
use prepos::infra::mailer::{EmailJob, EmailKind, InvoiceLineItem, MailQueue, OrderInvoiceData};
use prepos::infra::storage::validate_image_bytes;
use prepos::infra::templates::TemplateRenderer;

fn block_on_ready<F: std::future::Future>(fut: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    fn clone(_: *const ()) -> RawWaker {
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    fn noop(_: *const ()) {}
    const VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
    let mut cx = Context::from_waker(&waker);
    let mut fut = std::pin::pin!(fut);
    match fut.as_mut().poll(&mut cx) {
        Poll::Ready(val) => val,
        Poll::Pending => panic!("unexpected Pending in synchronous test future"),
    }
}

#[test]
fn review_moderation_flags_unsafe_language_and_passes_clean_feedback() {
    let clean = moderate_review_text("Fresh Meal", "Crispy texture and delivered hot!");
    assert_eq!(clean, ModerationOutcome::Approved);

    let nsfw = moderate_review_text("Bad", "explicit nsfw porn spam");
    assert!(matches!(nsfw, ModerationOutcome::FlaggedNsfw { .. }));
}

#[test]
fn image_magic_byte_validation_blocks_spoofed_payloads() {
    let png = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 1, 2];
    let jpg = [0xFF, 0xD8, 0xFF, 0xE0, 0, 1];
    let fake_svg = b"<svg onload=alert(1)></svg>";

    assert_eq!(validate_image_bytes(&png).unwrap().extension, "png");
    assert_eq!(validate_image_bytes(&jpg).unwrap().extension, "jpg");
    assert!(validate_image_bytes(fake_svg).is_err());
    assert!(validate_image_bytes(&[]).is_err());
}

fn sample_email_config() -> EmailConfig {
    EmailConfig {
        from: "Kitchen <no-reply@example.com>".into(),
        resend_api_key: None,
        brevo_api_key: None,
        smtp_host: None,
        smtp_port: 465,
        smtp_username: None,
        smtp_password: None,
        smtp_use_tls: true,
    }
}

#[test]
fn minijinja_mail_queue_renders_html_and_invoice() {
    block_on_ready(async {
        let renderer = TemplateRenderer::new().unwrap();
        let queue = MailQueue::new_capture(sample_email_config(), renderer);

        queue
            .enqueue(EmailJob {
                to_email: "customer@example.com".into(),
                kind: EmailKind::OrderInvoice(Box::new(OrderInvoiceData {
                    customer_name: "Customer".into(),
                    order_number: "KTC-1001".into(),
                    delivered_at: "2026-12-12 10:00 UTC".into(),
                    delivery_address: "100 Main St".into(),
                    payment_method: "online".into(),
                    payment_status: "paid".into(),
                    items: vec![InvoiceLineItem {
                        item_name: "Peri-Peri Bowl".into(),
                        variant_name: "Regular".into(),
                        addons_text: "Extra Avocado".into(),
                        quantity: 1,
                        line_total_formatted: "₹299.00".into(),
                    }],
                    subtotal_formatted: "₹299.00".into(),
                    discount_formatted: None,
                    packaging_formatted: "₹20.00".into(),
                    delivery_formatted: "₹35.00".into(),
                    tax_formatted: "₹14.95".into(),
                    total_formatted: "₹368.95".into(),
                    tracking_url: "https://shop.example.com/orders/1".into(),
                })),
            })
            .await
            .unwrap();

        let captured = queue.take_captured();
        assert_eq!(captured.len(), 1);
        assert!(captured[0].subject.contains("KTC-1001"));
        assert!(captured[0].html_body.contains("Peri-Peri Bowl"));
        assert!(captured[0].text_body.contains("₹368.95"));
    });
}
