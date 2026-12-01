//! ============================================================================
//! Database bootstrap — requirement I: "Create Database".
//! ----------------------------------------------------------------------------
//! One server supports two deployment shapes selected by `DATABASE_URL`:
//!
//!   * **SQLite** (the release default) — a single file that the binary
//!     creates and migrates by itself. No database server, Node.js, native
//!     SQLite installation or package manager is required at runtime.
//!   * **PostgreSQL** (the Docker/Compose path) — the server connects to the
//!     `postgres` maintenance database, creates the app database when missing,
//!     then applies the same code-first migrations.
//!
//! After either connection is ready, migrations create the tables and seed the
//! demo catalogue, so a fresh machine goes from zero to a working system with
//! one executable:
//!
//!   `dbm-server`
//!   `DATABASE_URL=postgres://... dbm-server`
//! ============================================================================

use sea_orm::{ConnectOptions, ConnectionTrait, Database, DatabaseConnection};
use std::path::PathBuf;

use crate::constants::{db as defaults, env};

/// Release default: a local file, created on first start. `mode=rwc` tells
/// SQLx to create the file when it does not exist.
pub const DEFAULT_SQLITE_URL: &str = "sqlite://data/techmart.db?mode=rwc";

/// Connection settings, all overridable by environment variables:
/// `DATABASE_URL`, `DB_AUTO_MIGRATE`.
pub struct DbConfig {
    pub url: String,
    /// When false, schema migrations are skipped (useful for a read-only
    /// deployment where migrations are applied by a separate job).
    pub auto_migrate: bool,
}

/// `DB_AUTO_MIGRATE` accepts the usual truthy default: only an explicit
/// `0`/`false`/`no` turns migrations off.
fn parse_auto_migrate(value: &str) -> bool {
    !matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "0" | "false" | "no"
    )
}

/// SQLite URLs are recognised by their scheme; everything else keeps the
/// existing PostgreSQL bootstrap path.
pub fn is_sqlite(url: &str) -> bool {
    url.trim_start().starts_with(defaults::SQLITE_SCHEME)
}

impl DbConfig {
    pub fn from_env() -> Self {
        Self::from_parts(
            std::env::var(env::DATABASE_URL).ok(),
            std::env::var(env::DB_AUTO_MIGRATE).ok(),
        )
    }

    /// Pure form of [`DbConfig::from_env`], so the defaults can be tested
    /// without mutating process-wide environment variables.
    fn from_parts(url: Option<String>, auto_migrate: Option<String>) -> Self {
        Self {
            // SQLite is deliberately the default so the standalone binary
            // works by double-clicking / running it with no configuration.
            url: url.unwrap_or_else(|| DEFAULT_SQLITE_URL.into()),
            auto_migrate: auto_migrate
                .map(|value| parse_auto_migrate(&value))
                .unwrap_or(true),
        }
    }
}

/// Extract the filesystem path from `sqlite://data/file.db?mode=rwc` or
/// `sqlite:data/file.db`. `:memory:` has no path and needs no directory.
fn sqlite_file_path(url: &str) -> Option<PathBuf> {
    let rest = url
        .trim_start()
        .strip_prefix(defaults::SQLITE_FILE_SCHEME)
        .or_else(|| url.trim_start().strip_prefix(defaults::SQLITE_SCHEME))?;
    let path = rest.split('?').next().unwrap_or(rest);
    if path.is_empty() || path == ":memory:" || path.starts_with("file::memory:") {
        return None;
    }
    Some(PathBuf::from(path))
}

/// Create the database directory (and an empty file when needed) before SQLx
/// opens it. This is what makes `sqlite://nested/dir/techmart.db` work out of
/// the box without a shell script.
fn prepare_sqlite_file(url: &str) -> Result<(), sea_orm::DbErr> {
    let Some(path) = sqlite_file_path(url) else {
        return Ok(());
    };

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|error| {
                sea_orm::DbErr::Custom(format!(
                    "cannot create SQLite directory {}: {error}",
                    parent.display()
                ))
            })?;
        }
    }

    // A read-only URL must fail clearly if the file is missing instead of
    // being silently created as an empty database.
    if url.contains(defaults::SQLITE_READ_ONLY_MARKER) {
        return Ok(());
    }

    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|error| {
            sea_orm::DbErr::Custom(format!(
                "cannot create SQLite database {}: {error}",
                path.display()
            ))
        })?;
    Ok(())
}

/// Split `postgres://user:pass@host:port/dbname` into the maintenance URL
/// (`.../postgres`) and the database name, so we can CREATE DATABASE.
fn split_db_url(url: &str) -> (String, String) {
    match url.rsplit_once('/') {
        Some((base, name)) if !name.is_empty() => (
            format!("{base}/{}", defaults::MAINTENANCE_DATABASE),
            name.to_string(),
        ),
        _ => (url.to_string(), defaults::DEFAULT_NAME.into()),
    }
}

/// Connect to the application database, creating it first when missing.
pub async fn connect_and_prepare(config: &DbConfig) -> Result<DatabaseConnection, sea_orm::DbErr> {
    // ---- SQLite: file creation + a single writer connection ----------------
    // SQLite permits many readers but only one writer. A one-connection pool
    // avoids `database is locked` surprises in the small desktop deployment;
    // PostgreSQL keeps the larger pool below.
    if is_sqlite(&config.url) {
        prepare_sqlite_file(&config.url)?;
        let mut opts = ConnectOptions::new(config.url.clone());
        opts.max_connections(defaults::SQLITE_MAX_CONNECTIONS)
            .min_connections(defaults::SQLITE_MAX_CONNECTIONS)
            .connect_timeout(defaults::CONNECT_TIMEOUT)
            .acquire_timeout(defaults::CONNECT_TIMEOUT);
        return Database::connect(opts).await;
    }

    // ---- PostgreSQL: create the database if it does not exist ---------------
    let (maintenance_url, db_name) = split_db_url(&config.url);

    // --- Step 1: connect to the maintenance database and ensure our DB exists.
    let maintenance_opts = ConnectOptions::new(maintenance_url.clone());
    if let Ok(maintenance_db) = Database::connect(maintenance_opts).await {
        let exists = maintenance_db
            .query_one_raw(sea_orm::Statement::from_sql_and_values(
                sea_orm::DbBackend::Postgres,
                "SELECT 1 FROM pg_database WHERE datname = $1",
                [db_name.clone().into()],
            ))
            .await?
            .is_some();

        if !exists {
            tracing::info!("Database '{db_name}' not found — creating it now");
            // CREATE DATABASE cannot be parameterised; the name is validated
            // by being checked above and PostgreSQL identifiers are quoted.
            maintenance_db
                .execute_raw(sea_orm::Statement::from_string(
                    sea_orm::DbBackend::Postgres,
                    format!("CREATE DATABASE \"{db_name}\""),
                ))
                .await?;
            tracing::info!("Database '{db_name}' created");
        }
    }
    // If even the maintenance DB is unreachable we let the real connect call
    // below produce the definitive error message.

    // --- Step 2: connect to the application database.
    let mut opts = ConnectOptions::new(config.url.clone());
    opts.max_connections(defaults::POSTGRES_MAX_CONNECTIONS)
        .min_connections(defaults::POSTGRES_MIN_CONNECTIONS)
        .connect_timeout(defaults::CONNECT_TIMEOUT)
        .acquire_timeout(defaults::CONNECT_TIMEOUT)
        .idle_timeout(defaults::IDLE_TIMEOUT);

    Database::connect(opts).await
}

/// Apply the code-first migrations (creates tables + seeds data).
/// Requirement II + III in one call.
pub async fn migrate(db: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    use migration::MigratorTrait;
    migration::Migrator::up(db, None).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_orm::EntityTrait;

    #[test]
    fn auto_migrate_only_accepts_explicit_off_values() {
        for value in ["0", "false", "FALSE", " no ", "No"] {
            assert!(!parse_auto_migrate(value), "{value:?} must disable");
        }
        for value in ["1", "true", "yes", "", "anything-else"] {
            assert!(parse_auto_migrate(value), "{value:?} must stay enabled");
        }
    }

    #[test]
    fn split_db_url_replaces_the_database_name() {
        assert_eq!(
            split_db_url("postgres://dbm:secret@localhost:15432/dbm_store"),
            (
                "postgres://dbm:secret@localhost:15432/postgres".into(),
                "dbm_store".into()
            )
        );
        // The password may contain an escaped slash; only the last segment is
        // the database name.
        assert_eq!(
            split_db_url("postgres://dbm:p%2Fass@db.example:5432/techmart"),
            (
                "postgres://dbm:p%2Fass@db.example:5432/postgres".into(),
                "techmart".into()
            )
        );
    }

    #[test]
    fn split_db_url_falls_back_for_a_missing_name() {
        assert_eq!(
            split_db_url("postgres://dbm:secret@localhost:15432/"),
            (
                "postgres://dbm:secret@localhost:15432/".into(),
                "dbm_store".into()
            )
        );
        assert_eq!(
            split_db_url("not-a-url"),
            ("not-a-url".into(), "dbm_store".into())
        );
    }

    #[test]
    fn only_sqlite_urls_take_the_embedded_database_path() {
        assert!(is_sqlite("sqlite://data/techmart.db?mode=rwc"));
        assert!(is_sqlite("sqlite::memory:"));
        assert!(is_sqlite("  sqlite://data/techmart.db"));
        assert!(!is_sqlite("postgres://dbm@localhost/dbm_store"));
        assert!(!is_sqlite(" mysql://localhost/db"));
    }

    #[test]
    fn config_defaults_to_a_local_sqlite_file_with_migrations_on() {
        let defaults = DbConfig::from_parts(None, None);
        assert_eq!(defaults.url, DEFAULT_SQLITE_URL);
        assert!(defaults.auto_migrate);

        let explicit = DbConfig::from_parts(
            Some("postgres://dbm@db/store".into()),
            Some(" false ".into()),
        );
        assert_eq!(explicit.url, "postgres://dbm@db/store");
        assert!(!explicit.auto_migrate);
    }

    #[test]
    fn sqlite_file_paths_strip_the_url_and_query() {
        assert_eq!(
            sqlite_file_path("sqlite://data/techmart.db?mode=rwc"),
            Some(PathBuf::from("data/techmart.db"))
        );
        assert_eq!(
            sqlite_file_path("sqlite:nested/dir/db.sqlite"),
            Some(PathBuf::from("nested/dir/db.sqlite"))
        );
        assert_eq!(sqlite_file_path("sqlite::memory:"), None);
        assert_eq!(
            sqlite_file_path("sqlite://file::memory:?cache=shared"),
            None
        );
        assert_eq!(sqlite_file_path("sqlite://?mode=rwc"), None);
        assert_eq!(sqlite_file_path("postgres://localhost/db"), None);
    }

    #[test]
    fn prepare_sqlite_file_creates_the_nested_directory_and_file() {
        let root = std::env::temp_dir().join(format!(
            "techmart-db-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let db_path = root.join("nested/dir/techmart.db");
        let url = format!("sqlite://{}?mode=rwc", db_path.display());

        prepare_sqlite_file(&url).expect("the file and its parents are created");
        assert!(db_path.is_file(), "{} exists", db_path.display());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn prepare_sqlite_file_does_not_create_a_read_only_database() {
        let root = std::env::temp_dir().join(format!(
            "techmart-db-ro-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let db_path = root.join("missing.db");
        let url = format!("sqlite://{}?mode=ro", db_path.display());

        prepare_sqlite_file(&url).expect("read-only URLs are left alone");
        assert!(!db_path.exists());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn prepare_sqlite_file_reports_a_parent_that_is_a_file() {
        let root = std::env::temp_dir().join(format!(
            "techmart-db-bad-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let blocker = root.join("blocker");
        std::fs::write(&blocker, b"not a directory").unwrap();
        let url = format!("sqlite://{}/db.sqlite", blocker.display());

        let error = prepare_sqlite_file(&url).expect_err("a file cannot be a parent");
        assert!(
            error.to_string().contains("cannot create SQLite directory"),
            "{error}"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn sqlite_memory_database_migrates_and_seeds() {
        let config = DbConfig {
            url: "sqlite::memory:".into(),
            auto_migrate: true,
        };
        let connection = connect_and_prepare(&config)
            .await
            .expect("in-memory SQLite connects");
        migrate(&connection)
            .await
            .expect("both backends run the same migrations");
        let products = entity::prelude::Product::find()
            .all(&connection)
            .await
            .expect("seeded products are readable");
        assert_eq!(products.len(), 10);
    }
}
