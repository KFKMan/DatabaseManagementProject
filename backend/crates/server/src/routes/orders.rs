//! Routes for `/api/orders` — the transactional heart of the store.
//! All through the service layer.

use crate::dto::*;
use crate::error::ApiResult;
use crate::extract::JsonBody;
use crate::response::Created;
use crate::state::AppState;
use axum::{
    extract::{Path, Query, State},
    routing::{delete, get, post},
    Json, Router,
};

/// Build the `/api/orders` sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_orders).post(create_order))
        .route("/{id}", get(get_order).delete(delete_order))
        .route("/{id}/status", post(update_order_status))
        .route("/bulk/status", post(bulk_update_status))
        .route("/bulk", delete(bulk_delete))
        .route("/create-data", get(get_create_data))
}

/// GET /api/orders — paged list with filters.
#[utoipa::path(
    get, path = "/api/orders", tag = "Orders",
    params(OrderQuery),
    responses(
        (status = 200, description = "Paged orders", body = Page<OrderDto>),
    )
)]
async fn list_orders(
    State(state): State<AppState>,
    Query(query): Query<OrderQuery>,
) -> ApiResult<Page<OrderDto>> {
    state.services().orders.list(query).await
}

/// GET /api/orders/{id} — full order detail with lines.
#[utoipa::path(
    get, path = "/api/orders/{id}", tag = "Orders",
    params(("id" = i32, Path, description = "Order id")),
    responses(
        (status = 200, description = "Found", body = OrderDetailDto),
        (status = 404, description = "Not found", body = crate::error::ProblemDetails),
    )
)]
async fn get_order(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> ApiResult<OrderDetailDto> {
    state.services().orders.get_detail(id).await
}

/// POST /api/orders — create an order in one transaction.
#[utoipa::path(
    post, path = "/api/orders", tag = "Orders",
    request_body = OrderInput,
    responses(
        (status = 201, description = "Created", body = OrderDetailDto),
        (status = 404, description = "Customer or product missing", body = crate::error::ProblemDetails),
        (status = 422, description = "Validation / stock failure", body = crate::error::ProblemDetails),
    )
)]
async fn create_order(
    State(state): State<AppState>,
    JsonBody(input): JsonBody<OrderInput>,
) -> ApiResult<Created<OrderDetailDto>> {
    let dto = state.services().orders.create(input).await?;
    Ok(Created(dto))
}

/// POST /api/orders/{id}/status — change only the status column.
#[utoipa::path(
    post, path = "/api/orders/{id}/status", tag = "Orders",
    params(("id" = i32, Path, description = "Order id")),
    request_body = OrderStatusInput,
    responses(
        (status = 200, description = "Status updated", body = OrderDetailDto),
        (status = 404, description = "Not found", body = crate::error::ProblemDetails),
        (status = 422, description = "Invalid status", body = crate::error::ProblemDetails),
    )
)]
async fn update_order_status(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    JsonBody(input): JsonBody<OrderStatusInput>,
) -> ApiResult<OrderDetailDto> {
    let status = crate::validate::order_status(&input.status)?;
    state.services().orders.update_status(id, status).await
}

/// POST /api/orders/bulk/status — bulk status update.
#[utoipa::path(
    post, path = "/api/orders/bulk/status", tag = "Orders",
    request_body = BulkStatusInput,
    responses(
        (status = 200, description = "Bulk result", body = crate::service::BulkResult),
    )
)]
async fn bulk_update_status(
    State(state): State<AppState>,
    JsonBody(input): JsonBody<BulkStatusInput>,
) -> ApiResult<Json<crate::service::BulkResult>> {
    let status = crate::validate::order_status(&input.status)?;
    let result = state
        .services()
        .orders
        .bulk_update_status(input.ids, status)
        .await?;
    Ok(Json(result))
}

/// DELETE /api/orders/bulk — bulk delete.
#[utoipa::path(
    delete, path = "/api/orders/bulk", tag = "Orders",
    request_body = BulkDeleteInput,
    responses(
        (status = 200, description = "Bulk result", body = crate::service::BulkResult),
    )
)]
async fn bulk_delete(
    State(state): State<AppState>,
    JsonBody(input): JsonBody<BulkDeleteInput>,
) -> ApiResult<Json<crate::service::BulkResult>> {
    let result = state.services().orders.bulk_delete(input.ids).await?;
    Ok(Json(result))
}

/// GET /api/orders/create-data — reference data for order creation wizard.
#[utoipa::path(
    get, path = "/api/orders/create-data", tag = "Orders",
    responses(
        (status = 200, description = "Create data", body = crate::service::OrderCreateData),
    )
)]
async fn get_create_data(
    State(state): State<AppState>,
) -> ApiResult<Json<crate::service::OrderCreateData>> {
    let data = state.services().orders.get_create_data().await?;
    Ok(Json(data))
}

/// DELETE /api/orders/{id} — delete with stock return.
#[utoipa::path(
    delete, path = "/api/orders/{id}", tag = "Orders",
    params(("id" = i32, Path, description = "Order id")),
    responses(
        (status = 200, description = "Deleted with its lines, stock returned", body = OkMessage),
        (status = 404, description = "Not found", body = crate::error::ProblemDetails),
    )
)]
async fn delete_order(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> ApiResult<Json<OkMessage>> {
    state.services().orders.delete(id).await?;
    Ok(Json(OkMessage {
        ok: true,
        message: "Order deleted — lines removed (CASCADE) and stock returned".into(),
    }))
}

// Additional DTOs for bulk operations
use serde::Deserialize;
use utoipa::ToSchema;

#[derive(Debug, Deserialize, ToSchema)]
pub struct BulkStatusInput {
    pub ids: Vec<i32>,
    #[schema(value_type = String)]
    pub status: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BulkDeleteInput {
    pub ids: Vec<i32>,
}
