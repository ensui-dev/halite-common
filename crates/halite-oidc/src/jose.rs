//! The verifying side of JOSE that a relying party needs: canonical base64url, ES256
//! compact JWS verification, and P-256 JSON Web Keys. Everything here reads untrusted
//! input, so every step refuses rather than guesses.

use ring::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};
use serde_json::Value;

const B64URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64url without padding (RFC 4648 §5).
#[must_use]
pub fn b64url(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], chunk.get(1).copied().unwrap_or(0), chunk.get(2).copied().unwrap_or(0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..=chunk.len() {
            out.push(char::from(B64URL[((n >> (18 - 6 * i)) & 63) as usize]));
        }
    }
    out
}

/// Decodes canonical base64url without padding; `None` for anything else (padding, other
/// alphabets, non-zero leftover bits, a lone final symbol).
#[must_use]
pub fn b64url_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut buf, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = u32::try_from(B64URL.iter().position(|&x| x == c)?).ok()?;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((buf >> bits) & 0xff).ok()?);
        }
    }
    if bits >= 6 || buf & ((1 << bits) - 1) != 0 {
        return None;
    }
    Some(out)
}

/// A compact JWS split and decoded, not yet verified.
#[derive(Debug, Clone)]
pub struct Jws<'a> {
    /// The decoded header.
    pub header: Value,
    /// `header.payload`, the signed bytes.
    signing_input: &'a str,
    /// The decoded payload.
    payload: Vec<u8>,
    /// The decoded signature.
    signature: Vec<u8>,
}

impl<'a> Jws<'a> {
    /// Splits a compact JWS (exactly three parts) and decodes its parts.
    #[must_use]
    pub fn parse(token: &'a str) -> Option<Self> {
        let mut parts = token.split('.');
        let (h, p, s) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() {
            return None;
        }
        let header: Value = serde_json::from_slice(&b64url_decode(h)?).ok()?;
        if !header.is_object() {
            return None;
        }
        Some(Self {
            header,
            signing_input: &token[..h.len() + 1 + p.len()],
            payload: b64url_decode(p)?,
            signature: b64url_decode(s)?,
        })
    }

    /// The header's `alg`.
    #[must_use]
    pub fn alg(&self) -> Option<&str> {
        self.header.get("alg")?.as_str()
    }

    /// The header's `kid`.
    #[must_use]
    pub fn kid(&self) -> Option<&str> {
        self.header.get("kid")?.as_str()
    }

    /// The payload as JSON if the ES256 signature verifies with this uncompressed P-256
    /// point (and the header says ES256); `None` otherwise.
    #[must_use]
    pub fn verify_es256(&self, point: &[u8]) -> Option<Value> {
        if self.alg()? != "ES256" {
            return None;
        }
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, point)
            .verify(self.signing_input.as_bytes(), &self.signature)
            .ok()?;
        let claims: Value = serde_json::from_slice(&self.payload).ok()?;
        claims.is_object().then_some(claims)
    }
}

/// The uncompressed point (65 bytes) of a P-256 signing key in a JWK, with its `kid`.
/// Other key types, curves, or keys not meant for signatures give `None`.
#[must_use]
pub fn p256_jwk(jwk: &Value) -> Option<(String, Vec<u8>)> {
    if jwk.get("kty")?.as_str()? != "EC" || jwk.get("crv")?.as_str()? != "P-256" {
        return None;
    }
    if jwk.get("use").and_then(Value::as_str).is_some_and(|u| u != "sig") {
        return None;
    }
    if jwk.get("alg").and_then(Value::as_str).is_some_and(|a| a != "ES256") {
        return None;
    }
    let x = b64url_decode(jwk.get("x")?.as_str()?)?;
    let y = b64url_decode(jwk.get("y")?.as_str()?)?;
    if x.len() != 32 || y.len() != 32 {
        return None;
    }
    let kid = jwk.get("kid")?.as_str()?.to_owned();
    Some((kid, [&[4u8][..], &x, &y].concat()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64url_is_canonical() {
        for bytes in [&b""[..], b"f", b"fo", b"foo", b"foob", &[0xff, 0xfe, 0x00]] {
            assert_eq!(b64url_decode(&b64url(bytes)).as_deref(), Some(bytes));
        }
        assert_eq!(b64url_decode("Zg=="), None, "padding");
        assert_eq!(b64url_decode("Zh"), None, "non-zero leftover bits");
        assert_eq!(b64url_decode("Z"), None, "a lone symbol");
        assert_eq!(b64url_decode("Zm+v"), None, "the standard alphabet");
    }

    #[test]
    fn jws_parts_must_be_exactly_three_and_decodable() {
        assert!(Jws::parse("a.b").is_none());
        assert!(Jws::parse("a.b.c.d").is_none());
        let h = b64url(br#"{"alg":"ES256","kid":"k1"}"#);
        let token = format!("{h}.{}.", b64url(b"{}"));
        let j = Jws::parse(&token).unwrap();
        assert_eq!((j.alg(), j.kid()), (Some("ES256"), Some("k1")));
        assert!(Jws::parse(&format!("{}.e30.", b64url(b"[1]"))).is_none(), "the header must be an object");
    }

    #[test]
    fn only_p256_signing_keys_are_taken() {
        let x = b64url(&[1; 32]);
        let good = serde_json::json!({ "kty": "EC", "crv": "P-256", "x": x, "y": x, "kid": "k", "use": "sig", "alg": "ES256" });
        assert_eq!(p256_jwk(&good).unwrap().1.len(), 65);
        for (k, v) in [("crv", "P-384"), ("kty", "RSA"), ("use", "enc"), ("alg", "RS256")] {
            let mut bad = good.clone();
            bad[k] = serde_json::json!(v);
            assert!(p256_jwk(&bad).is_none(), "{k}={v}");
        }
        let mut short = good.clone();
        short["x"] = serde_json::json!(b64url(&[1; 31]));
        assert!(p256_jwk(&short).is_none());
    }
}
