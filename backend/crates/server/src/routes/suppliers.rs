//! Routes for `/api/suppliers` — full CRUD with validated contact fields,
//! all through the service layer.

use crate::constants::messages;
use crate::dto::*;
use crate::error::ApiResult;
use crate::extract::JsonBody;
use crate::response::Created;
use crate::state::AppState;
use axum::{
    extract::{Path, Query, State},
    routing::get,
    Json, Router,
};

/// Build the `/api/suppliers` sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_suppliers).post(create_supplier))
        .route(
            "/{id}",
            get(get_supplier)
                .put(update_supplier)
                .delete(delete_supplier),
        )
}

/// GET /api/suppliers — list with the number of delivered products.
#[utoipa::path(
    get, path = "/api/suppliers", tag = "Suppliers",
    params(SupplierQuery),
    responses(
        (status = 200, description = "Paged suppliers", body = Page<SupplierDto>),
    )
)]
async fn list_suppliers(
    State(state): State<AppState>,
    Query(query): Query<SupplierQuery>,
) -> ApiResult<Page<SupplierDto>> {
    state.services().suppliers.list(query).await
}

/// GET /api/suppliers/{id} — one supplier with its product count.
#[utoipa::path(
    get, path = "/api/suppliers/{id}", tag = "Suppliers",
    params(("id" = i32, Path, description = "Supplier id")),
    responses(
        (status = 200, description = "Found", body = SupplierDto),
        (status = 404, description = "Not found", body = crate::error::ProblemDetails),
    )
)]
pub(crate) async fn get_supplier(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> ApiResult<SupplierDto> {
    state.services().suppliers.get(id).await
}

/// POST /api/suppliers — create one.
#[utoipa::path(
    post, path = "/api/suppliers", tag = "Suppliers",
    request_body = SupplierInput,
    responses(
        (status = 201, description = "Created", body = SupplierDto),
        (status = 409, description = "Name or e-mail already used", body = crate::error::ProblemDetails),
        (status = 422, description = "Validation failed", body = crate::error::ProblemDetails),
    )
)]
async fn create_supplier(
    State(state): State<AppState>,
    JsonBody(input): JsonBody<SupplierInput>,
) -> ApiResult<Created<SupplierDto>> {
    let dto = state.services().suppliers.create(input).await?;
    Ok(Created(dto))
}

/// PUT /api/suppliers/{id} — full update.
#[utoipa::path(
    put, path = "/api/suppliers/{id}", tag = "Suppliers",
    params(("id" = i32, Path, description = "Supplier id")),
    request_body = SupplierInput,
    responses(
        (status = 200, description = "Updated", body = SupplierDto),
        (status = 404, description = "Not found", body = crate::error::ProblemDetails),
        (status = 409, description = "Name or e-mail already used", body = crate::error::ProblemDetails),
        (status = 422, description = "Validation failed", body = crate::error::ProblemDetails),
    )
)]
async fn update_supplier(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    JsonBody(input): JsonBody<SupplierInput>,
) -> ApiResult<SupplierDto> {
    state.services().suppliers.update(id, input).await
}

/// DELETE /api/suppliers/{id} — 409 while products still reference it.
#[utoipa::path(
    delete, path = "/api/suppliers/{id}", tag = "Suppliers",
    params(("id" = i32, Path, description = "Supplier id")),
    responses(
        (status = 200, description = "Deleted", body = OkMessage),
        (status = 404, description = "Not found", body = crate::error::ProblemDetails),
        (status = 409, description = "Supplier still delivers products", body = crate::error::ProblemDetails),
    )
)]
async fn delete_supplier(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> ApiResult<Json<OkMessage>> {
    state.services().suppliers.delete(id).await?;
    Ok(Json(OkMessage {
        ok: true,
        message: messages::SUPPLIER_DELETED.into(),
    }))
}
