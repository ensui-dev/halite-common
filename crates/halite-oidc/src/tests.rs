//! The client against a fake provider: discovery, keys and token answers in memory, ID
//! tokens signed with test keys.

use std::sync::Mutex;

use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use serde_json::{Value, json};

use super::*;
use crate::http::Answer;

const ISSUER: &str = "https://id.example.net";
const CLIENT: &str = "halite-deploy";

struct Key {
    kid: String,
    pair: EcdsaKeyPair,
}

impl Key {
    fn new(kid: &str) -> Self {
        let rng = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap();
        Self {
            kid: kid.into(),
            pair: EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &rng).unwrap(),
        }
    }
    fn jwk(&self) -> Value {
        let p = self.pair.public_key().as_ref();
        json!({ "kty": "EC", "crv": "P-256", "use": "sig", "alg": "ES256", "kid": self.kid, "x": b64url(&p[1..33]), "y": b64url(&p[33..]) })
    }
    fn sign(&self, header: &Value, claims: &Value) -> String {
        let input =
            format!("{}.{}", b64url(header.to_string().as_bytes()), b64url(claims.to_string().as_bytes()));
        let sig = self.pair.sign(&SystemRandom::new(), input.as_bytes()).unwrap();
        format!("{input}.{}", b64url(sig.as_ref()))
    }
    fn token(&self, claims: &Value) -> String {
        self.sign(&json!({ "alg": "ES256", "typ": "JWT", "kid": self.kid }), claims)
    }
}

#[derive(Default)]
struct Fake {
    discovery: Mutex<Value>,
    jwks: Mutex<Value>,
    token: Mutex<(u16, Value)>,
    posts: Mutex<Vec<(String, Option<String>, String)>>,
    jwks_fetches: Mutex<u32>,
}

// The fake answers at once, so its async functions never wait.
#[allow(clippy::unused_async_trait_impl)]
impl Http for Fake {
    async fn get(&self, url: &str) -> Result<Answer, String> {
        let body = match url {
            "https://id.example.net/.well-known/openid-configuration" => {
                self.discovery.lock().unwrap().clone()
            }
            "https://id.example.net/jwks" => {
                *self.jwks_fetches.lock().unwrap() += 1;
                self.jwks.lock().unwrap().clone()
            }
            _ => return Ok(Answer { status: 404, body: bytes::Bytes::new() }),
        };
        Ok(Answer { status: 200, body: body.to_string().into() })
    }
    async fn post_form(
        &self,
        url: &str,
        authorization: Option<&str>,
        body: String,
    ) -> Result<Answer, String> {
        self.posts.lock().unwrap().push((url.into(), authorization.map(str::to_owned), body));
        let (status, json) = self.token.lock().unwrap().clone();
        Ok(Answer { status, body: json.to_string().into() })
    }
}

fn discovery() -> Value {
    json!({
        "issuer": ISSUER,
        "authorization_endpoint": "https://id.example.net/authorize",
        "token_endpoint": "https://id.example.net/token",
        "userinfo_endpoint": "https://id.example.net/userinfo",
        "end_session_endpoint": "https://id.example.net/logout",
        "jwks_uri": "https://id.example.net/jwks",
        "id_token_signing_alg_values_supported": ["ES256"],
    })
}

fn config() -> Config {
    Config {
        issuer: ISSUER.into(),
        client_id: CLIENT.into(),
        client_secret: "hcs_s3cret/+".into(),
        redirect_uri: "https://ci.example.net/auth/callback".into(),
        scopes: vec!["profile".into(), "email".into()],
    }
}

fn client(key: &Key) -> Client<Fake> {
    let fake = Fake::default();
    *fake.discovery.lock().unwrap() = discovery();
    *fake.jwks.lock().unwrap() = json!({ "keys": [key.jwk()] });
    Client::with_http(config(), fake).unwrap()
}

fn claims(nonce: &str) -> Value {
    let now = now();
    json!({
        "iss": ISSUER, "aud": CLIENT, "sub": "42", "iat": now, "exp": now + 600, "auth_time": now - 5,
        "nonce": nonce, "preferred_username": "mario-f", "name": "Mario F", "email": "m@example.net",
        "email_verified": true, "roles": ["deployer"], "amr": ["pwd", "otp", "mfa"],
    })
}

fn query(url: &str, key: &str) -> Option<String> {
    url.split_once('?')?.1.split('&').find_map(|kv| kv.strip_prefix(&format!("{key}="))).map(str::to_owned)
}

fn answer(c: &Client<Fake>, token: &str) {
    *c.http.token.lock().unwrap() =
        (200, json!({ "id_token": token, "access_token": "hat_x", "token_type": "Bearer" }));
}

#[tokio::test]
async fn a_sign_in_round_trip_gives_a_verified_identity() {
    let key = Key::new("k1");
    let c = client(&key);
    let (url, pending) = c.begin().await.unwrap();
    assert!(
        url.starts_with("https://id.example.net/authorize?response_type=code&client_id=halite-deploy&"),
        "{url}"
    );
    assert_eq!(
        query(&url, "redirect_uri").as_deref(),
        Some("https%3A%2F%2Fci.example.net%2Fauth%2Fcallback")
    );
    assert_eq!(query(&url, "scope").as_deref(), Some("openid%20profile%20email"));
    assert_eq!(query(&url, "code_challenge_method").as_deref(), Some("S256"));
    let challenge = b64url(digest(&SHA256, pending.verifier.as_bytes()).as_ref());
    assert_eq!(query(&url, "code_challenge"), Some(challenge));
    assert_eq!(
        (query(&url, "state"), query(&url, "nonce")),
        (Some(pending.state.clone()), Some(pending.nonce.clone()))
    );

    answer(&c, &key.token(&claims(&pending.nonce)));
    let who = c.finish(&pending, &pending.state, "hac_code/1").await.unwrap();
    assert_eq!(
        (who.subject.as_str(), who.login.as_deref(), who.email_verified),
        ("42", Some("mario-f"), true)
    );
    assert_eq!(who.roles, vec!["deployer".to_owned()]);
    assert!(who.used_second_factor());
    let posts = c.http.posts.lock().unwrap();
    let (url, auth, body) = &posts[0];
    assert_eq!(url, "https://id.example.net/token");
    // RFC 6749 §2.3.1: "hcs_s3cret/+" is form-encoded before Basic encoding.
    assert_eq!(
        auth.as_deref(),
        Some(format!("Basic {}", base64_standard(b"halite-deploy:hcs_s3cret%2F%2B")).as_str())
    );
    assert!(
        body.contains("code=hac_code%2F1") && body.contains(&format!("code_verifier={}", pending.verifier)),
        "{body}"
    );
    assert!(!format!("{pending:?}").contains(&pending.verifier), "Debug doesn't show the secrets");
}

#[tokio::test]
async fn the_answer_must_belong_to_this_sign_in_and_be_recent() {
    let key = Key::new("k1");
    let c = client(&key);
    let (_, pending) = c.begin().await.unwrap();
    answer(&c, &key.token(&claims(&pending.nonce)));
    assert_eq!(c.finish(&pending, "someone-elses-state", "code").await, Err(Error::State));
    let old = Pending { started_at: now() - 11 * 60, ..pending.clone() };
    assert_eq!(c.finish(&old, &old.state, "code").await, Err(Error::Expired));
    *c.http.token.lock().unwrap() =
        (400, json!({ "error": "invalid_grant", "error_description": "code used" }));
    let refused = c.finish(&pending, &pending.state, "code").await.unwrap_err();
    assert_eq!(
        refused,
        Error::Token { error: "invalid_grant".into(), description: Some("code used".into()) }
    );
    assert!(refused.to_string().contains("invalid_grant (code used)"));
}

#[tokio::test]
async fn bad_id_tokens_are_refused() {
    let key = Key::new("k1");
    let c = client(&key);
    let (_, p) = c.begin().await.unwrap();
    let check = |token: String| {
        answer(&c, &token);
        c.finish(&p, &p.state, "code")
    };
    let with = |k: &str, v: Value| {
        let mut cl = claims(&p.nonce);
        cl[k] = v;
        cl
    };
    let now = now();
    for (token, why) in [
        (key.token(&with("iss", json!("https://evil.example"))), "issued by someone else"),
        (key.token(&with("aud", json!("forgejo"))), "meant for another app"),
        (key.token(&with("aud", json!([CLIENT, "forgejo"]))), "meant for another app"),
        (key.token(&with("exp", json!(now - 120))), "expired"),
        (key.token(&with("iat", json!(now + 600))), "issued in the future"),
        (key.token(&with("nonce", json!("other"))), "the nonce doesn't match"),
        (key.token(&with("sub", json!(""))), "no subject"),
        (Key::new("k1").token(&claims(&p.nonce)), "the signature doesn't verify"),
        (key.sign(&json!({ "alg": "none", "kid": "k1" }), &claims(&p.nonce)), "not signed with ES256"),
        (key.sign(&json!({ "alg": "ES256" }), &claims(&p.nonce)), "no key ID"),
        ("not.a.token".to_owned(), "malformed"),
    ] {
        assert_eq!(check(token).await, Err(Error::IdToken(why)), "{why}");
    }
    let mut both = with("aud", json!([CLIENT, "forgejo"]));
    both["azp"] = json!(CLIENT);
    assert!(check(key.token(&both)).await.is_ok(), "several audiences with azp = us");
    let mut tampered = key.token(&claims(&p.nonce));
    tampered.insert_str(tampered.find('.').unwrap() + 1, "e30");
    assert!(check(tampered).await.is_err());
}

#[tokio::test]
async fn rotated_keys_are_fetched_once_for_an_unknown_key_id() {
    let old = Key::new("k1");
    let c = client(&old);
    let (_, p) = c.begin().await.unwrap();
    assert_eq!(*c.http.jwks_fetches.lock().unwrap(), 1);
    let new = Key::new("k2");
    *c.http.jwks.lock().unwrap() = json!({ "keys": [old.jwk(), new.jwk()] });
    answer(&c, &new.token(&claims(&p.nonce)));
    assert!(c.finish(&p, &p.state, "code").await.is_ok(), "the new key is fetched");
    assert_eq!(*c.http.jwks_fetches.lock().unwrap(), 2);
    let stranger = Key::new("k3");
    answer(&c, &stranger.token(&claims(&p.nonce)));
    assert_eq!(c.finish(&p, &p.state, "code").await, Err(Error::IdToken("signed with an unknown key")));
    assert_eq!(*c.http.jwks_fetches.lock().unwrap(), 2, "no second refetch within 30 s");
}

#[tokio::test]
async fn discovery_must_name_the_issuer_and_use_https() {
    let key = Key::new("k1");
    let c = client(&key);
    c.http.discovery.lock().unwrap()["issuer"] = json!("https://evil.example");
    assert!(matches!(c.begin().await, Err(Error::Provider(m)) if m.contains("discovery names issuer")));
    let c = client(&key);
    c.http.discovery.lock().unwrap()["token_endpoint"] = json!("http://id.example.net/token");
    assert!(matches!(c.begin().await, Err(Error::Provider(m)) if m.contains("token_endpoint")));
    let c = client(&key);
    c.http.discovery.lock().unwrap()["id_token_signing_alg_values_supported"] = json!(["RS256"]);
    assert!(matches!(c.begin().await, Err(Error::Provider(_))));
    let c = client(&key);
    *c.http.jwks.lock().unwrap() = json!({ "keys": [{ "kty": "RSA", "kid": "r", "n": "x", "e": "AQAB" }] });
    assert!(matches!(c.begin().await, Err(Error::Provider(m)) if m.contains("no P-256")));
}

#[tokio::test]
async fn settings_are_checked_and_logout_urls_built() {
    for (issuer, redirect) in [
        ("http://id.example.net", "https://ci.example.net/cb"),
        ("https://id.example.net/", "https://ci.example.net/cb"),
        ("https://id.example.net", "http://ci.example.net/cb"),
        ("http://localhostevil.example", "https://ci.example.net/cb"),
    ] {
        let cfg = Config { issuer: issuer.into(), redirect_uri: redirect.into(), ..config() };
        assert!(
            matches!(Client::with_http(cfg, Fake::default()), Err(Error::Config(_))),
            "{issuer} {redirect}"
        );
    }
    let local = Config {
        issuer: "http://localhost:8081".into(),
        redirect_uri: "http://127.0.0.1:8080/cb".into(),
        ..config()
    };
    assert!(Client::with_http(local, Fake::default()).is_ok(), "localhost for testing");
    assert!(matches!(
        Client::with_http(Config { client_secret: String::new(), ..config() }, Fake::default()),
        Err(Error::Config(_))
    ));

    let c = client(&Key::new("k1"));
    let url = c.logout_url("eyJ.a.b", "https://ci.example.net/").await.unwrap().unwrap();
    assert_eq!(
        url,
        "https://id.example.net/logout?id_token_hint=eyJ.a.b&post_logout_redirect_uri=https%3A%2F%2Fci.example.net%2F&client_id=halite-deploy"
    );
}

// ---------- access tokens for an API (RFC 9068) ----------

const API: &str = "https://ci.example.net";

fn access_claims() -> Value {
    let now = now();
    json!({
        "iss": ISSUER, "aud": API, "sub": "42", "client_id": "halite-app", "iat": now, "exp": now + 600,
        "jti": "abc", "scope": "openid profile", "preferred_username": "mario-f", "roles": ["deployer"],
        "amr": ["pwd", "otp", "mfa"], "auth_time": now - 30,
    })
}

fn access_token(key: &Key, claims: &Value) -> String {
    key.sign(&json!({ "alg": "ES256", "typ": "at+jwt", "kid": key.kid }), claims)
}

#[tokio::test]
async fn an_api_accepts_its_access_tokens() {
    let key = Key::new("k1");
    let c = client(&key);
    let at = c.verify_access_token(&access_token(&key, &access_claims()), API).await.unwrap();
    assert_eq!(
        (at.subject.as_str(), at.login.as_deref(), at.client_id.as_str(), at.jti.as_str()),
        ("42", Some("mario-f"), "halite-app", "abc")
    );
    assert_eq!(at.roles, vec!["deployer".to_owned()]);
    assert!(at.used_second_factor());
    assert!(at.auth_time.is_some_and(|t| t + 30 >= now() - 1));
    let mut listed = access_claims();
    listed["aud"] = json!(["https://other.example.net", API]);
    assert!(c.verify_access_token(&access_token(&key, &listed), API).await.is_ok(), "aud as a list");
}

#[tokio::test]
async fn bad_access_tokens_are_refused() {
    let key = Key::new("k1");
    let c = client(&key);
    let refused = |r: Result<AccessToken, Error>| match r {
        Err(Error::AccessToken(why)) => why,
        other => panic!("expected a refusal, got {other:?}"),
    };
    let with = |k: &str, v: Value| {
        let mut claims = access_claims();
        claims[k] = v;
        claims
    };
    let id_token = key.token(&access_claims());
    assert!(refused(c.verify_access_token(&id_token, API).await).contains("typ"), "an ID token");
    for (claims, why) in [
        (with("aud", json!("https://other.example.net")), "another API"),
        (with("iss", json!("https://evil.example")), "someone else"),
        (with("exp", json!(now() - 3600)), "expired"),
        (with("iat", json!(now() + 3600)), "future"),
        (with("sub", json!("")), "subject"),
        (with("jti", Value::Null), "jti"),
        (with("client_id", Value::Null), "client_id"),
    ] {
        assert!(
            refused(c.verify_access_token(&access_token(&key, &claims), API).await).contains(why),
            "{why}"
        );
    }
    let other = Key::new("k1");
    assert!(
        refused(c.verify_access_token(&access_token(&other, &access_claims()), API).await)
            .contains("signature"),
        "same kid, other key"
    );
    let mut tampered = access_token(&key, &access_claims());
    tampered.insert(tampered.rfind('.').unwrap() - 1, 'A');
    assert!(c.verify_access_token(&tampered, API).await.is_err());
    assert!(c.verify_access_token("not-a-jwt", API).await.is_err());
    let far = with("exp", json!(u64::MAX));
    assert!(c.verify_access_token(&access_token(&key, &far), API).await.is_ok(), "no overflow on a huge exp");
    let unknown = Key::new("k2");
    assert!(
        refused(c.verify_access_token(&access_token(&unknown, &access_claims()), API).await)
            .contains("unknown key")
    );
}

#[tokio::test]
async fn a_rotated_key_is_fetched_for_access_tokens_too() {
    let (old, new) = (Key::new("k1"), Key::new("k2"));
    let c = client(&old);
    assert!(c.verify_access_token(&access_token(&old, &access_claims()), API).await.is_ok());
    *c.http.jwks.lock().unwrap() = json!({ "keys": [old.jwk(), new.jwk()] });
    assert!(c.verify_access_token(&access_token(&new, &access_claims()), API).await.is_ok());
}
