//! Routes under `/api/reports` — the multi-table JOIN showcase
//! All through the service layer.

use crate::constants::{limits, media};
use crate::dto::*;
use crate::error::ApiResult;
use crate::state::AppState;
use axum::{
    extract::{Query, State},
    http::{header, HeaderValue},
    routing::get,
    Json, Router,
};

/// Build the `/api/reports` sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/sales-by-category", get(sales_by_category))
        .route("/top-customers", get(top_customers))
        .route("/search-orders", get(search_orders))
        .route("/export-csv", get(export_csv))
}

/// GET /api/reports/sales-by-category — units sold and revenue per category.
#[utoipa::path(
    get, path = "/api/reports/sales-by-category", tag = "Reports",
    responses(
        (status = 200, description = "Revenue per category", body = Vec<CategorySalesDto>),
    )
)]
async fn sales_by_category(
    State(state): State<AppState>,
) -> ApiResult<Json<Vec<CategorySalesDto>>> {
    let rows = state.services().analytics.sales_by_category().await?;
    Ok(Json(rows))
}

/// GET /api/reports/top-customers — the biggest spenders.
#[utoipa::path(
    get, path = "/api/reports/top-customers", tag = "Reports",
    responses(
        (status = 200, description = "Top customers by spend", body = Vec<TopCustomerDto>),
    )
)]
async fn top_customers(State(state): State<AppState>) -> ApiResult<Json<Vec<TopCustomerDto>>> {
    let rows = state
        .services()
        .analytics
        .top_customers(limits::TOP_CUSTOMERS)
        .await?;
    Ok(Json(rows))
}

/// GET /api/reports/search-orders — seven-table join search.
#[utoipa::path(
    get, path = "/api/reports/search-orders", tag = "Reports",
    params(OrderSearchQuery),
    responses(
        (status = 200, description = "Joined search result", body = Vec<OrderSearchRowDto>),
        (status = 422, description = "Invalid status filter", body = crate::error::ProblemDetails),
    )
)]
async fn search_orders(
    State(state): State<AppState>,
    Query(query): Query<OrderSearchQuery>,
) -> ApiResult<Json<Vec<OrderSearchRowDto>>> {
    let rows = state.services().analytics.order_search(query).await?;
    Ok(Json(rows))
}

/// GET /api/reports/export-csv — CSV export of search results.
///
/// The response is explicitly marked as a download: without these headers a
/// browser renders the CSV as plain text instead of handing it to a
/// spreadsheet application. The UTF-8 BOM makes Excel decode Turkish
/// characters correctly (it otherwise assumes the legacy ANSI code page).
#[utoipa::path(
    get, path = "/api/reports/export-csv", tag = "Reports",
    params(OrderSearchQuery),
    responses(
        (status = 200, description = "CSV export", body = String),
        (status = 422, description = "Invalid status filter", body = crate::error::ProblemDetails),
    )
)]
async fn export_csv(
    State(state): State<AppState>,
    Query(query): Query<OrderSearchQuery>,
) -> ApiResult<([(header::HeaderName, HeaderValue); 2], String)> {
    let csv = state.services().analytics.export_sales_csv(query).await?;
    let headers = [
        (header::CONTENT_TYPE, HeaderValue::from_static(media::CSV)),
        (
            header::CONTENT_DISPOSITION,
            HeaderValue::from_static(media::CSV_DISPOSITION),
        ),
    ];
    Ok((headers, format!("{}{csv}", crate::csv::BOM)))
}
