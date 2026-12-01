//! ============================================================================
//! TechMart server binary — wires everything together.
//!
//! Boot sequence:
//!   1. Parse the command line, load `.env`, init tracing.
//!   2. Connect to SQLite (creating the file if needed) or PostgreSQL.
//!   3. Run the code-first migrations (tables + seed — requirements II & III).
//!   4. Serve the embedded UI, REST API and OpenAPI docs on `HOST:PORT`.
//!
//! The default bind address is `127.0.0.1:8080`: a standalone download is a
//! local application, so it is not reachable from the network and Windows
//! does not show a firewall prompt. Set `HOST=0.0.0.0` to share it on the LAN;
//! the container image does exactly that.
//!
//! The router itself lives in [`server::app`], so integration tests can drive
//! the exact same application without binding a port. This file only owns the
//! process-level concerns: configuration, logging and graceful shutdown.
//! ============================================================================

use std::io::Write;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};

use server::constants::{env, server as defaults};
use server::{app, db, docs, dto, service::Services, state::AppState};
use utoipa::OpenApi;

/// Exit status for an unknown command-line option (BSD `EX_USAGE`).
const EXIT_USAGE: i32 = 2;

const USAGE: &str = "\
TechMart standalone server

Usage: dbm-server [options]

Options:
  --open              open the UI in the default browser once it is listening
  --version, -V       print the version and exit
  --openapi           print the OpenAPI schema and exit (build-time helper)
  --help, -h          show this help

Environment:
  PORT                HTTP port (default 8080)
  HOST                bind address (default 127.0.0.1; use 0.0.0.0 for LAN)
  DATABASE_URL        sqlite://data/techmart.db?mode=rwc (default) or postgres://...
  DB_AUTO_MIGRATE     apply migrations on startup (default true)
  LOG_FILE            also write logs to this file (created if missing)
  RUST_LOG            log filter, e.g. info,tower_http=info";

/// Tracing writer that appends to a file, so a double-clicked release build
/// keeps a log after its console window closes.
#[derive(Clone)]
struct FileLogger(Arc<Mutex<std::fs::File>>);

impl Write for FileLogger {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .expect("log file mutex is not poisoned")
            .write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0
            .lock()
            .expect("log file mutex is not poisoned")
            .flush()
    }
}

/// Console logging by default; append to `LOG_FILE` when that variable is set.
fn init_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| defaults::DEFAULT_LOG_FILTER.into());

    match std::env::var(env::LOG_FILE) {
        Ok(path) if !path.trim().is_empty() => {
            let path = std::path::PathBuf::from(path);
            if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                let _ = std::fs::create_dir_all(parent);
            }
            let file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .unwrap_or_else(|error| panic!("cannot open LOG_FILE {}: {error}", path.display()));
            let writer = FileLogger(Arc::new(Mutex::new(file)));
            tracing_subscriber::fmt()
                .with_env_filter(filter)
                .with_ansi(false)
                .with_writer(move || writer.clone())
                .init();
            tracing::info!("Logging to {}", path.display());
        }
        _ => tracing_subscriber::fmt().with_env_filter(filter).init(),
    }
}

/// Best-effort "open this URL in the browser" for `--open`.
fn open_browser(url: &str) {
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = std::process::Command::new("cmd");
        // `start "" <url>` — the empty argument is the window title.
        command.args(["/C", "start", "", url]);
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg(url);
        command
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(url);
        command
    };

    match command.spawn() {
        Ok(_) => tracing::info!("Opened {url} in the default browser"),
        Err(error) => {
            tracing::warn!("Could not open a browser ({error}) — open {url} manually");
        }
    }
}

#[tokio::main]
async fn main() {
    // `--version` and `--help` answer before any file or port is touched.
    let mut open = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            // `--openapi` prints the schema and exits before touching the
            // database. The build step writes it to `frontend/openapi.json`,
            // and `docs::tests` fails if the committed copy drifts.
            "--openapi" => {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&docs::ApiDoc::openapi())
                        .expect("OpenAPI schema is serializable")
                );
                return;
            }
            "--open" => open = true,
            "--version" | "-V" => {
                println!("dbm-server {}", dto::version());
                return;
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return;
            }
            other => {
                eprintln!("unknown option: {other}\n\n{USAGE}");
                std::process::exit(EXIT_USAGE);
            }
        }
    }

    // Load `.env` from the backend crate or fall back to defaults.
    dotenvy::dotenv().ok();
    init_tracing();

    // ---- 1-2: database
    let config = db::DbConfig::from_env();
    let db = db::connect_and_prepare(&config)
        .await
        .expect("Failed to connect to the database (check DATABASE_URL)");
    if config.auto_migrate {
        db::migrate(&db).await.expect("Failed to apply migrations");
        tracing::info!("Database connected and migrations applied");
    } else {
        tracing::warn!("DB_AUTO_MIGRATE is disabled — using the existing schema");
    }

    let services = Services::new(db.clone());
    let app = app::build(AppState { db, services });

    let port: u16 = std::env::var(env::PORT)
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(defaults::DEFAULT_PORT);
    let host: IpAddr = match std::env::var(env::HOST) {
        Ok(raw) => raw.trim().parse().unwrap_or_else(|_| {
            panic!("HOST={raw} is not an IP address (try 127.0.0.1 or 0.0.0.0)")
        }),
        // Loopback by default: a downloaded executable is a local application.
        Err(_) => IpAddr::from(defaults::DEFAULT_HOST),
    };
    let addr = SocketAddr::new(host, port);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .unwrap_or_else(|error| panic!("Failed to bind {addr}: {error}"));
    let local = listener.local_addr().unwrap_or(addr);
    let browser_host = if local.ip().is_unspecified() {
        "localhost".to_string()
    } else {
        local.ip().to_string()
    };
    let url = format!("http://{browser_host}:{}", local.port());

    tracing::info!("TechMart {} listening on http://{local}", dto::version());
    tracing::info!("UI: {url} · API docs: {url}/docs · /redoc · /scalar");
    if open {
        open_browser(&url);
    }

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
