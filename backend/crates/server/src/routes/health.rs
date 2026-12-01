//! Health and readiness endpoints — used by Docker, CI and the Svelte
//! connection badge.
//!
//! * `GET /api/health` is a **liveness** probe: it answers as long as the
//!   process is running, without touching the database.
//! * `GET /api/ready` is a **readiness** probe: it pings PostgreSQL, so an
//!   orchestrator can hold traffic back until the database answers.

use crate::constants::messages;
use crate::dto::{HealthMessage, OkMessage};
use crate::error::{ApiError, ApiResult, ProblemDetails};
use crate::state::AppState;
use axum::extract::State;
use axum::Json;

/// GET /api/health — liveness probe with a typed JSON body.
#[utoipa::path(
    get, path = "/api/health", tag = "Dashboard",
    responses((status = 200, description = "OK", body = HealthMessage))
)]
pub async fn health() -> Json<HealthMessage> {
    Json(HealthMessage {
        ok: true,
        message: messages::HEALTHY.into(),
        version: crate::dto::version(),
    })
}

/// GET /api/ready — readiness probe: the process is up AND the pool answers.
#[utoipa::path(
    get, path = "/api/ready", tag = "Dashboard",
    responses(
        (status = 200, description = "Database reachable", body = OkMessage),
        (status = 500, description = "Database unreachable", body = ProblemDetails),
    )
)]
pub async fn ready(State(state): State<AppState>) -> ApiResult<Json<OkMessage>> {
    state.db.ping().await.map_err(ApiError::Internal)?;
    Ok(Json(OkMessage {
        ok: true,
        message: messages::DATABASE_REACHABLE.into(),
    }))
}
