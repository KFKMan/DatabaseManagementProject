//! Application state shared by every handler: database connection and services.

use crate::service::Services;
use sea_orm::DatabaseConnection;

/// Extracted in every handler as `State<AppState>`.
#[derive(Clone)]
pub struct AppState {
    pub db: DatabaseConnection,
    pub services: Services,
}
