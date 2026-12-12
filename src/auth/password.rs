use crate::error::{AppError, AppResult};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::RngCore;
use subtle::ConstantTimeEq;

const PBKDF2_ITERATIONS: u32 = 100_000;
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
const DERIVED_KEY_BYTES: usize = 32;
const DUMMY_PASSWORD_HASH: &str =
    "$pbkdf2-sha256$100000$MDEyMzQ1Njc4OWFiY2RlZg$4mS7lK8K9N1oW1wJ6m6rA8lU5G0pH6vV1qH3iD8J2yU";

pub async fn hash_password(password: &str) -> AppResult<String> {
    if password.len() < 8 {
        return Err(AppError::BadRequest(
            "Password must be at least 8 characters long".into(),
        ));
    }
    if password.len() > 128 {
        return Err(AppError::BadRequest(
            "Password must not exceed 128 characters".into(),
        ));
    }
    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    let derived = derive_pbkdf2_sha256(password.as_bytes(), &salt, PBKDF2_ITERATIONS).await?;
    Ok(format!(
        "$pbkdf2-sha256${}${}${}",
        PBKDF2_ITERATIONS,
        URL_SAFE_NO_PAD.encode(salt),
        URL_SAFE_NO_PAD.encode(derived)
    ))
}

pub async fn verify_password(password: &str, stored: &str) -> bool {
    let parts: Vec<&str> = stored.split('$').collect();
    // ["", "pbkdf2-sha256", "<iters>", "<salt_b64>", "<hash_b64>"]
    if parts.len() != 5 || parts[1] != "pbkdf2-sha256" {
        return false;
    }
    let Ok(iters) = parts[2].parse::<u32>() else {
        return false;
    };
    if !(10_000..=1_000_000).contains(&iters) {
        return false;
    }
    let Ok(salt) = URL_SAFE_NO_PAD.decode(parts[3]) else {
        return false;
    };
    let Ok(expected) = URL_SAFE_NO_PAD.decode(parts[4]) else {
        return false;
    };
    let Ok(actual) = derive_pbkdf2_sha256(password.as_bytes(), &salt, iters).await else {
        return false;
    };
    actual.len() == expected.len() && bool::from(actual.ct_eq(&expected))
}

/// Runs PBKDF2 verification against a constant dummy hash on unknown emails
/// so login latency cannot leak account existence.
pub async fn dummy_verify(password: &str) {
    let _ = verify_password(password, DUMMY_PASSWORD_HASH).await;
}

#[cfg(target_arch = "wasm32")]
async fn derive_pbkdf2_sha256(password: &[u8], salt: &[u8], iterations: u32) -> AppResult<Vec<u8>> {
    use js_sys::{Array, ArrayBuffer, Object, Reflect, Uint8Array};
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Pbkdf2Params, WorkerGlobalScope};

    let global = js_sys::global();
    let crypto = if let Ok(scope) = global.clone().dyn_into::<WorkerGlobalScope>() {
        scope
            .crypto()
            .map_err(|e| AppError::Internal(format!("crypto unavailable: {:?}", e)))?
    } else {
        let val = Reflect::get(&global, &JsValue::from_str("crypto"))
            .map_err(|e| AppError::Internal(format!("global crypto lookup failed: {:?}", e)))?;
        val.dyn_into::<web_sys::Crypto>()
            .map_err(|_| AppError::Internal("Web Crypto object missing".into()))?
    };
    let subtle = crypto.subtle();

    let pw_arr = Uint8Array::from(password);
    let usages = Array::of1(&JsValue::from_str("deriveBits"));
    let alg = Object::new();
    Reflect::set(
        &alg,
        &JsValue::from_str("name"),
        &JsValue::from_str("PBKDF2"),
    )
    .map_err(|e| AppError::Internal(format!("pbkdf2 alg set: {:?}", e)))?;

    let key_promise = subtle
        .import_key_with_object("raw", &pw_arr.buffer(), &alg, false, &usages)
        .map_err(|e| AppError::Internal(format!("importKey failed: {:?}", e)))?;
    let base_key: web_sys::CryptoKey = JsFuture::from(key_promise)
        .await
        .map_err(|e| AppError::Internal(format!("importKey await failed: {:?}", e)))?
        .unchecked_into();

    let salt_arr = Uint8Array::from(salt);
    let params = Pbkdf2Params::new(
        "PBKDF2",
        &JsValue::from_str("SHA-256"),
        iterations,
        &salt_arr.buffer(),
    );

    let bits_promise = subtle
        .derive_bits_with_object(&params, &base_key, (DERIVED_KEY_BYTES * 8) as u32)
        .map_err(|e| AppError::Internal(format!("deriveBits failed: {:?}", e)))?;
    let buf: ArrayBuffer = JsFuture::from(bits_promise)
        .await
        .map_err(|e| AppError::Internal(format!("deriveBits await failed: {:?}", e)))?
        .unchecked_into();
    Ok(Uint8Array::new(&buf).to_vec())
}

#[cfg(not(target_arch = "wasm32"))]
async fn derive_pbkdf2_sha256(password: &[u8], salt: &[u8], iterations: u32) -> AppResult<Vec<u8>> {
    use hmac::{Hmac, Mac};
    use sha2::Sha256;

    type HmacSha256 = Hmac<Sha256>;
    // Single 32-byte block (DKLen = 32 = HashLen)
    let mut mac =
        HmacSha256::new_from_slice(password).map_err(|e| AppError::Internal(e.to_string()))?;
    mac.update(salt);
    mac.update(&1u32.to_be_bytes());
    let mut u = mac.finalize().into_bytes();
    let mut out = u;
    for _ in 1..iterations {
        let mut next =
            HmacSha256::new_from_slice(password).map_err(|e| AppError::Internal(e.to_string()))?;
        next.update(&u);
        u = next.finalize().into_bytes();
        for (o, b) in out.iter_mut().zip(u.iter()) {
            *o ^= *b;
        }
    }
    Ok(out.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

    fn noop_block_on<F: std::future::Future>(fut: F) -> F::Output {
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
    fn pbkdf2_roundtrip_and_rejects_mismatch() {
        noop_block_on(async {
            let hashed = hash_password("StrongPass123!").await.unwrap();
            assert!(hashed.starts_with("$pbkdf2-sha256$100000$"));
            assert!(verify_password("StrongPass123!", &hashed).await);
            assert!(!verify_password("WrongPass123!", &hashed).await);
        });
    }
}
