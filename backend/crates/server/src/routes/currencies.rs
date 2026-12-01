//! Routes for `/api/currencies` — the ISO-4217 reference table.
//! All through the service layer.

use crate::dto::*;
use crate::error::ApiResult;
use crate::state::AppState;
use axum::{
    extract::{Path, State},
    routing::get,
    Json, Router,
};

/// Build the `/api/currencies` sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_currencies))
        // Static routes must be registered before `{code}` so `/base` is not
        // mistaken for a currency code.
        .route("/base", get(get_base_currency))
        .route("/{code}", get(get_currency))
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

/// GET /api/currencies/base — the accounting currency.
#[utoipa::path(
    get, path = "/api/currencies/base", tag = "Currencies",
    responses(
        (status = 200, description = "The currency marked as base", body = CurrencyDto),
        (status = 404, description = "No base currency is configured", body = crate::error::ProblemDetails),
    )
)]
pub(crate) async fn get_base_currency(
    State(state): State<AppState>,
) -> ApiResult<Json<CurrencyDto>> {
    Ok(Json(state.services().currencies.get_base().await?))
}

/// GET /api/currencies/{code} — one ISO code, case-insensitive.
#[utoipa::path(
    get, path = "/api/currencies/{code}", tag = "Currencies",
    params(("code" = String, Path, description = "ISO-4217 code, e.g. TRY")),
    responses(
        (status = 200, description = "Currency metadata", body = CurrencyDto),
        (status = 404, description = "Unknown currency", body = crate::error::ProblemDetails),
    )
)]
pub(crate) async fn get_currency(
    State(state): State<AppState>,
    Path(code): Path<String>,
) -> ApiResult<Json<CurrencyDto>> {
    Ok(Json(state.services().currencies.get(&code).await?))
}
