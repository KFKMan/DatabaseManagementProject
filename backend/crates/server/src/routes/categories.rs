//! Routes for `/api/categories` — full CRUD with database-backed
//! uniqueness and delete protection. All reads go through the service layer.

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

/// Build the `/api/categories` sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_categories).post(create_category))
        .route(
            "/{id}",
            get(get_category)
                .put(update_category)
                .delete(delete_category),
        )
}

/// GET /api/categories — every category with its product count.
#[utoipa::path(
    get, path = "/api/categories", tag = "Categories",
    params(CategoryQuery),
    responses(
        (status = 200, description = "Paged categories", body = Page<CategoryDto>),
    )
)]
async fn list_categories(
    State(state): State<AppState>,
    Query(query): Query<CategoryQuery>,
) -> ApiResult<Page<CategoryDto>> {
    state.services().categories.list(query).await
}

/// GET /api/categories/{id} — one category with its product count.
#[utoipa::path(
    get, path = "/api/categories/{id}", tag = "Categories",
    params(("id" = i32, Path, description = "Category id")),
    responses(
        (status = 200, description = "Found", body = CategoryDto),
        (status = 404, description = "Not found", body = crate::error::ProblemDetails),
    )
)]
pub(crate) async fn get_category(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> ApiResult<CategoryDto> {
    state.services().categories.get(id).await
}

/// POST /api/categories — create one.
#[utoipa::path(
    post, path = "/api/categories", tag = "Categories",
    request_body = CategoryInput,
    responses(
        (status = 201, description = "Created", body = CategoryDto),
        (status = 409, description = "Name already used", body = crate::error::ProblemDetails),
        (status = 422, description = "Validation failed", body = crate::error::ProblemDetails),
    )
)]
async fn create_category(
    State(state): State<AppState>,
    JsonBody(input): JsonBody<CategoryInput>,
) -> ApiResult<Created<CategoryDto>> {
    let dto = state.services().categories.create(input).await?;
    Ok(Created(dto))
}

/// PUT /api/categories/{id} — full update.
#[utoipa::path(
    put, path = "/api/categories/{id}", tag = "Categories",
    params(("id" = i32, Path, description = "Category id")),
    request_body = CategoryInput,
    responses(
        (status = 200, description = "Updated", body = CategoryDto),
        (status = 404, description = "Not found", body = crate::error::ProblemDetails),
        (status = 409, description = "Name already used", body = crate::error::ProblemDetails),
        (status = 422, description = "Validation failed", body = crate::error::ProblemDetails),
    )
)]
async fn update_category(
    State(state): State<AppState>,
    Path(id): Path<i32>,
    JsonBody(input): JsonBody<CategoryInput>,
) -> ApiResult<CategoryDto> {
    state.services().categories.update(id, input).await
}

/// DELETE /api/categories/{id} — refused if products reference it.
#[utoipa::path(
    delete, path = "/api/categories/{id}", tag = "Categories",
    params(("id" = i32, Path, description = "Category id")),
    responses(
        (status = 200, description = "Deleted", body = OkMessage),
        (status = 404, description = "Not found", body = crate::error::ProblemDetails),
        (status = 409, description = "Category still has products", body = crate::error::ProblemDetails),
    )
)]
async fn delete_category(
    State(state): State<AppState>,
    Path(id): Path<i32>,
) -> ApiResult<Json<OkMessage>> {
    state.services().categories.delete(id).await?;
    Ok(Json(OkMessage {
        ok: true,
        message: messages::CATEGORY_DELETED.into(),
    }))
}
