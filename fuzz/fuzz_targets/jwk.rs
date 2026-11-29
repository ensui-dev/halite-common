//! Key sets come from the provider's jwks_uri: reading a JWK must never panic, and an
//! accepted key is always a 65-byte uncompressed P-256 point.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(data) else { return };
    let keys = value.get("keys").and_then(|k| k.as_array()).cloned().unwrap_or_else(|| vec![value]);
    for k in &keys {
        if let Some((_, point)) = halite_oidc::jose::p256_jwk(k) {
            assert_eq!((point.len(), point[0]), (65, 4));
        }
    }
});
