//! An OpenID Connect client (relying party) for Halite apps signing in through Halite ID:
//! the authorization code flow with PKCE (S256), `state` and `nonce`, a confidential client
//! authenticating with HTTP Basic, and ID tokens signed with ES256.
//!
//! ```text
//! let (url, pending) = client.begin().await?;      // keep `pending` (sealed cookie), redirect to `url`
//! // … the provider redirects back with ?code=…&state=…
//! let who = client.finish(&pending, &state, &code).await?;   // verified identity
//! ```
//!
//! An API (resource server) also checks the JWT access tokens Halite ID issues for it
//! (RFC 9068) with [`Client::verify_access_token`], offline against the same cached keys.
//!
//! Every answer from the provider is treated as untrusted: discovery must name exactly the
//! configured issuer, endpoints must be HTTPS (plain HTTP only on localhost), and the ID
//! token must carry a valid ES256 signature from a published key, our client ID as
//! audience, the issuer, an unexpired time and our nonce.

pub mod http;
pub mod jose;

use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ring::digest::{SHA256, digest};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use crate::http::{Http, HyperHttp};
use crate::jose::{Jws, b64url, p256_jwk};

/// How long a sign-in may take between `begin` and `finish`.
pub const PENDING_LIFETIME: Duration = Duration::from_mins(10);
/// Clock difference tolerated when checking `exp` and `iat`.
pub const LEEWAY: u64 = 60;
/// How long discovery and keys are cached (an unknown key ID refetches the keys sooner).
pub const CACHE_FOR: Duration = Duration::from_hours(1);
/// The least time between two key refetches caused by unknown key IDs.
pub const REFETCH_AFTER: Duration = Duration::from_secs(30);

/// What the client needs to know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// The provider's issuer URL, e.g. `https://halite-id.ensui.dev` (no trailing slash).
    pub issuer: String,
    /// This app's client ID at the provider.
    pub client_id: String,
    /// This app's client secret.
    pub client_secret: String,
    /// Where the provider sends people back, exactly as registered.
    pub redirect_uri: String,
    /// The scopes to ask for besides `openid`.
    pub scopes: Vec<String>,
}

/// Something went wrong.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The configuration isn't usable.
    #[error("OpenID Connect settings: {0}")]
    Config(String),
    /// The provider couldn't be reached or answered badly.
    #[error("cannot reach the sign-in provider: {0}")]
    Http(String),
    /// The provider's discovery document or keys aren't acceptable.
    #[error("the sign-in provider's configuration isn't acceptable: {0}")]
    Provider(String),
    /// The token endpoint refused the code.
    #[error("the sign-in provider refused the code: {error}{}", description.as_ref().map_or_else(String::new, |d| format!(" ({d})")))]
    Token {
        /// The OAuth error code.
        error: String,
        /// Its description, if any.
        description: Option<String>,
    },
    /// The ID token isn't acceptable.
    #[error("the sign-in provider's ID token isn't acceptable: {0}")]
    IdToken(&'static str),
    /// An access token presented to this API isn't acceptable.
    #[error("the access token isn't acceptable: {0}")]
    AccessToken(&'static str),
    /// The answer doesn't belong to the sign-in we started (state mismatch).
    #[error("this sign-in answer doesn't match the sign-in that was started")]
    State,
    /// The sign-in took too long.
    #[error("the sign-in took too long; start again")]
    Expired,
}

/// A verified JWT access token for this API (RFC 9068).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessToken {
    /// The provider's stable ID for the person (`sub`).
    pub subject: String,
    /// Their login (`preferred_username`), if the app asked for the `profile` scope.
    pub login: Option<String>,
    /// The app the token was issued to (`client_id`), e.g. `halite-app`.
    pub client_id: String,
    /// Their roles in this API (`roles`; empty if the API declares none).
    pub roles: Vec<String>,
    /// How they signed in (`amr`).
    pub amr: Vec<String>,
    /// The token's unique ID (`jti`).
    pub jti: String,
    /// When it expires (Unix seconds).
    pub expires_at: u64,
    /// When the person signed in at the provider (`auth_time`, Unix seconds), so an API
    /// can ask for a recent sign-in before a sensitive change.
    pub auth_time: Option<u64>,
}

impl AccessToken {
    /// Whether the sign-in used a second factor (`amr` contains `mfa`).
    #[must_use]
    pub fn used_second_factor(&self) -> bool {
        self.amr.iter().any(|m| m == "mfa")
    }
}

/// A sign-in in progress: keep it (for example in a sealed, short-lived cookie) between
/// [`Client::begin`] and [`Client::finish`]. It holds secrets: don't log it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pending {
    /// The `state` sent to the provider.
    pub state: String,
    /// The `nonce` the ID token must carry.
    pub nonce: String,
    /// The PKCE code verifier.
    pub verifier: String,
    /// When the sign-in started (Unix seconds).
    pub started_at: u64,
}

impl std::fmt::Debug for Pending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pending").field("started_at", &self.started_at).finish_non_exhaustive()
    }
}

/// A verified identity from an ID token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// The provider's stable ID for the person (`sub`).
    pub subject: String,
    /// Their login (`preferred_username`), if the `profile` scope was granted.
    pub login: Option<String>,
    /// Their display name (`name`).
    pub name: Option<String>,
    /// Their email address, if the `email` scope was granted.
    pub email: Option<String>,
    /// Whether the provider vouches for the address. Never link accounts by an
    /// unverified address.
    pub email_verified: bool,
    /// Their roles in this app (`roles`; empty if the app declares none).
    pub roles: Vec<String>,
    /// How they signed in (`amr`, e.g. `["pwd", "otp", "mfa"]`).
    pub amr: Vec<String>,
    /// When they signed in at the provider (`auth_time`, Unix seconds).
    pub auth_time: Option<u64>,
    /// The ID token itself (for RP-initiated logout's `id_token_hint`).
    pub id_token: String,
}

impl Identity {
    /// Whether the sign-in used a second factor (`amr` contains `mfa`).
    #[must_use]
    pub fn used_second_factor(&self) -> bool {
        self.amr.iter().any(|m| m == "mfa")
    }
}

#[derive(Debug, Clone)]
struct Provider {
    authorization_endpoint: String,
    token_endpoint: String,
    end_session_endpoint: Option<String>,
    jwks_uri: String,
    keys: Vec<(String, Vec<u8>)>,
    fetched: Instant,
    /// When an unknown key ID last made us refetch the keys.
    refetched: Option<Instant>,
}

/// The client. Cheap to share behind an `Arc`; it caches the provider's discovery
/// document and keys.
pub struct Client<H: Http = HyperHttp> {
    config: Config,
    http: H,
    provider: Mutex<Option<Provider>>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Allowed URLs: `https://…`, or `http://localhost…`/`http://127.0.0.1…` for testing.
fn acceptable_url(url: &str) -> bool {
    let https = url.strip_prefix("https://").is_some_and(|r| !r.is_empty());
    let local = ["http://localhost", "http://127.0.0.1", "http://[::1]"].iter().any(|p| {
        url.strip_prefix(p).is_some_and(|r| r.is_empty() || r.starts_with(':') || r.starts_with('/'))
    });
    (https || local) && !url.contains(['#', ' ', '\n', '\r'])
}

/// Percent-encodes for a query string or form body (everything but unreserved).
#[must_use]
pub fn encode(s: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn random_token(bytes: usize) -> Result<String, Error> {
    let mut buf = vec![0u8; bytes];
    SystemRandom::new().fill(&mut buf).map_err(|_| Error::Config("no system randomness".into()))?;
    Ok(b64url(&buf))
}

fn same(a: &str, b: &str) -> bool {
    // Compare digests so the time taken doesn't depend on where the values differ.
    digest(&SHA256, a.as_bytes()).as_ref() == digest(&SHA256, b.as_bytes()).as_ref()
}

fn string_list(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map_or_else(Vec::new, |a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect())
}

impl Client<HyperHttp> {
    /// A client using HTTPS with the system's CA certificates.
    ///
    /// # Errors
    /// [`Error::Config`] for unusable settings or a missing CA store.
    pub fn new(config: Config) -> Result<Self, Error> {
        let http = HyperHttp::new().map_err(Error::Config)?;
        Self::with_http(config, http)
    }
}

impl<H: Http> Client<H> {
    /// A client using the given HTTP implementation (tests).
    ///
    /// # Errors
    /// [`Error::Config`] for unusable settings.
    pub fn with_http(config: Config, http: H) -> Result<Self, Error> {
        if !acceptable_url(&config.issuer) || config.issuer.ends_with('/') {
            return Err(Error::Config(format!(
                "issuer {:?} must be https:// (http://localhost for testing) without a trailing /",
                config.issuer
            )));
        }
        if !acceptable_url(&config.redirect_uri) {
            return Err(Error::Config(format!(
                "redirect URI {:?} must be https:// (http://localhost for testing)",
                config.redirect_uri
            )));
        }
        if config.client_id.is_empty() || config.client_secret.is_empty() {
            return Err(Error::Config("the client ID and secret are required".into()));
        }
        Ok(Self { config, http, provider: Mutex::new(None) })
    }

    /// The settings.
    #[must_use]
    pub fn config(&self) -> &Config {
        &self.config
    }

    async fn get_json(&self, url: &str) -> Result<Value, Error> {
        let a = self.http.get(url).await.map_err(Error::Http)?;
        if a.status != 200 {
            return Err(Error::Http(format!("{url} answered {}", a.status)));
        }
        serde_json::from_slice(&a.body).map_err(|_| Error::Provider(format!("{url} didn't answer with JSON")))
    }

    async fn fetch_keys(&self, jwks_uri: &str) -> Result<Vec<(String, Vec<u8>)>, Error> {
        let jwks = self.get_json(jwks_uri).await?;
        let keys: Vec<_> = jwks
            .get("keys")
            .and_then(Value::as_array)
            .map_or_else(Vec::new, |k| k.iter().filter_map(p256_jwk).collect());
        if keys.is_empty() {
            return Err(Error::Provider("the key set has no P-256 signing keys".into()));
        }
        Ok(keys)
    }

    async fn discover(&self) -> Result<Provider, Error> {
        let url = format!("{}/.well-known/openid-configuration", self.config.issuer);
        let d = self.get_json(&url).await?;
        let field = |k: &str| d.get(k).and_then(Value::as_str).map(str::to_owned);
        if field("issuer").as_deref() != Some(self.config.issuer.as_str()) {
            return Err(Error::Provider(format!(
                "discovery names issuer {:?}, not {}",
                field("issuer"),
                self.config.issuer
            )));
        }
        let endpoint = |k: &str| {
            let v = field(k).ok_or_else(|| Error::Provider(format!("discovery lacks {k}")))?;
            if acceptable_url(&v) { Ok(v) } else { Err(Error::Provider(format!("{k} {v:?} isn't https"))) }
        };
        let (authorization_endpoint, token_endpoint, jwks_uri) =
            (endpoint("authorization_endpoint")?, endpoint("token_endpoint")?, endpoint("jwks_uri")?);
        let end_session_endpoint = field("end_session_endpoint").filter(|u| acceptable_url(u));
        let algs = string_list(d.get("id_token_signing_alg_values_supported"));
        if !algs.is_empty() && !algs.iter().any(|a| a == "ES256") {
            return Err(Error::Provider("the provider doesn't sign ID tokens with ES256".into()));
        }
        let keys = self.fetch_keys(&jwks_uri).await?;
        let now = Instant::now();
        Ok(Provider {
            authorization_endpoint,
            token_endpoint,
            end_session_endpoint,
            jwks_uri,
            keys,
            fetched: now,
            refetched: None,
        })
    }

    async fn provider(&self) -> Result<Provider, Error> {
        let cached = self.provider.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        if let Some(p) = cached.filter(|p| p.fetched.elapsed() < CACHE_FOR) {
            return Ok(p);
        }
        let p = self.discover().await?;
        *self.provider.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(p.clone());
        Ok(p)
    }

    /// Starts a sign-in: the URL to send the person to, and what to keep until they come back.
    ///
    /// # Errors
    /// [`Error`] if the provider can't be reached or its configuration isn't acceptable.
    pub async fn begin(&self) -> Result<(String, Pending), Error> {
        let p = self.provider().await?;
        let pending = Pending {
            state: random_token(16)?,
            nonce: random_token(16)?,
            verifier: random_token(32)?,
            started_at: now(),
        };
        let challenge = b64url(digest(&SHA256, pending.verifier.as_bytes()).as_ref());
        let mut scope = vec!["openid".to_owned()];
        scope.extend(self.config.scopes.iter().filter(|s| *s != "openid").cloned());
        let sep = if p.authorization_endpoint.contains('?') { '&' } else { '?' };
        let url = format!(
            "{}{sep}response_type=code&client_id={}&redirect_uri={}&scope={}&state={}&nonce={}&code_challenge={challenge}&code_challenge_method=S256",
            p.authorization_endpoint,
            encode(&self.config.client_id),
            encode(&self.config.redirect_uri),
            encode(&scope.join(" ")),
            pending.state,
            pending.nonce,
        );
        Ok((url, pending))
    }

    /// Finishes a sign-in: checks the returned `state`, exchanges the `code` and verifies
    /// the ID token.
    ///
    /// # Errors
    /// [`Error::State`], [`Error::Expired`], [`Error::Token`], [`Error::IdToken`], or a
    /// provider or network error.
    pub async fn finish(&self, pending: &Pending, state: &str, code: &str) -> Result<Identity, Error> {
        if !same(state, &pending.state) {
            return Err(Error::State);
        }
        if now().saturating_sub(pending.started_at) > PENDING_LIFETIME.as_secs() {
            return Err(Error::Expired);
        }
        let p = self.provider().await?;
        let body = format!(
            "grant_type=authorization_code&code={}&redirect_uri={}&code_verifier={}",
            encode(code),
            encode(&self.config.redirect_uri),
            encode(&pending.verifier)
        );
        // RFC 6749 §2.3.1: the ID and secret are form-encoded before Basic encoding.
        let basic = format!(
            "Basic {}",
            base64_standard(
                format!("{}:{}", encode(&self.config.client_id), encode(&self.config.client_secret))
                    .as_bytes()
            )
        );
        let answer = self.http.post_form(&p.token_endpoint, Some(&basic), body).await.map_err(Error::Http)?;
        let json: Value = serde_json::from_slice(&answer.body).map_err(|_| {
            Error::Http(format!("the token endpoint answered {} without JSON", answer.status))
        })?;
        if answer.status != 200 {
            return Err(Error::Token {
                error: json.get("error").and_then(Value::as_str).unwrap_or("unknown").to_owned(),
                description: json.get("error_description").and_then(Value::as_str).map(str::to_owned),
            });
        }
        let id_token = json
            .get("id_token")
            .and_then(Value::as_str)
            .ok_or(Error::IdToken("the answer has no ID token"))?;
        self.verify_id_token(id_token, &pending.nonce, p).await
    }

    /// The public point of the key `kid`, refetching the keys once in a while when it's
    /// unknown (the provider may have rotated its keys).
    async fn key(&self, kid: &str, mut p: Provider) -> Result<Option<Vec<u8>>, Error> {
        if !p.keys.iter().any(|(k, _)| k == kid) && p.refetched.is_none_or(|t| t.elapsed() >= REFETCH_AFTER) {
            p.keys = self.fetch_keys(&p.jwks_uri).await?;
            p.refetched = Some(Instant::now());
            *self.provider.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(p.clone());
        }
        Ok(p.keys.into_iter().find(|(k, _)| k == kid).map(|(_, pt)| pt))
    }

    /// Checks a JWT access token presented to this API (RFC 9068 §4): `typ` `at+jwt`, an
    /// ES256 signature from a published key, the configured issuer, `resource` (this API's
    /// identifier, e.g. its public URL) as audience, an unexpired time and a subject.
    /// Only the provider's keys are fetched; the token itself never leaves this process.
    ///
    /// # Errors
    /// [`Error::AccessToken`] saying what's wrong, or a provider or network error while
    /// fetching the keys.
    pub async fn verify_access_token(&self, token: &str, resource: &str) -> Result<AccessToken, Error> {
        let bad = Error::AccessToken;
        let jws = Jws::parse(token).ok_or(bad("malformed"))?;
        // An ID token (typ JWT) mustn't pass as an access token.
        let typ = jws.header.get("typ").and_then(Value::as_str).map(str::to_ascii_lowercase);
        if !matches!(typ.as_deref(), Some("at+jwt" | "application/at+jwt")) {
            return Err(bad("not an access token (typ isn't at+jwt)"));
        }
        if jws.alg() != Some("ES256") {
            return Err(bad("not signed with ES256"));
        }
        let kid = jws.kid().ok_or(bad("no key ID"))?.to_owned();
        let p = self.provider().await?;
        let point = self.key(&kid, p).await?.ok_or(bad("signed with an unknown key"))?;
        let claims = jws.verify_es256(&point).ok_or(bad("the signature doesn't verify"))?;
        let s = |k: &str| claims.get(k).and_then(Value::as_str);
        let n = |k: &str| claims.get(k).and_then(Value::as_u64);
        if s("iss") != Some(self.config.issuer.as_str()) {
            return Err(bad("issued by someone else"));
        }
        let aud_ok = match claims.get("aud") {
            Some(Value::String(a)) => a == resource,
            Some(Value::Array(a)) => a.iter().any(|x| x.as_str() == Some(resource)),
            _ => false,
        };
        if !aud_ok {
            return Err(bad("meant for another API"));
        }
        let now = now();
        let expires_at = n("exp").ok_or(bad("no expiry"))?;
        if expires_at.saturating_add(LEEWAY) < now {
            return Err(bad("expired"));
        }
        if n("iat").is_none_or(|iat| iat > now + LEEWAY) {
            return Err(bad("issued in the future"));
        }
        Ok(AccessToken {
            subject: s("sub").filter(|v| !v.is_empty()).ok_or(bad("no subject"))?.to_owned(),
            login: s("preferred_username").map(str::to_owned),
            client_id: s("client_id").filter(|v| !v.is_empty()).ok_or(bad("no client_id"))?.to_owned(),
            roles: string_list(claims.get("roles")),
            amr: string_list(claims.get("amr")),
            jti: s("jti").filter(|v| !v.is_empty()).ok_or(bad("no jti"))?.to_owned(),
            expires_at,
            auth_time: n("auth_time"),
        })
    }

    async fn verify_id_token(&self, token: &str, nonce: &str, p: Provider) -> Result<Identity, Error> {
        let jws = Jws::parse(token).ok_or(Error::IdToken("malformed"))?;
        if jws.alg() != Some("ES256") {
            return Err(Error::IdToken("not signed with ES256"));
        }
        let kid = jws.kid().ok_or(Error::IdToken("no key ID"))?.to_owned();
        let point = self.key(&kid, p).await?.ok_or(Error::IdToken("signed with an unknown key"))?;
        let claims = jws.verify_es256(&point).ok_or(Error::IdToken("the signature doesn't verify"))?;
        let s = |k: &str| claims.get(k).and_then(Value::as_str);
        let n = |k: &str| claims.get(k).and_then(Value::as_u64);
        if s("iss") != Some(self.config.issuer.as_str()) {
            return Err(Error::IdToken("issued by someone else"));
        }
        let aud_ok = match claims.get("aud") {
            Some(Value::String(a)) => *a == self.config.client_id,
            Some(Value::Array(a)) => {
                a.iter().any(|x| x.as_str() == Some(self.config.client_id.as_str()))
                    && (a.len() == 1 || s("azp") == Some(self.config.client_id.as_str()))
            }
            _ => false,
        };
        if !aud_ok {
            return Err(Error::IdToken("meant for another app"));
        }
        let now = now();
        if n("exp").is_none_or(|exp| exp.saturating_add(LEEWAY) < now) {
            return Err(Error::IdToken("expired"));
        }
        if n("iat").is_none_or(|iat| iat > now + LEEWAY) {
            return Err(Error::IdToken("issued in the future"));
        }
        if !s("nonce").is_some_and(|got| same(got, nonce)) {
            return Err(Error::IdToken("the nonce doesn't match"));
        }
        let subject = s("sub").filter(|v| !v.is_empty()).ok_or(Error::IdToken("no subject"))?.to_owned();
        Ok(Identity {
            subject,
            login: s("preferred_username").map(str::to_owned),
            name: s("name").map(str::to_owned),
            email: s("email").map(str::to_owned),
            email_verified: claims.get("email_verified").and_then(Value::as_bool).unwrap_or(false),
            roles: string_list(claims.get("roles")),
            amr: string_list(claims.get("amr")),
            auth_time: n("auth_time"),
            id_token: token.to_owned(),
        })
    }

    /// Where to send someone to sign out at the provider too (RP-initiated logout), if the
    /// provider supports it.
    ///
    /// # Errors
    /// [`Error`] if the provider can't be reached.
    pub async fn logout_url(
        &self,
        id_token: &str,
        post_logout_redirect_uri: &str,
    ) -> Result<Option<String>, Error> {
        let p = self.provider().await?;
        Ok(p.end_session_endpoint.map(|e| {
            let sep = if e.contains('?') { '&' } else { '?' };
            format!(
                "{e}{sep}id_token_hint={}&post_logout_redirect_uri={}&client_id={}",
                encode(id_token),
                encode(post_logout_redirect_uri),
                encode(&self.config.client_id)
            )
        }))
    }
}

fn base64_standard(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            out.push(if i <= c.len() { char::from(T[((n >> (18 - 6 * i)) & 63) as usize]) } else { '=' });
        }
    }
    out
}

#[cfg(test)]
mod tests;
