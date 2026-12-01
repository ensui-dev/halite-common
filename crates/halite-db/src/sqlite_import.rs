//! The one-time copy of an app's old SQLite database into its new PostgreSQL database.
//!
//! The app's PostgreSQL migrations must already have created the same tables (same names,
//! same columns). Every listed table is copied in the given order (parents before the
//! tables that reference them), in one transaction, into empty tables only; row counts are
//! compared afterwards and identity sequences moved past the copied ids. A PostgreSQL
//! column missing in SQLite is allowed only if it has a default or is an identity (it
//! takes that). Columns are
//! converted by their PostgreSQL type: integers, text, `bytea` from blobs, `boolean` from
//! SQLite's 0/1, and `double precision`.
//!
//! Table names come from the app's own fixed list and column names from PostgreSQL's
//! catalogue, never from input, so building the statements from them is safe.

use std::collections::HashSet;
use std::path::Path;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{AssertSqlSafe, PgPool, Postgres, QueryBuilder, Row};

/// The import failed (nothing was written: the transaction is rolled back).
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// A database error.
    #[error("{0}")]
    Db(#[from] sqlx::Error),
    /// The two schemas or the data don't fit.
    #[error("{0}")]
    Mismatch(String),
}

/// Copies `tables` from the SQLite database at `sqlite` into `pg`. Returns each table
/// with its number of rows.
///
/// # Errors
/// [`ImportError::Mismatch`] if a table is missing or not empty in PostgreSQL, a column
/// is missing in SQLite, a type isn't supported, or the counts differ afterwards.
pub async fn import(sqlite: &Path, pg: &PgPool, tables: &[&str]) -> Result<Vec<(String, u64)>, ImportError> {
    let lite = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(SqliteConnectOptions::new().filename(sqlite).read_only(true))
        .await?;
    let mut tx = pg.begin().await?;
    let mut counts = Vec::new();
    for &table in tables {
        let all_columns: Vec<(String, String, String, bool)> = sqlx::query_as(
            "SELECT column_name::text, data_type::text, is_identity::text, \
             (column_default IS NOT NULL OR is_identity = 'YES') FROM information_schema.columns \
             WHERE table_schema = current_schema() AND table_name = $1 ORDER BY ordinal_position",
        )
        .bind(table)
        .fetch_all(&mut *tx)
        .await?;
        if all_columns.is_empty() {
            return Err(ImportError::Mismatch(format!("table {table} doesn't exist in PostgreSQL")));
        }
        let (existing,): (i64,) = sqlx::query_as(AssertSqlSafe(format!("SELECT count(*) FROM \"{table}\"")))
            .fetch_one(&mut *tx)
            .await?;
        if existing != 0 {
            return Err(ImportError::Mismatch(format!(
                "table {table} already has {existing} rows in PostgreSQL: import into a new, empty database"
            )));
        }
        let lite_columns: HashSet<String> =
            sqlx::query(AssertSqlSafe(format!("SELECT name FROM pragma_table_info('{table}')")))
                .fetch_all(&lite)
                .await?
                .iter()
                .map(|r| r.get::<String, _>(0))
                .collect();
        // Columns added with the move (e.g. an id SQLite kept as its hidden rowid) are left to
        // their default; any other column must exist on both sides.
        if let Some((missing, ..)) =
            all_columns.iter().find(|(c, _, _, default)| !lite_columns.contains(c) && !default)
        {
            return Err(ImportError::Mismatch(format!("column {table}.{missing} doesn't exist in SQLite")));
        }
        let identities: Vec<String> = all_columns
            .iter()
            .filter(|(_, _, identity, _)| identity == "YES")
            .map(|(c, ..)| c.clone())
            .collect();
        let columns: Vec<(String, String, String)> = all_columns
            .into_iter()
            .filter(|(c, ..)| lite_columns.contains(c))
            .map(|(c, t, i, _)| (c, t, i))
            .collect();
        let list = columns.iter().map(|(c, _, _)| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
        let rows =
            sqlx::query(AssertSqlSafe(format!("SELECT {list} FROM \"{table}\""))).fetch_all(&lite).await?;
        for row in &rows {
            insert_row(&mut tx, table, &list, &columns, row).await?;
        }
        for name in &identities {
            sqlx::query(AssertSqlSafe(format!(
                "SELECT setval(pg_get_serial_sequence('\"{table}\"', '{name}'), coalesce((SELECT max(\"{name}\") FROM \"{table}\"), 0) + 1, false)"
            )))
            .execute(&mut *tx)
            .await?;
        }
        let (copied,): (i64,) = sqlx::query_as(AssertSqlSafe(format!("SELECT count(*) FROM \"{table}\"")))
            .fetch_one(&mut *tx)
            .await?;
        if usize::try_from(copied).ok() != Some(rows.len()) {
            return Err(ImportError::Mismatch(format!(
                "{table}: {} rows read but {copied} written",
                rows.len()
            )));
        }
        counts.push((table.to_owned(), rows.len() as u64));
    }
    tx.commit().await?;
    lite.close().await;
    Ok(counts)
}

/// Inserts one SQLite row, converting each value by its PostgreSQL column type.
async fn insert_row(
    tx: &mut sqlx::Transaction<'_, Postgres>,
    table: &str,
    list: &str,
    columns: &[(String, String, String)],
    row: &sqlx::sqlite::SqliteRow,
) -> Result<(), ImportError> {
    let mut q: QueryBuilder<Postgres> =
        QueryBuilder::new(format!("INSERT INTO \"{table}\" ({list}) VALUES ("));
    let mut values = q.separated(", ");
    for (i, (name, ty, _)) in columns.iter().enumerate() {
        match ty.as_str() {
            "bigint" | "integer" | "smallint" => {
                values.push_bind(row.try_get::<Option<i64>, _>(i)?);
            }
            "text" | "character varying" => {
                values.push_bind(row.try_get::<Option<String>, _>(i)?);
            }
            "bytea" => {
                values.push_bind(row.try_get::<Option<Vec<u8>>, _>(i)?);
            }
            "boolean" => {
                values.push_bind(row.try_get::<Option<i64>, _>(i)?.map(|v| v != 0));
            }
            "double precision" | "real" => {
                values.push_bind(row.try_get::<Option<f64>, _>(i)?);
            }
            other => {
                return Err(ImportError::Mismatch(format!(
                    "column {table}.{name} has type {other}, which the import doesn't convert"
                )));
            }
        }
    }
    q.push(")");
    q.build().execute(&mut **tx).await?;
    Ok(())
}
