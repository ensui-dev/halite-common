//! The HTTP the client needs (GET JSON, POST a form), behind a trait so tests can stand
//! in for the provider. The real one uses hyper with rustls and the system's CA
//! certificates, with a timeout and a size limit on every answer.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http::{Request, header};
use http_body_util::{BodyExt, Full, Limited};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;

/// How long one request may take.
pub const TIMEOUT: Duration = Duration::from_secs(10);
/// The largest answer read (discovery, keys and token answers are small).
pub const MAX_BODY: usize = 256 * 1024;

/// An answer: status and body.
#[derive(Debug, Clone)]
pub struct Answer {
    /// The HTTP status code.
    pub status: u16,
    /// The body.
    pub body: Bytes,
}

/// The two requests an OpenID Connect client makes.
pub trait Http: Send + Sync {
    /// GET `url`, asking for JSON.
    fn get(&self, url: &str) -> impl Future<Output = Result<Answer, String>> + Send;
    /// POST an `application/x-www-form-urlencoded` body, with an `Authorization` header
    /// if given.
    fn post_form(
        &self,
        url: &str,
        authorization: Option<&str>,
        body: String,
    ) -> impl Future<Output = Result<Answer, String>> + Send;
}

/// HTTPS (and plain HTTP, which the client only allows for localhost) over hyper.
#[derive(Clone)]
pub struct HyperHttp {
    client: Client<hyper_rustls::HttpsConnector<HttpConnector>, Full<Bytes>>,
}

impl HyperHttp {
    /// A client trusting the system's CA certificates.
    ///
    /// # Errors
    /// If the system's CA store can't be loaded.
    // rustls 0.23.48 deprecates the *ring* provider (no post-quantum key exchange, which
    // needs aws-lc-rs, a C build this workspace avoids).
    #[allow(deprecated)]
    pub fn new() -> Result<Self, String> {
        let https = hyper_rustls::HttpsConnectorBuilder::new()
            .with_provider_and_native_roots(Arc::new(rustls::crypto::ring::default_provider()))
            .map_err(|e| format!("cannot load the system's CA certificates: {e}"))?
            .https_or_http()
            .enable_http1()
            .build();
        Ok(Self { client: Client::builder(TokioExecutor::new()).build(https) })
    }

    async fn send(&self, req: Request<Full<Bytes>>) -> Result<Answer, String> {
        let resp = tokio::time::timeout(TIMEOUT, self.client.request(req))
            .await
            .map_err(|_| "timed out".to_owned())?
            .map_err(|e| e.to_string())?;
        let (parts, body) = resp.into_parts();
        let body = tokio::time::timeout(TIMEOUT, Limited::new(body, MAX_BODY).collect())
            .await
            .map_err(|_| "timed out reading the answer".to_owned())?
            .map_err(|e| e.to_string())?
            .to_bytes();
        Ok(Answer { status: parts.status.as_u16(), body })
    }
}

impl Http for HyperHttp {
    async fn get(&self, url: &str) -> Result<Answer, String> {
        let req = Request::get(url)
            .header(header::ACCEPT, "application/json")
            .header(header::USER_AGENT, "halite-oidc")
            .body(Full::new(Bytes::new()))
            .map_err(|e| e.to_string())?;
        self.send(req).await
    }

    async fn post_form(
        &self,
        url: &str,
        authorization: Option<&str>,
        body: String,
    ) -> Result<Answer, String> {
        let mut req = Request::post(url)
            .header(header::ACCEPT, "application/json")
            .header(header::USER_AGENT, "halite-oidc")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
        if let Some(a) = authorization {
            req = req.header(header::AUTHORIZATION, a);
        }
        let req = req.body(Full::new(Bytes::from(body))).map_err(|e| e.to_string())?;
        self.send(req).await
    }
}
