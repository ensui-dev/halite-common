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
    /// The database (`halite_deploy`).
    pub database: &'a str,
    /// The role the app logs in as (`halite-deploy`).
    pub app: &'a str,
    /// The role owning the database, schema and protected objects (`halite_deploy_owner`).
    pub owner: &'a str,
    /// Tables only the owner may change (`audit_log`); the app may read and insert.
    pub protected_tables: &'a [&'a str],
    /// Functions owned by the owner (e.g. the audit log's trigger function), with their
    /// argument list: `audit_log_append_only()`.
    pub protected_functions: &'a [&'a str],
    /// The app's own SQL (compiled in, so trusted) defining the protected functions and the
    /// triggers on the protected tables (e.g. `halite_audit::GUARD`). [`Roles::protect_sql`]
    /// recreates them from it, whatever a restored dump defined.
    pub guard_sql: &'a str,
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

/// The owner role's conventional name for an app role: `halite-deploy` → `halite_deploy_owner`.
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

    /// Idempotent SQL run by the superuser inside the app's database after its migrations
    /// (and after a restore loaded a dump as the app). The protected tables must be plain
    /// tables; every rule and trigger on them and the protected functions are dropped and
    /// recreated from [`Self::guard_sql`] (a dump could define a rule acting with the owner's
    /// rights, or a `SECURITY DEFINER` function); then they all go to the owner, the app keeps
    /// reading and inserting, and nobody else may call the functions.
    #[must_use]
    pub fn protect_sql(&self) -> String {
        let (app, owner) = (ident(self.app), ident(self.owner));
        let tables = self.protected_tables.iter().map(|t| literal(t)).collect::<Vec<_>>().join(", ");
        let mut sql = String::new();
        // Qualified, and pg_catalog first: after a restored dump, the search_path is empty
        // and the schema holds whatever the dump created.
        let _ = writeln!(sql, "SET search_path = pg_catalog, public;");
        let _ = writeln!(
            sql,
            "DO $$ BEGIN IF EXISTS (SELECT FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace \
             WHERE n.nspname = 'public' AND c.relname IN ({tables}) AND c.relkind <> 'r') \
             THEN RAISE EXCEPTION 'a protected table is not a plain table'; END IF; END $$;"
        );
        // A child table the app owns would add rows to the protected table's reads that the
        // app could delete later.
        let _ = writeln!(
            sql,
            "DO $$ BEGIN IF EXISTS (SELECT FROM pg_catalog.pg_inherits i JOIN pg_catalog.pg_class c \
             ON c.oid IN (i.inhrelid, i.inhparent) JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace \
             WHERE n.nspname = 'public' AND c.relname IN ({tables})) \
             THEN RAISE EXCEPTION 'a protected table has inheritance parents or children'; END IF; END $$;"
        );
        let _ = writeln!(
            sql,
            "SELECT pg_catalog.format('DROP RULE %I ON public.%I', rulename, tablename) FROM pg_catalog.pg_rules \
             WHERE schemaname = 'public' AND tablename IN ({tables})\\gexec"
        );
        let _ = writeln!(
            sql,
            "SELECT pg_catalog.format('DROP TRIGGER %I ON public.%I', t.tgname, c.relname) FROM pg_catalog.pg_trigger t \
             JOIN pg_catalog.pg_class c ON c.oid = t.tgrelid JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace \
             WHERE n.nspname = 'public' AND c.relname IN ({tables}) AND NOT t.tgisinternal\\gexec"
        );
        for function in self.protected_functions {
            let _ = writeln!(sql, "DROP FUNCTION IF EXISTS public.{function} CASCADE;");
        }
        let _ = writeln!(sql, "SET search_path = public, pg_catalog;");
        let _ = writeln!(sql, "{}", self.guard_sql.trim_end());
        let _ = writeln!(sql, "SET search_path = pg_catalog, public;");
        for table in self.protected_tables {
            let t = format!("public.{}", ident(table));
            let _ = writeln!(sql, "ALTER TABLE {t} OWNER TO {owner};");
            let _ = writeln!(sql, "REVOKE ALL ON {t} FROM PUBLIC, {app};");
            let _ = writeln!(sql, "GRANT SELECT, INSERT ON {t} TO {app};");
        }
        // Whatever else was granted on them (the app owned them while a dump loaded, and could
        // grant to other roles) goes; the owner's own entry stays.
        let _ = writeln!(
            sql,
            "SELECT pg_catalog.format('REVOKE ALL ON public.%I FROM %I', c.relname, r.rolname) \
             FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace \
             CROSS JOIN LATERAL pg_catalog.aclexplode(c.relacl) a JOIN pg_catalog.pg_roles r ON r.oid = a.grantee \
             WHERE n.nspname = 'public' AND a.grantee <> c.relowner AND (c.relname IN ({tables}) OR c.oid IN \
             (SELECT d.objid FROM pg_catalog.pg_depend d JOIN pg_catalog.pg_class t ON t.oid = d.refobjid \
             WHERE d.classid = 'pg_catalog.pg_class'::pg_catalog.regclass AND d.deptype IN ('a', 'i') AND t.relname IN ({tables})))\\gexec"
        );
        for table in self.protected_tables {
            let _ = writeln!(sql, "GRANT SELECT, INSERT ON public.{} TO {app};", ident(table));
        }
        // pg_dump, run as the app, reads the protected tables' identity sequences.
        let _ = writeln!(sql, "GRANT SELECT ON ALL SEQUENCES IN SCHEMA public TO {app};");
        for function in self.protected_functions {
            let _ = writeln!(sql, "ALTER FUNCTION public.{function} OWNER TO {owner};");
            // Triggers fire without EXECUTE; nobody needs to call it.
            let _ = writeln!(sql, "REVOKE ALL ON FUNCTION public.{function} FROM PUBLIC, {app};");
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
        assert_eq!(ident("halite-deploy"), "\"halite-deploy\"");
        assert_eq!(ident("a\"b"), "\"a\"\"b\"");
        assert_eq!(literal("it's"), "'it''s'");
        assert_eq!(owner_for("halite-deploy"), "halite_deploy_owner");
    }
}
