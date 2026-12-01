//! Routes for `/api/products` — the catalogue. Paginated search, detail
//! joins, partial updates and history-protected deletes — all via the service
//! layer.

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

/// Build the `/api/products` sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_products).post(create_product))
        .route(
            "/{id}",
            get(get_product).patch(patch_product).delete(delete_product),
        )
        .route("/filters", get(get_filter_options))
}

/// GET /api/products — paginated catalogue with category + supplier names.
#[utoipa::path(
    get, path = "/api/products", tag = "Products",
    params(ProductQuery),
    responses(
        (status = 200, description = "Paged catalogue", body = Page<ProductDto>),
    )
)]
async fn list_products(
    State(state): State<AppState>,
    Query(query): Query<ProductQuery>,
) -> ApiResult<Page<ProductDto>> {
    state.services().products.list(query).await
}

/// GET /api/products/{id} — one product, joined with category and supplier.
#[utoipa::path(
    get, path = "/api/products/{id}", tag = "Products",
    params(("id" = i32, Path, description = "Product id")),
    responses(
        (status = 200, description = "Found", body = ProductDto),
        (status = 404, description = "Not found", body = crate::error::ProblemDetails),
    )
)]
async fn get_product(State(state): State<AppState>, Path(id): Path<i32>) -> ApiResult<ProductDto> {
    state.services().products.get(id).await
}

/// GET /api/products/filters — filter options for the product page.
#[utoipa::path(
    get, path = "/api/products/filters", tag = "Products",
    responses(
        (status = 200, description = "Filter options", body = crate::service::FilterOptions),
    )
)]
async fn get_filter_options(
    State(state): State<AppState>,
) -> ApiResult<Json<crate::service::FilterOptions>> {
    let options = state.services().products.get_filter_options().await?;
    Ok(Json(options))
}

/// POST /api/products — create a product.
#[utoipa::path(
    post, path = "/api/products", tag = "Products",
    request_body = ProductInput,
    responses(
        (status = 201, description = "Created", body = ProductDto),
        (status = 409, description = "Barcode already exists", body = crate::error::ProblemDetails),
        (status = 422, description = "Validation failed", body = crate::error::ProblemDetails),
    )
)]
async fn create_product(
    State(state): State<AppState>,
    JsonBody(input): JsonBody<ProductInput>,
) -> ApiResult<Created<ProductDto>> {
    let dto = state.services().products.create(input).await?;
    Ok(Created(dto))
}

/// PATCH /api/products/{id} — partial update.
#[utoipa::path(
    patch, path = "/api/products/{id}", tag = "Products",
    params(("id" = i32, Path, description = "Product id")),
    request_body = ProductPatch,
    responses(
        (status = 200, description = "Updated", body = ProductDto),
        (status = 404, description = "Not found", body = crate::error::ProblemDetails),
        (status = 409, description = "Barcode already exists", body = crate::error::ProblemDetails),
        (status = 422, description = "Validation failed", body = crate::error::ProblemDetails),
    )
)]
async fn patch_product(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    JsonBody(patch): JsonBody<ProductPatch>,
) -> ApiResult<ProductDto> {
    state.services().products.update(id, patch).await
}

/// DELETE /api/products/{id} — refused while order lines reference the product.
#[utoipa::path(
    delete, path = "/api/products/{id}", tag = "Products",
    params(("id" = i32, Path, description = "Product id")),
    responses(
        (status = 200, description = "Deleted", body = OkMessage),
        (status = 404, description = "Not found", body = crate::error::ProblemDetails),
        (status = 409, description = "Product appears on an existing order", body = crate::error::ProblemDetails),
    )
)]
async fn delete_product(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> ApiResult<Json<OkMessage>> {
    state.services().products.delete(id).await?;
    Ok(Json(OkMessage {
        ok: true,
        message: messages::PRODUCT_DELETED.into(),
    }))
}
