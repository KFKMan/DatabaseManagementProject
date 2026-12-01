//! Route for `/api/currencies` — the ISO-4217 reference table.
//! All through the service layer.

use crate::dto::*;
use crate::error::ApiResult;
use crate::state::AppState;
use axum::{extract::State, routing::get, Json, Router};

/// Build the `/api/currencies` sub-router.
pub fn router() -> Router<AppState> {
    Router::new().route("/", get(list_currencies))
}

/// GET /api/currencies — every currency ordered by ISO code.
#[utoipa::path(
    get, path = "/api/currencies", tag = "Currencies",
    responses(
        (status = 200, description = "Currencies and their minor-unit scale", body = Vec<CurrencyDto>),
    )
)]
async fn list_currencies(State(state): State<AppState>) -> ApiResult<Json<Vec<CurrencyDto>>> {
    let currencies = state.services().currencies.list().await?;
    Ok(Json(currencies))
}
