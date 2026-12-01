//! ============================================================================
//! TechMart server binary — wires everything together.
//!
//! Boot sequence:
//!   1. Load `.env`, init tracing.
//!   2. Connect to PostgreSQL (creating the database if needed — requirement I).
//!   3. Run the code-first migrations (tables + seed — requirements II & III).
//!   4. Serve the REST API + OpenAPI docs on `0.0.0.0:8080`.
//!
//! The router itself lives in [`server::app`], so integration tests can drive
//! the exact same application without binding a port. This file only owns the
//! process-level concerns: configuration, logging and graceful shutdown.
//! ============================================================================

use server::{app, db, docs, service::Services, state::AppState};
use utoipa::OpenApi;

#[tokio::main]
async fn main() {
    // Load `.env` from the backend crate or fall back to defaults.
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,tower_http=info".into()),
        )
        .init();

    // `--openapi` prints the generated schema and exits before touching the
    // database. The build step writes it to `frontend/openapi.json`, and
    // `docs::tests` fails if the committed copy drifts.
    if std::env::args().any(|arg| arg == "--openapi") {
        println!(
            "{}",
            serde_json::to_string_pretty(&docs::ApiDoc::openapi())
                .expect("OpenAPI schema is serializable")
        );
        return;
    }

    // ---- 1-2: database
    let config = db::DbConfig::from_env();
    let db = db::connect_and_prepare(&config)
        .await
        .expect("Failed to connect to PostgreSQL (is the container running?)");
    if config.auto_migrate {
        db::migrate(&db).await.expect("Failed to apply migrations");
        tracing::info!("Database connected and migrations applied");
    } else {
        tracing::warn!("DB_AUTO_MIGRATE is disabled — using the existing schema");
    }

    let services = Services::new(db.clone());
    let app = app::build(AppState { db, services });

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let addr = std::net::SocketAddr::from(([0, 0, 0, 0], port));

    tracing::info!("TechMart API listening on http://{addr}");
    tracing::info!("API docs: http://localhost:{port}/docs · /redoc · /scalar");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind port");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("Server error");
    tracing::info!("Shutdown complete");
}

/// Wait for Ctrl-C or SIGTERM, then let axum drain in-flight requests.
async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl-C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("Shutdown signal received — draining in-flight requests");
}
