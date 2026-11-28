//! The web hardening every Halite app shares: security headers, request limits, the
//! same-origin rule for state-changing requests, and serving the embedded assets.

use std::time::Duration;

use axum::Router;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

use crate::assets::{self, Asset};

/// Largest request body accepted.
pub const MAX_BODY: usize = 64 * 1024;
/// Longest a request may take before the client gets 408.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Content Security Policy: only this origin's scripts, styles and images; no plugins,
/// no framing, no base-URL tricks, forms only to this origin.
pub const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; \
                       object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'";

/// `scheme://host[:port]` of a URL (what browsers send as `Origin`).
#[must_use]
pub fn origin_of(url: &str) -> String {
    let (scheme, rest) = url.split_once("://").unwrap_or(("https", url));
    let host = rest.split('/').next().unwrap_or(rest);
    format!("{scheme}://{host}")
}

/// Whether a request may change state: safe methods always; others only when the
/// browser says it comes from `public_origin`. Browsers send `Origin: null` for some
/// same-origin form posts; `Sec-Fetch-Site` is set by the browser itself and can't be
/// forged by a page, so `same-origin` there is accepted when Origin says nothing.
#[must_use]
pub fn same_origin(method: &Method, headers: &HeaderMap, public_origin: &str) -> bool {
    if matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS) {
        return true;
    }
    let origin = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok());
    let fetch_site = headers.get("sec-fetch-site").and_then(|v| v.to_str().ok());
    match origin {
        Some(o) => o == public_origin || (o == "null" && fetch_site == Some("same-origin")),
        None => fetch_site == Some("same-origin"),
    }
}

fn serve_asset(asset: &'static Asset) -> Response {
    (
        [
            (header::CONTENT_TYPE, asset.content_type),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
        ],
        asset.body,
    )
        .into_response()
}

/// Routes serving every embedded asset at its content-hashed URL.
pub fn asset_routes<S: Clone + Send + Sync + 'static>() -> Router<S> {
    let mut app = Router::new();
    for asset in assets::all() {
        app = app.route(&asset.path, get(move || async move { serve_asset(asset) }));
    }
    app
}

/// Wraps an app's router with the shared limits and headers: body limit, timeout (408),
/// panics answered as 500, CSP and the other security headers, HSTS over HTTPS, and
/// request tracing.
pub fn harden(app: Router, https: bool) -> Router {
    let mut app = app
        .layer(RequestBodyLimitLayer::new(MAX_BODY))
        .layer(TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, REQUEST_TIMEOUT))
        .layer(CatchPanicLayer::new());
    for (name, value) in [
        (header::CONTENT_SECURITY_POLICY, CSP),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::X_FRAME_OPTIONS, "DENY"),
        // Not "no-referrer": under it browsers send `Origin: null` on form posts, which the
        // Origin check refuses. "same-origin" still sends nothing to other sites.
        (header::REFERRER_POLICY, "same-origin"),
        (HeaderName::from_static("cross-origin-opener-policy"), "same-origin"),
        (HeaderName::from_static("cross-origin-resource-policy"), "same-origin"),
        (
            HeaderName::from_static("permissions-policy"),
            "camera=(), microphone=(), geolocation=(), payment=()",
        ),
    ] {
        app = app.layer(SetResponseHeaderLayer::if_not_present(name, HeaderValue::from_static(value)));
    }
    if https {
        app = app.layer(SetResponseHeaderLayer::if_not_present(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000"),
        ));
    }
    app.layer(TraceLayer::new_for_http())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in pairs {
            h.insert(*k, HeaderValue::from_static(v));
        }
        h
    }

    #[test]
    fn the_same_origin_rule() {
        let site = "https://halite.test";
        assert!(same_origin(&Method::GET, &headers(&[]), site), "safe methods pass");
        for (pairs, ok) in [
            (vec![("origin", "https://halite.test")], true),
            (vec![("origin", "https://evil.example")], false),
            (vec![("origin", "https://evil.example"), ("sec-fetch-site", "same-origin")], false),
            (vec![("origin", "null"), ("sec-fetch-site", "same-origin")], true),
            (vec![("origin", "null"), ("sec-fetch-site", "cross-site")], false),
            (vec![("origin", "null")], false),
            (vec![("sec-fetch-site", "same-origin")], true),
            (vec![("sec-fetch-site", "same-site")], false),
            (vec![], false),
        ] {
            assert_eq!(same_origin(&Method::POST, &headers(&pairs), site), ok, "{pairs:?}");
        }
    }

    #[test]
    fn origins_of_urls() {
        assert_eq!(origin_of("https://halite.test/path?x"), "https://halite.test");
        assert_eq!(origin_of("http://127.0.0.1:8080"), "http://127.0.0.1:8080");
    }
}
