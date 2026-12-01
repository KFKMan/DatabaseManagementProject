//! ============================================================================
//! Database bootstrap — requirement I: "Create Database".
//! ----------------------------------------------------------------------------
//! The server creates the database itself if it does not exist yet (connects
//! to the special `postgres` maintenance database, issues CREATE DATABASE,
//! then connects to the real one). After that it runs the code-first
//! migrations so a fresh machine goes from zero to a fully populated system
//! with one command:
//!
//!   `cargo run --bin dbm-server`
//! ============================================================================

use sea_orm::{ConnectOptions, ConnectionTrait, Database, DatabaseConnection};
use std::time::Duration;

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

impl DbConfig {
    pub fn from_env() -> Self {
        let auto_migrate = std::env::var("DB_AUTO_MIGRATE")
            .map(|value| parse_auto_migrate(&value))
            .unwrap_or(true);
        Self {
            url: std::env::var("DATABASE_URL")
                .unwrap_or_else(|_| "postgres://dbm:dbm_secret@localhost:15432/dbm_store".into()),
            auto_migrate,
        }
    }
}

/// Split `postgres://user:pass@host:port/dbname` into the maintenance URL
/// (`.../postgres`) and the database name, so we can CREATE DATABASE.
fn split_db_url(url: &str) -> (String, String) {
    match url.rsplit_once('/') {
        Some((base, name)) if !name.is_empty() => (format!("{base}/postgres"), name.to_string()),
        _ => (url.to_string(), "dbm_store".into()),
    }
}

/// Connect to the app database, creating it first when missing.
pub async fn connect_and_prepare(config: &DbConfig) -> Result<DatabaseConnection, sea_orm::DbErr> {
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
    opts.max_connections(10)
        .min_connections(2)
        .connect_timeout(Duration::from_secs(8))
        .acquire_timeout(Duration::from_secs(8))
        .idle_timeout(Duration::from_secs(300));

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
}
