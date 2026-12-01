//! Backups and restore of an app: its PostgreSQL database and the files in its data
//! directory that the database needs (e.g. `secret.key`, which seals secrets stored in it).
//!
//! A backup is a directory `<UTC time>` (e.g. `20261201T030000Z`) holding:
//! - `database.dump`: `pg_dump --format=custom` (a consistent snapshot, safe while serving),
//! - the app's files, copied,
//! - `MANIFEST`: the format, the app and its version, and a SHA-256 of every file.
//!
//! Directories are 0700 and files 0600. Older backups beyond `keep` are deleted.
//!
//! Restoring needs the app stopped (it holds its [lock](crate::lock)). The backup is
//! verified first (checksums, and `pg_restore --list` reading the dump). The current
//! database is dumped and the replaced files are moved to `<data_dir>/pre-restore-<time>/`,
//! which gets a MANIFEST too: it's a backup itself, so going back is the same command. The
//! database's `public` schema is replaced by the dump's in one transaction (`pg_restore` to
//! SQL, run by `psql --single-transaction`); the backup's files are staged first and only
//! renamed into place once that succeeded, so a failed database step changes nothing.
//!
//! `pg_dump`, `pg_restore` and `psql` are run from the `PATH` (or `PG_BIN`); they must be at least
//! the server's version. A password, if the URL has one, is passed in `PGPASSWORD`, never
//! on the command line; peer authentication over the Unix socket needs none.

use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::lock::{LockError, lock};

/// The dump's file name inside a backup.
pub const DUMP: &str = "database.dump";

/// What to back up for one app.
#[derive(Debug, Clone, Copy)]
pub struct Spec<'a> {
    /// The app's name (`halite-id`): in the manifest, the lock and messages.
    pub app: &'a str,
    /// The app's version, recorded in the manifest.
    pub version: &'a str,
    /// The database URL.
    pub database_url: &'a str,
    /// The data directory holding `files` and the lock.
    pub data_dir: &'a Path,
    /// Files in `data_dir` to copy (e.g. `secret.key`, `ca/ca.key`).
    pub files: &'a [&'a str],
    /// For restoring a protected database (see [`crate::roles`]): its roles and how to
    /// reach PostgreSQL as its superuser. `None` where the app's role owns everything.
    pub protection: Option<Protection<'a>>,
}

/// What a restore needs to replace a protected database.
#[derive(Debug, Clone, Copy)]
pub struct Protection<'a> {
    /// The database's roles and protected objects.
    pub roles: crate::roles::Roles<'a>,
    /// How to run `psql` as a superuser.
    pub admin: Admin<'a>,
    /// SQL run as the app at the end of the restore's transaction (e.g. the audit entry
    /// recording it: a restore run as root can't connect as the app afterwards).
    pub finally: Option<&'a str>,
}

/// How to run `psql` as a PostgreSQL superuser.
#[derive(Debug, Clone, Copy)]
pub enum Admin<'a> {
    /// `runuser -u postgres -- psql` over the local socket (on the server, run as root).
    Peer,
    /// A superuser's URL (tests).
    Url(&'a str),
}

impl Spec<'_> {
    fn format(&self) -> String {
        format!("{}-backup 2", self.app)
    }
}

/// A backup or restore failed.
#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    /// A file operation failed.
    #[error("{path}: {message}")]
    Io {
        /// The file.
        path: PathBuf,
        /// What went wrong.
        message: String,
    },
    /// `pg_dump` or `pg_restore` failed.
    #[error("{tool}: {message}")]
    Tool {
        /// The program.
        tool: &'static str,
        /// Its error output.
        message: String,
    },
    /// The backup isn't usable.
    #[error("{0}")]
    Invalid(String),
    /// The app is running.
    #[error(transparent)]
    Lock(#[from] LockError),
}

fn io(path: &Path) -> impl Fn(std::io::Error) -> BackupError + '_ {
    move |e| BackupError::Io { path: path.to_path_buf(), message: e.to_string() }
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `YYYYMMDDTHHMMSSZ` for Unix seconds (UTC).
#[must_use]
pub fn stamp(unix: u64) -> String {
    let days = i64::try_from(unix / 86_400).unwrap_or(0);
    let secs = unix % 86_400;
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z", secs / 3600, secs / 60 % 60, secs % 60)
}

fn sha256(path: &Path) -> Result<String, BackupError> {
    let bytes = fs::read(path).map_err(io(path))?;
    let digest = ring::digest::digest(&ring::digest::SHA256, &bytes);
    Ok(digest.as_ref().iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    }))
}

fn private_dir(path: &Path) -> Result<(), BackupError> {
    fs::DirBuilder::new().recursive(true).mode(0o700).create(path).map_err(io(path))?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(io(path))
}

fn copy_private(from: &Path, to: &Path) -> Result<(), BackupError> {
    if let Some(parent) = to.parent() {
        private_dir(parent)?;
    }
    let bytes = fs::read(from).map_err(io(from))?;
    let mut f = OpenOptions::new().write(true).create_new(true).mode(0o600).open(to).map_err(io(to))?;
    f.write_all(&bytes).map_err(io(to))?;
    f.sync_all().map_err(io(to))
}

fn tool(name: &str) -> Command {
    match std::env::var_os("PG_BIN") {
        Some(dir) => Command::new(Path::new(&dir).join(name)),
        None => Command::new(name),
    }
}

/// The URL without its password, and the password (for `PGPASSWORD`).
fn split_password(url: &str) -> (String, Option<String>) {
    let Some((scheme, rest)) = url.split_once("://") else { return (url.to_owned(), None) };
    let (authority, tail) = rest.find(['/', '?']).map_or((rest, ""), |i| rest.split_at(i));
    match authority.rsplit_once('@') {
        Some((userinfo, host)) => match userinfo.split_once(':') {
            Some((user, password)) => {
                (format!("{scheme}://{user}@{host}{tail}"), Some(percent_decode(password)))
            }
            None => (url.to_owned(), None),
        },
        None => (url.to_owned(), None),
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(b) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// How the PostgreSQL programs reach the database.
#[derive(Debug, Clone, Copy)]
enum Conn<'a> {
    /// A URL (the app's, or a superuser's in tests); a password goes in `PGPASSWORD`.
    Url(&'a str),
    /// As the `postgres` superuser over the local socket (`runuser`, run as root), to this
    /// database.
    Peer(&'a str),
}

impl Conn<'_> {
    fn command(self, name: &str) -> Command {
        match self {
            Conn::Url(url) => {
                let (url, password) = split_password(url);
                let mut cmd = tool(name);
                cmd.arg(format!("--dbname={url}"));
                if let Some(p) = password {
                    cmd.env("PGPASSWORD", p);
                }
                cmd
            }
            Conn::Peer(database) => {
                let mut cmd = Command::new("runuser");
                cmd.args(["-u", "postgres", "--"]).arg(pg_bin_path(name)).arg(format!("--dbname={database}"));
                cmd.current_dir("/");
                cmd
            }
        }
    }
}

/// `pg_dump` of the database into `to` (0600). The output comes through a pipe, so the
/// program needn't be able to write where the file goes.
fn dump(conn: Conn<'_>, to: &Path) -> Result<(), BackupError> {
    let out = conn
        .command("pg_dump")
        .args(["--format=custom", "--no-owner", "--no-privileges"])
        .output()
        .map_err(|e| BackupError::Tool { tool: "pg_dump", message: e.to_string() })?;
    if !out.status.success() {
        return Err(BackupError::Tool {
            tool: "pg_dump",
            message: String::from_utf8_lossy(&out.stderr).trim().to_owned(),
        });
    }
    let mut f = OpenOptions::new().write(true).create_new(true).mode(0o600).open(to).map_err(io(to))?;
    f.write_all(&out.stdout).map_err(io(to))?;
    f.sync_all().map_err(io(to))
}

fn write_private(path: &Path, text: &str) -> Result<(), BackupError> {
    let mut f = OpenOptions::new().write(true).create_new(true).mode(0o600).open(path).map_err(io(path))?;
    f.write_all(text.as_bytes()).map_err(io(path))?;
    f.sync_all().map_err(io(path))
}

/// Writes `dir/MANIFEST` for the dump and the app's files in `dir`.
fn write_manifest(spec: &Spec<'_>, dir: &Path) -> Result<(), BackupError> {
    let mut manifest = format!("{}\nversion {}\ncreated {}\n", spec.format(), spec.version, unix_now());
    for file in std::iter::once(&DUMP).chain(spec.files) {
        let _ = writeln!(manifest, "sha256 {} {file}", sha256(&dir.join(file))?);
    }
    write_private(&dir.join("MANIFEST"), &manifest)
}

/// Makes a backup under `into`, then deletes the oldest backups there beyond `keep`.
/// Returns its directory.
///
/// # Errors
/// [`BackupError`] if `pg_dump` fails or a file can't be copied.
pub fn create(spec: &Spec<'_>, into: &Path, keep: usize) -> Result<PathBuf, BackupError> {
    private_dir(into)?;
    // Names sort by time: a second backup within the same second gets -002, -003, …,
    // always above the highest suffix there (even if earlier ones were pruned).
    let base = stamp(unix_now());
    let taken: Vec<u32> = list(into)?
        .iter()
        .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(str::to_owned))
        .filter_map(|n| {
            n.strip_prefix(&base).map(|rest| rest.strip_prefix('-').and_then(|s| s.parse().ok()).unwrap_or(1))
        })
        .collect();
    let name = match taken.iter().max() {
        None => base,
        Some(n) => format!("{base}-{:03}", n + 1),
    };
    let partial = into.join(format!(".{name}.partial"));
    private_dir(&partial)?;
    dump(Conn::Url(spec.database_url), &partial.join(DUMP))?;
    for file in spec.files {
        copy_private(&spec.data_dir.join(file), &partial.join(file))?;
    }
    write_manifest(spec, &partial)?;
    let done = into.join(&name);
    fs::rename(&partial, &done).map_err(io(&done))?;
    prune(into, keep)?;
    Ok(done)
}

/// The backups under `dir`, oldest first.
///
/// # Errors
/// [`BackupError::Io`] if the directory can't be read.
pub fn list(dir: &Path) -> Result<Vec<PathBuf>, BackupError> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut all: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(io(dir))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && p.join("MANIFEST").is_file()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.as_bytes().first().is_some_and(u8::is_ascii_digit))
        })
        .collect();
    all.sort();
    Ok(all)
}

fn prune(dir: &Path, keep: usize) -> Result<(), BackupError> {
    let all = list(dir)?;
    let excess = all.len().saturating_sub(keep.max(1));
    for old in &all[..excess] {
        fs::remove_dir_all(old).map_err(io(old))?;
    }
    Ok(())
}

/// Checks a backup: the app's format, every file present with its recorded checksum, and
/// `pg_restore` able to read the dump.
///
/// # Errors
/// [`BackupError::Invalid`] (or [`BackupError::Tool`]) describing the first problem.
pub fn verify(spec: &Spec<'_>, backup: &Path) -> Result<(), BackupError> {
    let manifest_path = backup.join("MANIFEST");
    let manifest = fs::read_to_string(&manifest_path).map_err(io(&manifest_path))?;
    match manifest.lines().next() {
        Some(f) if f == spec.format() => {}
        Some(f) if f == format!("{}-backup 1", spec.app) => {
            return Err(BackupError::Invalid(format!(
                "{} is an SQLite backup from before the move to PostgreSQL; import it with `{} migrate-from-sqlite`",
                backup.display(),
                spec.app
            )));
        }
        _ => return Err(BackupError::Invalid(format!("{} isn't a {} backup", backup.display(), spec.app))),
    }
    for file in std::iter::once(&DUMP).chain(spec.files) {
        let recorded = manifest
            .lines()
            .find_map(|l| {
                l.strip_prefix("sha256 ")
                    .and_then(|r| r.split_once(' '))
                    .filter(|(_, f)| f == file)
                    .map(|(h, _)| h.to_owned())
            })
            .ok_or_else(|| BackupError::Invalid(format!("the manifest doesn't list {file}")))?;
        let path = backup.join(file);
        if !path.is_file() {
            return Err(BackupError::Invalid(format!("{file} is missing from the backup")));
        }
        if sha256(&path)? != recorded {
            return Err(BackupError::Invalid(format!(
                "{file} doesn't match its checksum: the backup is damaged"
            )));
        }
    }
    let out = tool("pg_restore")
        .arg("--list")
        .arg(backup.join(DUMP))
        .output()
        .map_err(|e| BackupError::Tool { tool: "pg_restore", message: e.to_string() })?;
    if !out.status.success() {
        return Err(BackupError::Invalid(format!(
            "the database dump can't be read: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(())
}

/// Replaces everything in the database's `public` schema with the dump, in one
/// transaction: the schema is dropped and recreated first, so tables that newer migrations
/// added don't survive next to the restored ones.
fn replace_database(spec: &Spec<'_>, conn: Conn<'_>, dump: &Path) -> Result<(), BackupError> {
    let out = tool("pg_restore")
        .args(["--no-owner", "--no-privileges", "--file=-"])
        .arg(dump)
        .output()
        .map_err(|e| BackupError::Tool { tool: "pg_restore", message: e.to_string() })?;
    if !out.status.success() {
        return Err(BackupError::Tool {
            tool: "pg_restore",
            message: String::from_utf8_lossy(&out.stderr).trim().to_owned(),
        });
    }
    let Some(p) = spec.protection else {
        let mut script = b"DROP SCHEMA public CASCADE;\nCREATE SCHEMA public;\n".to_vec();
        script.extend_from_slice(&out.stdout);
        return psql(&conn.command("psql"), &script);
    };
    // As the superuser: a fresh schema owned by the owner, the dump's objects created as
    // the app (so it owns its tables again), then the protected objects back to the owner.
    let (app, owner) = (crate::roles::ident(p.roles.app), crate::roles::ident(p.roles.owner));
    let mut script = format!(
        "DROP SCHEMA public CASCADE;\nCREATE SCHEMA public AUTHORIZATION {owner};\n\
         GRANT USAGE, CREATE ON SCHEMA public TO {app};\nSET ROLE {app};\n"
    )
    .into_bytes();
    script.extend_from_slice(&out.stdout);
    let finally = p.finally.unwrap_or("");
    script.extend_from_slice(
        format!("\nSET search_path = public;\n{finally}\nRESET ROLE;\n{}", p.roles.protect_sql()).as_bytes(),
    );
    psql(&conn.command("psql"), &script)
}

fn pg_bin_path(name: &str) -> std::ffi::OsString {
    match std::env::var_os("PG_BIN") {
        Some(dir) => Path::new(&dir).join(name).into_os_string(),
        None => name.into(),
    }
}

/// Runs `script` through `base` (a `psql` command) in one transaction, stopping at the
/// first error.
fn psql(base: &Command, script: &[u8]) -> Result<(), BackupError> {
    let mut cmd = Command::new(base.get_program());
    cmd.args(base.get_args());
    for (k, v) in base.get_envs() {
        if let Some(v) = v {
            cmd.env(k, v);
        }
    }
    if let Some(dir) = base.get_current_dir() {
        cmd.current_dir(dir);
    }
    cmd.args(["--no-psqlrc", "--quiet", "--single-transaction", "--set=ON_ERROR_STOP=1", "--file=-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| BackupError::Tool { tool: "psql", message: e.to_string() })?;
    let mut stdin =
        child.stdin.take().ok_or_else(|| BackupError::Tool { tool: "psql", message: "no stdin".into() })?;
    let script = script.to_vec();
    let writer = std::thread::spawn(move || stdin.write_all(&script));
    let done =
        child.wait_with_output().map_err(|e| BackupError::Tool { tool: "psql", message: e.to_string() })?;
    let _ = writer.join();
    if done.status.success() {
        Ok(())
    } else {
        Err(BackupError::Tool {
            tool: "psql",
            message: String::from_utf8_lossy(&done.stderr).trim().to_owned(),
        })
    }
}

fn needs_superuser(spec: &Spec<'_>) -> BackupError {
    BackupError::Invalid(format!(
        "the database's audit log is protected from {0} itself, so only PostgreSQL's superuser can replace it: \
         run the restore as root (sudo {0} restore …)",
        spec.app
    ))
}

/// Whether the database is protected: the role the app logs in as doesn't have the rights
/// of the `public` schema's owner (by default the database's owner, `pg_database_owner`).
fn is_protected(url: &str) -> Result<bool, BackupError> {
    let mut cmd = Conn::Url(url).command("psql");
    cmd.args([
        "--no-psqlrc",
        "--tuples-only",
        "--no-align",
        "--command=SELECT NOT pg_has_role(current_user, nspowner, 'USAGE') FROM pg_namespace WHERE nspname = 'public'",
    ]);
    let out = cmd.output().map_err(|e| BackupError::Tool { tool: "psql", message: e.to_string() })?;
    if !out.status.success() {
        return Err(BackupError::Tool {
            tool: "psql",
            message: String::from_utf8_lossy(&out.stderr).trim().to_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim() == "t")
}

/// Gives `path` (and everything under it) to the owner of `data_dir`, so files a restore
/// run as root creates stay usable by the app's user.
fn give_to_data_owner(data_dir: &Path, path: &Path) -> Result<(), BackupError> {
    use std::os::unix::fs::MetadataExt as _;
    let owner = fs::metadata(data_dir).map_err(io(data_dir))?;
    let (uid, gid) = (owner.uid(), owner.gid());
    let mine = fs::symlink_metadata(path).map_err(io(path))?;
    if mine.uid() != uid || mine.gid() != gid {
        std::os::unix::fs::lchown(path, Some(uid), Some(gid)).map_err(io(path))?;
    }
    if mine.is_dir() {
        for entry in fs::read_dir(path).map_err(io(path))?.filter_map(Result::ok) {
            give_to_data_owner(data_dir, &entry.path())?;
        }
    }
    Ok(())
}

/// Restores a verified backup (the app must be stopped). The current database is dumped
/// and the replaced files moved to `<data_dir>/pre-restore-<time>/`, which is returned.
///
/// # Errors
/// [`BackupError`] if the app is running, the backup doesn't verify, or a step fails.
pub fn restore(spec: &Spec<'_>, backup: &Path) -> Result<PathBuf, BackupError> {
    private_dir(spec.data_dir)?;
    let _lock = lock(spec.data_dir, spec.app)?;
    verify(spec, backup)?;
    // With protection, everything goes through the superuser (and the database is laid out
    // protected); without, through the app's own URL, which a protected database refuses.
    let conn = match spec.protection {
        Some(Protection { admin: Admin::Peer, roles, .. }) => Conn::Peer(roles.database),
        Some(Protection { admin: Admin::Url(url), .. }) => Conn::Url(url),
        None if is_protected(spec.database_url)? => return Err(needs_superuser(spec)),
        None => Conn::Url(spec.database_url),
    };
    let base = format!("pre-restore-{}", stamp(unix_now()));
    let aside = (1..=999)
        .map(|n| spec.data_dir.join(if n == 1 { base.clone() } else { format!("{base}-{n:03}") }))
        .find(|p| !p.exists())
        .unwrap_or_else(|| spec.data_dir.join(&base));
    private_dir(&aside)?;
    dump(conn, &aside.join(DUMP))?;
    // The backup's files are staged next to the current ones first, so that once the
    // database is replaced only renames remain; if the database step fails, the staged
    // copies are removed and nothing has changed.
    let staged = |file: &str| spec.data_dir.join(format!("{file}.restoring"));
    for file in spec.files {
        let _ = fs::remove_file(staged(file));
        copy_private(&backup.join(file), &staged(file))?;
    }
    if let Err(e) = replace_database(spec, conn, &backup.join(DUMP)) {
        for file in spec.files {
            let _ = fs::remove_file(staged(file));
        }
        return Err(e);
    }
    for file in spec.files {
        let path = spec.data_dir.join(file);
        if path.exists() {
            let to = aside.join(file);
            if let Some(parent) = to.parent() {
                private_dir(parent)?;
            }
            fs::rename(&path, &to).map_err(io(&path))?;
        }
        fs::rename(staged(file), &path).map_err(io(&path))?;
    }
    // What was replaced is a backup itself, so going back is the same command (it isn't
    // one when some file didn't exist before, e.g. on a new server).
    if spec.files.iter().all(|f| aside.join(f).is_file()) {
        write_manifest(spec, &aside)?;
    }
    for file in spec.files {
        // The file and the directories leading to it (e.g. ca/, created on a new server).
        let mut path = spec.data_dir.to_path_buf();
        for part in Path::new(file).components() {
            path.push(part);
            give_to_data_owner(spec.data_dir, &path)?;
        }
    }
    give_to_data_owner(spec.data_dir, &aside)?;
    Ok(aside)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_are_utc_and_sortable() {
        assert_eq!(stamp(0), "19700101T000000Z");
        assert_eq!(stamp(1_764_547_200), "20251201T000000Z");
        assert_eq!(stamp(951_782_400), "20000229T000000Z");
    }

    #[test]
    fn passwords_go_to_the_environment_not_the_command_line() {
        assert_eq!(
            split_password("postgres://app:p%40ss@db:5432/x?sslmode=require"),
            ("postgres://app@db:5432/x?sslmode=require".into(), Some("p@ss".into()))
        );
        assert_eq!(
            split_password("postgres:///halite_id?host=/run/postgresql"),
            ("postgres:///halite_id?host=/run/postgresql".into(), None)
        );
    }
}
