//! Standalone binary so the database can be (re)created without running the
//! API server:
//!
//!   `DATABASE_URL=postgres://... cargo run --bin dbm-migrate`
//!
//! Useful during the demo: `down` + `up` gives a factory-reset database.

use migration::Migrator;
use sea_orm_migration::MigratorTrait;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://dbm:dbm_secret@localhost:15432/dbm_store".to_string());

    // Connect — requirement I: the database must exist. When it does not, the
    // server binary creates it first (`server/src/db.rs`).
    let db = sea_orm::Database::connect(&database_url).await?;
    println!("Connected to {database_url}");

    // Bring the schema + seed data up to date (requirements II, III).
    Migrator::up(&db, None).await?;
    println!("Migrations applied: database ready.");

    Ok(())
}
