//! PostgreSQL for the Halite apps.
//!
//! Every app keeps its own database and its own migrations; this crate holds what they
//! share: connecting with the same limits ([`connect`]), the health check ([`healthy`]),
//! backups and restore ([`backup`]), the data directory's lock ([`lock`]), who owns what
//! so the audit log stays out of the app's reach ([`roles`]), a test harness
//! (`testing`, feature `testing`) and the one-time copy of an app's old SQLite database
//! (`sqlite_import`, feature `sqlite-import`).
//!
//! Databases are named by a URL in the app's configuration. On a server the recommended
//! form reaches PostgreSQL over its Unix socket with peer authentication, so no password
//! exists anywhere: `postgres:///halite_id?host=/run/postgresql`.

use std::time::Duration;

pub use sqlx::PgPool;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

pub mod backup;
pub mod lock;
pub mod roles;
#[cfg(feature = "sqlite-import")]
pub mod sqlite_import;
#[cfg(feature = "testing")]
pub mod testing;

/// Most connections one app keeps open.
pub const MAX_CONNECTIONS: u32 = 8;
/// How long a request waits for a free connection.
pub const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);
/// Longest a single statement may run before PostgreSQL cancels it.
pub const STATEMENT_TIMEOUT: Duration = Duration::from_secs(30);

/// The URL couldn't be read.
#[derive(Debug, thiserror::Error)]
#[error("database_url: {0}")]
pub struct UrlError(String);

/// Connection options for `url`, naming the app in PostgreSQL's activity view and
/// limiting each statement to [`STATEMENT_TIMEOUT`].
///
/// # Errors
/// [`UrlError`] if `url` isn't a PostgreSQL URL.
pub fn options(url: &str, app: &str) -> Result<PgConnectOptions, UrlError> {
    if !(url.starts_with("postgres://") || url.starts_with("postgresql://")) {
        return Err(UrlError(format!("expected postgres://…, got {}", redact(url))));
    }
    let options: PgConnectOptions = url.parse().map_err(|e: sqlx::Error| UrlError(e.to_string()))?;
    Ok(options
        .application_name(app)
        .options([("statement_timeout", format!("{}ms", STATEMENT_TIMEOUT.as_millis()))]))
}

/// A pool for the app's database.
///
/// # Errors
/// The connection error (PostgreSQL unreachable, unknown database, authentication).
pub async fn connect(options: PgConnectOptions) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(MAX_CONNECTIONS)
        .acquire_timeout(ACQUIRE_TIMEOUT)
        .connect_with(options)
        .await
}

/// Whether the database answers.
pub async fn healthy(pool: &PgPool) -> bool {
    sqlx::query("SELECT 1").execute(pool).await.is_ok()
}

/// `url` without its password, for messages and logs.
#[must_use]
pub fn redact(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else { return url.to_owned() };
    let (authority, tail) = rest.find(['/', '?']).map_or((rest, ""), |i| rest.split_at(i));
    match authority.rsplit_once('@') {
        Some((userinfo, host)) if userinfo.contains(':') => {
            let user = userinfo.split(':').next().unwrap_or("");
            format!("{scheme}://{user}:***@{host}{tail}")
        }
        _ => url.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwords_are_redacted() {
        assert_eq!(redact("postgres://app:s3cret@db.example/x"), "postgres://app:***@db.example/x");
        assert_eq!(
            redact("postgres:///halite_id?host=/run/postgresql"),
            "postgres:///halite_id?host=/run/postgresql"
        );
        assert_eq!(redact("postgres://app@db/x"), "postgres://app@db/x");
        assert_eq!(redact("postgres://a:b@h?x=@y"), "postgres://a:***@h?x=@y");
    }

    #[test]
    fn only_postgres_urls_are_accepted() {
        assert!(options("sqlite:///x.db", "t").is_err());
        assert!(options("postgres:///halite_id?host=/run/postgresql", "t").is_ok());
    }
}
