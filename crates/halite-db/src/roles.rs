//! Who owns what in an app's database, so the audit log stays out of the app's reach.
//!
//! The app logs in as its own role (on a server: its system user, by peer authentication)
//! and owns its tables, but not the database, the `public` schema or the protected tables
//! (the audit log). Those belong to a second role that can't log in, the owner. The app
//! keeps `USAGE` and `CREATE` on the schema (its migrations create its tables) and only
//! `SELECT` and `INSERT` on the protected tables, so even a compromised app can't change,
//! empty or drop the audit log, switch its triggers off, or drop the schema or database.
//!
//! The SQL here is run by the PostgreSQL superuser (the installer pipes it into
//! `runuser -u postgres -- psql`): [`Roles::setup_sql`] before the first migration (roles,
//! database, schema), [`Roles::protect_sql`] after each run of migrations (the protected
//! tables and functions to the owner).

use std::fmt::Write as _;

/// The roles and protected objects of one app's database.
#[derive(Debug, Clone, Copy)]
pub struct Roles<'a> {
    /// The database (`halite_cicd`).
    pub database: &'a str,
    /// The role the app logs in as (`halite-cicd`).
    pub app: &'a str,
    /// The role owning the database, schema and protected objects (`halite_cicd_owner`).
    pub owner: &'a str,
    /// Tables only the owner may change (`audit_log`); the app may read and insert.
    pub protected_tables: &'a [&'a str],
    /// Functions owned by the owner (e.g. the audit log's trigger function), with their
    /// argument list: `audit_log_append_only()`.
    pub protected_functions: &'a [&'a str],
}

/// `name` as an SQL identifier, quoted.
#[must_use]
pub fn ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// `text` as an SQL string literal.
#[must_use]
pub fn literal(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// The owner role's conventional name for an app role: `halite-cicd` → `halite_cicd_owner`.
#[must_use]
pub fn owner_for(app: &str) -> String {
    format!("{}_owner", app.replace('-', "_"))
}

impl Roles<'_> {
    /// Idempotent SQL (for `psql`, connected to the `postgres` database): the two roles,
    /// the database owned by the owner, and the `public` schema owned by the owner with
    /// `USAGE` and `CREATE` for the app. Ends connected to the app's database.
    #[must_use]
    pub fn setup_sql(&self) -> String {
        let (app, owner, db) = (ident(self.app), ident(self.owner), ident(self.database));
        let mut sql = String::new();
        for (role, login) in [(self.owner, "NOLOGIN"), (self.app, "LOGIN")] {
            let _ = writeln!(
                sql,
                "SELECT 'CREATE ROLE {} {login}' WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = {})\\gexec",
                ident(role).replace('\'', "''"),
                literal(role)
            );
        }
        let _ = writeln!(
            sql,
            "SELECT 'CREATE DATABASE {} OWNER {}' WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname = {})\\gexec",
            db.replace('\'', "''"),
            owner.replace('\'', "''"),
            literal(self.database)
        );
        let _ = writeln!(sql, "ALTER DATABASE {db} OWNER TO {owner};");
        let _ = writeln!(sql, "\\connect {db}");
        let _ = writeln!(sql, "ALTER SCHEMA public OWNER TO {owner};");
        let _ = writeln!(sql, "GRANT USAGE, CREATE ON SCHEMA public TO {app};");
        sql
    }

    /// Idempotent SQL run inside the app's database after its migrations: the protected
    /// tables and functions go to the owner, and the app keeps reading and inserting.
    #[must_use]
    pub fn protect_sql(&self) -> String {
        let (app, owner) = (ident(self.app), ident(self.owner));
        let mut sql = String::new();
        // Qualified: after a restored dump, pg_dump has emptied the search_path.
        for table in self.protected_tables {
            let t = format!("public.{}", ident(table));
            let _ = writeln!(sql, "ALTER TABLE {t} OWNER TO {owner};");
            let _ = writeln!(sql, "REVOKE ALL ON {t} FROM {app};");
            let _ = writeln!(sql, "GRANT SELECT, INSERT ON {t} TO {app};");
        }
        // pg_dump, run as the app, reads the protected tables' identity sequences.
        let _ = writeln!(sql, "GRANT SELECT ON ALL SEQUENCES IN SCHEMA public TO {app};");
        for function in self.protected_functions {
            let _ = writeln!(sql, "ALTER FUNCTION public.{function} OWNER TO {owner};");
        }
        sql
    }

    /// [`Self::protect_sql`] preceded by a `\connect` to the app's database (for a `psql`
    /// started on another database).
    #[must_use]
    pub fn protect_script(&self) -> String {
        format!("\\connect {}\n{}", ident(self.database), self.protect_sql())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_quoted() {
        assert_eq!(ident("halite-cicd"), "\"halite-cicd\"");
        assert_eq!(ident("a\"b"), "\"a\"\"b\"");
        assert_eq!(literal("it's"), "'it''s'");
        assert_eq!(owner_for("halite-cicd"), "halite_cicd_owner");
    }
}
