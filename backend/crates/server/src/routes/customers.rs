//! Routes for `/api/customers` — CRUD with aggregates. Deleting a customer
//! cascades to their orders AND order items in one shot (requirement VIII).
//! All through the service layer.

use crate::dto::*;
use crate::error::ApiResult;
use crate::extract::JsonBody;
use crate::response::Created;
use crate::state::AppState;
use axum::{
    extract::{Path, Query, State},
    routing::{get, patch},
    Json, Router,
};

/// Build the `/api/customers` sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_customers).post(create_customer))
        .route("/{id}", patch(patch_customer).delete(delete_customer))
}

/// GET /api/customers — search across customers with order aggregates.
#[utoipa::path(
    get, path = "/api/customers", tag = "Customers",
    params(CustomerQuery),
    responses(
        (status = 200, description = "Paged customers", body = Page<CustomerDto>),
    )
)]
async fn list_customers(
    State(state): State<AppState>,
    Query(query): Query<CustomerQuery>,
) -> ApiResult<Page<CustomerDto>> {
    state.services().customers.list(query).await
}

/// POST /api/customers — create.
#[utoipa::path(
    post, path = "/api/customers", tag = "Customers",
    request_body = CustomerInput,
    responses(
        (status = 201, description = "Created", body = CustomerDto),
        (status = 409, description = "E-mail already registered", body = crate::error::ProblemDetails),
        (status = 422, description = "Validation failed", body = crate::error::ProblemDetails),
    )
)]
async fn create_customer(
    State(state): State<AppState>,
    JsonBody(input): JsonBody<CustomerInput>,
) -> ApiResult<Created<CustomerDto>> {
    let dto = state.services().customers.create(input).await?;
    Ok(Created(dto))
}

/// PATCH /api/customers/{id} — partial update.
#[utoipa::path(
    patch, path = "/api/customers/{id}", tag = "Customers",
    params(("id" = i32, Path, description = "Customer id")),
    request_body = CustomerPatch,
    responses(
        (status = 200, description = "Updated", body = CustomerDto),
        (status = 404, description = "Not found", body = crate::error::ProblemDetails),
        (status = 409, description = "E-mail already registered", body = crate::error::ProblemDetails),
        (status = 422, description = "Validation failed", body = crate::error::ProblemDetails),
    )
)]
async fn patch_customer(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    JsonBody(patch): JsonBody<CustomerPatch>,
) -> ApiResult<CustomerDto> {
    state.services().customers.update(id, patch).await
}

/// DELETE /api/customers/{id} — cascade delete.
#[utoipa::path(
    delete, path = "/api/customers/{id}", tag = "Customers",
    params(("id" = i32, Path, description = "Customer id")),
    responses(
        (status = 200, description = "Deleted with all orders", body = OkMessage),
        (status = 404, description = "Not found", body = crate::error::ProblemDetails),
    )
)]
async fn delete_customer(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> ApiResult<Json<OkMessage>> {
    state.services().customers.delete(id).await?;
    Ok(Json(OkMessage {
        ok: true,
        message: "Customer deleted — orders and order items removed in parallel (CASCADE)".into(),
    }))
}
