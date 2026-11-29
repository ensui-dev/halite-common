//! ID tokens come from the provider's token endpoint: parsing a compact JWS, reading its
//! header and verifying it must never panic, and base64url decoding must be canonical.
#![no_main]
use halite_oidc::jose::{Jws, b64url, b64url_decode};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else { return };
    if let Some(bytes) = b64url_decode(text) {
        assert_eq!(b64url(&bytes), text, "one spelling per value");
    }
    if let Some(jws) = Jws::parse(text) {
        let _ = (jws.alg(), jws.kid());
        let point = [&[4u8][..], &[1u8; 64]].concat();
        let _ = jws.verify_es256(&point);
    }
});
