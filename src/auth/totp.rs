use crate::error::{AppError, AppResult};
use qrcode::{render::svg, QrCode};
use rand::{distributions::Alphanumeric, Rng};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use totp_rs::{Algorithm, Secret, TOTP};

pub fn generate_totp_secret_base32() -> String {
    Secret::generate_secret().to_encoded().to_string()
}

fn current_unix_secs() -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        (js_sys::Date::now() / 1000.0).max(0.0) as u64
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }
}

fn build_totp(secret_base32: &str, email: &str) -> AppResult<TOTP> {
    let secret = Secret::Encoded(secret_base32.to_string())
        .to_bytes()
        .map_err(|e| AppError::Internal(format!("invalid totp secret: {}", e)))?;
    TOTP::new(
        Algorithm::SHA1,
        6,
        1,
        30,
        secret,
        Some("PrepOS Kitchen".to_string()),
        email.to_string(),
    )
    .map_err(|e| AppError::Internal(format!("totp init failed: {}", e)))
}

pub fn build_otpauth_and_svg(secret_base32: &str, email: &str) -> AppResult<(String, String)> {
    let totp = build_totp(secret_base32, email)?;
    let uri = totp.get_url();
    let code = QrCode::new(uri.as_bytes())
        .map_err(|e| AppError::Internal(format!("qr encode failed: {}", e)))?;
    let svg_markup = code
        .render()
        .min_dimensions(200, 200)
        .dark_color(svg::Color("#171412"))
        .light_color(svg::Color("#FFFFFF"))
        .build();
    Ok((uri, svg_markup))
}

pub fn verify_totp_code(secret_base32: &str, email: &str, code: &str) -> AppResult<bool> {
    let clean: String = code.chars().filter(|c| c.is_ascii_digit()).collect();
    if clean.len() != 6 {
        return Ok(false);
    }
    let totp = build_totp(secret_base32, email)?;
    Ok(totp.check(&clean, current_unix_secs()))
}

pub fn current_totp_step() -> u64 {
    current_unix_secs() / 30
}

pub fn generate_backup_codes(count: usize) -> (Vec<String>, Vec<String>) {
    let mut plain = Vec::with_capacity(count);
    let mut hashed = Vec::with_capacity(count);
    let mut rng = rand::thread_rng();
    for _ in 0..count {
        let part1: String = (&mut rng)
            .sample_iter(&Alphanumeric)
            .take(4)
            .map(char::from)
            .collect::<String>()
            .to_uppercase();
        let part2: String = (&mut rng)
            .sample_iter(&Alphanumeric)
            .take(4)
            .map(char::from)
            .collect::<String>()
            .to_uppercase();
        let code = format!("{}-{}", part1, part2);
        hashed.push(hash_backup_code(&code));
        plain.push(code);
    }
    (plain, hashed)
}

pub fn hash_backup_code(raw: &str) -> String {
    let normalized = raw.trim().to_uppercase().replace(['-', ' '], "");
    let mut hasher = Sha256::new();
    hasher.update(normalized.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn consume_backup_code(hashed_list: &mut Vec<String>, candidate: &str) -> bool {
    let candidate_hash = hash_backup_code(candidate);
    if let Some(pos) = hashed_list.iter().position(|h| {
        h.len() == candidate_hash.len() && bool::from(h.as_bytes().ct_eq(candidate_hash.as_bytes()))
    }) {
        hashed_list.remove(pos);
        return true;
    }
    false
}
