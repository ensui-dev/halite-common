//! A fresh PostgreSQL database for each test.
//!
//! With `HALITE_TEST_DATABASE_URL` set (a URL whose user may create databases), tests use
//! that server. Otherwise the harness runs its own throwaway cluster: `initdb` into
//! `<temp>/halite-test-pg-<user>` (once; reused by later runs), started on a Unix socket in
//! that directory only (no TCP), without fsync. It keeps running after the tests so the
//! next run starts at once; `pg_ctl -D <temp>/halite-test-pg-<user>/data stop` ends it.
//! The PostgreSQL programs come from `PG_BIN`, the `PATH`, or `/usr/lib/postgresql/<n>/bin`.
//!
//! Each [`TestDb`] creates a database with a unique name and drops it when dropped.
//! Databases left by test processes that died are dropped by the next run.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{AssertSqlSafe, ConnectOptions, PgPool};

/// Where test databases are created.
#[derive(Debug, Clone)]
struct Server {
    admin: PgConnectOptions,
}

static SERVER: OnceLock<Server> = OnceLock::new();
static NEXT: AtomicU32 = AtomicU32::new(0);

/// A database that exists for one test.
#[derive(Debug)]
pub struct TestDb {
    /// A pool for it (at most 5 connections).
    pub pool: PgPool,
    name: String,
    options: PgConnectOptions,
}

impl TestDb {
    /// Creates an empty database (the app's migrations aren't run).
    ///
    /// # Panics
    /// If no PostgreSQL can be found or started: tests can't run without one.
    pub async fn new() -> Self {
        let server = SERVER.get_or_init(start_server).clone();
        let name = format!("t_{}_{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let mut admin = server.admin.connect().await.expect("connect to the test PostgreSQL");
        sqlx::raw_sql(AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&mut admin)
            .await
            .expect("create a test database");
        drop(admin);
        let options = server.admin.clone().database(&name);
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect_with(options.clone())
            .await
            .expect("connect to the test database");
        Self { pool, name, options }
    }

    /// Its connection options (for code that opens its own pool).
    #[must_use]
    pub fn options(&self) -> PgConnectOptions {
        self.options.clone()
    }

    /// Its URL (for code that takes a `database_url`, and for `pg_dump`).
    #[must_use]
    pub fn url(&self) -> String {
        url_of(&self.options)
    }
}

impl Drop for TestDb {
    fn drop(&mut self) {
        let Some(server) = SERVER.get() else { return };
        let admin = server.admin.clone();
        let name = self.name.clone();
        // Drop runs outside async: drop the database from a short-lived runtime of its own.
        let _ = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
            rt.block_on(async {
                let mut c = admin.connect().await.ok()?;
                sqlx::raw_sql(AssertSqlSafe(format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)")))
                    .execute(&mut c)
                    .await
                    .ok()
            })
        })
        .join();
    }
}

/// The URL of a fresh database that lasts as long as the test process (for code that
/// opens its own pool from a URL). The next test run drops it.
pub async fn database_url() -> String {
    let db = TestDb::new().await;
    let url = db.url();
    db.pool.close().await;
    std::mem::forget(db);
    url
}

/// A libpq-style URL for these options (socket directory as `host`).
fn url_of(o: &PgConnectOptions) -> String {
    let db = o.get_database().unwrap_or("postgres");
    let user = o.get_username();
    match o.get_socket() {
        Some(dir) => format!("postgres:///{db}?host={}&port={}&user={user}", dir.display(), o.get_port()),
        None => format!("postgres://{user}@{}:{}/{db}", o.get_host(), o.get_port()),
    }
}

fn start_server() -> Server {
    let server = if let Ok(url) = std::env::var("HALITE_TEST_DATABASE_URL") {
        Server { admin: url.parse().expect("HALITE_TEST_DATABASE_URL is a PostgreSQL URL") }
    } else {
        own_cluster()
    };
    drop_leftovers(&server);
    server
}

/// The directory holding the PostgreSQL programs.
fn pg_bin() -> PathBuf {
    if let Ok(dir) = std::env::var("PG_BIN") {
        return PathBuf::from(dir);
    }
    if let Some(dir) =
        std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).find(|d| d.join("initdb").is_file()))
    {
        return dir;
    }
    let mut versions: Vec<PathBuf> = std::fs::read_dir("/usr/lib/postgresql")
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path().join("bin"))
        .filter(|d| d.join("initdb").is_file())
        .collect();
    versions.sort_by_key(|d| {
        d.parent().and_then(|v| v.file_name()).and_then(|v| v.to_str()).and_then(|v| v.parse::<u32>().ok())
    });
    versions.pop().expect("no PostgreSQL found: install it, or set PG_BIN or HALITE_TEST_DATABASE_URL")
}

fn run(cmd: &mut Command) -> bool {
    cmd.output().is_ok_and(|o| o.status.success())
}

fn own_cluster() -> Server {
    let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
    let root = std::env::temp_dir().join(format!("halite-test-pg-{user}"));
    std::fs::create_dir_all(&root).expect("create the test cluster directory");
    // One process sets the cluster up at a time (several test binaries may start at once).
    let guard = std::fs::File::create(root.join("setup.lock")).expect("open the setup lock");
    guard.lock().expect("take the setup lock");
    let bin = pg_bin();
    let data = root.join("data");
    if !data.join("PG_VERSION").is_file() {
        let ok = run(Command::new(bin.join("initdb")).arg("-D").arg(&data).args([
            "-A",
            "trust",
            "-U",
            "postgres",
            "-E",
            "UTF8",
            "--no-sync",
            "--locale=C",
        ]));
        assert!(ok, "initdb failed for {}", data.display());
    }
    let running = run(Command::new(bin.join("pg_ctl")).arg("-D").arg(&data).arg("status"));
    if !running {
        let opts = format!(
            "-k {} -c listen_addresses= -c fsync=off -c synchronous_commit=off -c full_page_writes=off -c max_connections=400",
            root.display()
        );
        let ok = run(Command::new(bin.join("pg_ctl"))
            .arg("-D")
            .arg(&data)
            .args(["-o", &opts, "-l"])
            .arg(root.join("server.log"))
            .args(["-w", "start"]));
        assert!(ok, "the test PostgreSQL didn't start; see {}", root.join("server.log").display());
    }
    drop(guard);
    Server { admin: socket_options(&root) }
}

fn socket_options(dir: &Path) -> PgConnectOptions {
    PgConnectOptions::new().socket(dir).username("postgres").database("postgres")
}

/// Drops test databases whose process is gone.
fn drop_leftovers(server: &Server) {
    let admin = server.admin.clone();
    let _ = std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().ok()?;
        rt.block_on(async {
            let mut c = admin.connect().await.ok()?;
            let names: Vec<(String,)> =
                sqlx::query_as("SELECT datname FROM pg_database WHERE datname LIKE 't\\_%\\_%'")
                    .fetch_all(&mut c)
                    .await
                    .ok()?;
            for (name,) in names {
                let pid = name.split('_').nth(1).and_then(|p| p.parse::<u32>().ok());
                if pid.is_some_and(|p| p != std::process::id() && !Path::new(&format!("/proc/{p}")).exists())
                {
                    let _ =
                        sqlx::raw_sql(AssertSqlSafe(format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)")))
                            .execute(&mut c)
                            .await;
                }
            }
            Some(())
        })
    })
    .join();
}

/// Waits (up to 5 seconds) until nobody holds `<data_dir>/<app>.lock`, for tests that drop a
/// lock and take it again. A lock belongs to the open file, and a child process started by another
/// test in the same binary holds a copy of every open file from its fork until its exec: if that
/// happens just as a test drops its lock, the file stays locked for that moment.
///
/// # Panics
/// If the lock is still held after 5 seconds.
pub fn wait_until_unlocked(data_dir: &std::path::Path, app: &str) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        match crate::lock::lock(data_dir, app) {
            Ok(_) => return,
            Err(crate::lock::LockError::Running { .. }) if std::time::Instant::now() < until => {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(e) => panic!("{app}'s lock is still held: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn each_test_gets_its_own_database_and_it_goes_away() {
        let a = TestDb::new().await;
        let b = TestDb::new().await;
        sqlx::query("CREATE TABLE t (x BIGINT)").execute(&a.pool).await.unwrap();
        assert!(sqlx::query("SELECT x FROM t").execute(&b.pool).await.is_err(), "separate databases");
        let name = a.name.clone();
        assert!(a.url().contains(&name));
        crate::options(&a.url(), "test").expect("the URL is one apps accept as database_url");
        a.pool.close().await;
        drop(a);
        let (left,): (i64,) = sqlx::query_as("SELECT count(*) FROM pg_database WHERE datname = $1")
            .bind(&name)
            .fetch_one(&b.pool)
            .await
            .unwrap();
        assert_eq!(left, 0, "dropped with the TestDb");
    }
}
