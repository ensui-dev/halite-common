//! Uploading a release to Halite Deploy (`halite-changelog publish`, story E8-S2).
//!
//! - `POST <server>/api/v1/changelogs/<slug>/upload`, or
//!   `/api/v1/projects/<project>/changelog/upload`, which Halite Deploy resolves to the
//!   project's chain. The body is the release's JSON ([`crate::model::FORMAT`]).
//! - The upload token comes from the `HALITE_CHANGELOG_TOKEN` environment variable only, never
//!   from an argument, so it doesn't show in process lists or CI logs.
//! - When the release can't be built or is refused before sending, the failure is reported to
//!   `…/upload-failures`, so Halite Deploy can show "The changelog for v1.5.1 wasn't uploaded".
//! - The server must use HTTPS, except on the local machine (for tests).

use std::sync::Arc;
use std::time::Duration;

use crate::model::Release;

/// The environment variable holding the upload token.
pub const TOKEN_VAR: &str = "HALITE_CHANGELOG_TOKEN";
/// The environment variable holding Halite Deploy's address, when `--server` isn't given.
pub const SERVER_VAR: &str = "HALITE_DEPLOY_URL";

/// Which changelog to upload to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The changelog's own name (canonical).
    Changelog(String),
    /// A project's name, resolved by Halite Deploy to its chain's changelog.
    Project(String),
}

impl Target {
    fn path(&self) -> String {
        match self {
            Self::Changelog(slug) => format!("/api/v1/changelogs/{slug}"),
            Self::Project(name) => format!("/api/v1/projects/{name}/changelog"),
        }
    }
}

/// Why an upload didn't happen.
#[derive(Debug, thiserror::Error)]
pub enum PublishError {
    /// Something on this side is wrong (a missing token, a bad address or name).
    #[error("{0}")]
    Setup(String),
    /// Halite Deploy refused the upload.
    #[error("Halite Deploy refused the upload ({code}): {detail}")]
    Refused {
        /// The problem's `code` (`already_published`, `invalid_release`, `invalid_token`…).
        code: String,
        /// Its `detail`.
        detail: String,
    },
    /// Halite Deploy couldn't be reached.
    #[error("couldn't reach Halite Deploy: {0}")]
    Network(String),
}

/// Checks a changelog or project name: lower-case letters, digits and hyphens.
///
/// # Errors
/// The name isn't one.
pub fn check_name(name: &str) -> Result<(), PublishError> {
    let ok = !name.is_empty()
        && name.len() <= 63
        && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !name.starts_with('-');
    if ok { Ok(()) } else { Err(PublishError::Setup(format!("{name:?} isn't a changelog or project name"))) }
}

/// Checks Halite Deploy's address and returns it without a trailing slash.
///
/// # Errors
/// It isn't `https://`, or `http://` on the local machine, or it has a path, query or
/// credentials.
pub fn check_server(server: &str) -> Result<String, PublishError> {
    let bad =
        || PublishError::Setup(format!("{server:?} isn't Halite Deploy's address (https://deploy.example)"));
    let s = server.trim().trim_end_matches('/');
    let (scheme, rest) = s.split_once("://").ok_or_else(bad)?;
    if rest.is_empty() || rest.contains(['/', '?', '#', '@']) {
        return Err(bad());
    }
    let host = rest
        .rsplit_once(':')
        .map_or(rest, |(h, port)| if port.bytes().all(|b| b.is_ascii_digit()) { h } else { rest });
    let local = matches!(host, "localhost" | "127.0.0.1" | "[::1]");
    match scheme {
        "https" => Ok(s.to_owned()),
        "http" if local => Ok(s.to_owned()),
        "http" => Err(PublishError::Setup(format!("{s} must use https://"))),
        _ => Err(bad()),
    }
}

// rustls 0.23.48 deprecates the *ring* provider because it has no post-quantum key exchange;
// that needs aws-lc-rs, a C build this workspace avoids (halite-oidc uses *ring* too).
#[allow(deprecated)]
fn agent() -> ureq::Agent {
    let roots: Vec<ureq::tls::Certificate<'static>> = rustls_native_certs::load_native_certs()
        .certs
        .into_iter()
        .map(|c| ureq::tls::Certificate::from_der(c.as_ref()).to_owned())
        .collect();
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .root_certs(ureq::tls::RootCerts::new_with_certs(&roots))
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(60)))
        .user_agent(concat!("halite-changelog/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent()
}

fn post(
    server: &str,
    path: &str,
    token: &str,
    body: &serde_json::Value,
) -> Result<serde_json::Value, PublishError> {
    let mut resp = agent()
        .post(&format!("{server}{path}"))
        .header("Authorization", &format!("Bearer {token}"))
        .send_json(body)
        .map_err(|e| PublishError::Network(e.to_string()))?;
    let status = resp.status().as_u16();
    let text = resp.body_mut().with_config().limit(64 * 1024).read_to_string().unwrap_or_default();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
    if (200..300).contains(&status) {
        return Ok(json);
    }
    let field = |k: &str| json.get(k).and_then(serde_json::Value::as_str).map(str::to_owned);
    Err(PublishError::Refused {
        code: field("code").unwrap_or_else(|| format!("http_{status}")),
        detail: field("detail").or_else(|| field("title")).unwrap_or_else(|| format!("HTTP {status}")),
    })
}

/// The token from [`TOKEN_VAR`].
///
/// # Errors
/// It's missing or empty.
pub fn token_from_env() -> Result<String, PublishError> {
    match std::env::var(TOKEN_VAR) {
        Ok(t) if !t.trim().is_empty() => Ok(t.trim().to_owned()),
        _ => Err(PublishError::Setup(format!(
            "set {TOKEN_VAR} to the changelog's upload token (from your CI's secrets)"
        ))),
    }
}

/// Uploads a release after checking it.
///
/// # Errors
/// The release breaks the limits (reported as a failure too), or Halite Deploy refuses it or
/// can't be reached.
pub fn upload(
    server: &str,
    target: &Target,
    token: &str,
    release: &Release,
) -> Result<serde_json::Value, PublishError> {
    if let Err(e) = release.check() {
        let reason = format!("halite-changelog made an invalid release: {e}");
        report_failure(server, target, token, &release.version, &reason);
        return Err(PublishError::Setup(reason));
    }
    let body = serde_json::to_value(release).map_err(|e| PublishError::Setup(e.to_string()))?;
    post(server, &format!("{}/upload", target.path()), token, &body)
}

/// Tells Halite Deploy a release couldn't be uploaded, so admins see why. Best effort: a
/// failure to report is printed, not returned.
pub fn report_failure(server: &str, target: &Target, token: &str, version: &str, reason: &str) {
    let reason: String = reason.chars().take(1000).collect();
    let body = serde_json::json!({ "version": version, "reason": reason });
    if let Err(e) = post(server, &format!("{}/upload-failures", target.path()), token, &body) {
        eprintln!("halite-changelog: couldn't report the failure to Halite Deploy: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_addresses() {
        assert!(check_name("vclubroom-prod").is_ok());
        for bad in ["", "Vclub", "a/b", "../x", "-x", "a b"] {
            assert!(check_name(bad).is_err(), "{bad}");
        }
        assert_eq!(check_server("https://deploy.halite.sh/").unwrap(), "https://deploy.halite.sh");
        assert_eq!(check_server("http://127.0.0.1:8080").unwrap(), "http://127.0.0.1:8080");
        assert!(check_server("http://localhost").is_ok());
        for bad in [
            "http://deploy.halite.sh",
            "https://a/b",
            "ftp://x",
            "deploy.halite.sh",
            "https://u:p@x",
            "https://",
        ] {
            assert!(check_server(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn paths() {
        assert_eq!(Target::Changelog("vclubroom".into()).path(), "/api/v1/changelogs/vclubroom");
        assert_eq!(
            Target::Project("vclubroom-prod".into()).path(),
            "/api/v1/projects/vclubroom-prod/changelog"
        );
    }
}
