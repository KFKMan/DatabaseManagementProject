//! Route for `/api/dashboard` — the KPIs of the landing page, all through the service layer.

use crate::dto::*;
use crate::error::ApiResult;
use crate::state::AppState;

use axum::{extract::State, routing::get, Router};

/// Build the `/api/dashboard` sub-router.
pub fn router() -> Router<AppState> {
    Router::new().route("/", get(dashboard))
}

/// GET /api/dashboard — entity counts, revenue, low-stock warnings and the latest orders.
#[utoipa::path(
    get, path = "/api/dashboard", tag = "Dashboard",
    responses(
        (status = 200, description = "All KPIs", body = DashboardDto),
    )
)]
async fn dashboard(State(state): State<AppState>) -> ApiResult<DashboardDto> {
    state.services().analytics.get_dashboard().await
}
