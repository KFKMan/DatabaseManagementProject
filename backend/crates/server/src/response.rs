//! ============================================================================
//! Response layer — handlers return **plain typed values** and axum converts
//! them to JSON automatically.
//! ----------------------------------------------------------------------------
//! Axum requires the handler return type to implement `IntoResponse`. Instead
//! of wrapping every value in `Json(...)` by hand at every call site, the
//! whole catalogue of DTOs gets an `IntoResponse` implementation once, here.
//! A handler can then simply be written as
//!
//! ```ignore
//! async fn get_product(...) -> ApiResult<ProductDto> { ... Ok(dto) }
//! ```
//! and the response is `application/json` with the DTO serialized — no
//! manual conversion anywhere in the codebase.
//! ============================================================================

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use crate::dto::*;

/// `201 Created` wrapper.
///
/// Every `#[utoipa::path]` for a POST documents `201 Created`, so the handler
/// has to answer with that status — returning a bare DTO would send 200 and
/// make the published contract a lie. `Ok(Created(dto))` keeps the value
/// typed and the status correct in one step.
pub struct Created<T>(pub T);

impl<T: Serialize> IntoResponse for Created<T> {
    fn into_response(self) -> Response {
        (StatusCode::CREATED, axum::Json(self.0)).into_response()
    }
}

/// One-shot `IntoResponse` implementation for a list of concrete types.
macro_rules! impl_into_response {
    ($($t:ty),* $(,)?) => {
        $(
            impl IntoResponse for $t {
                fn into_response(self) -> Response {
                    axum::Json(self).into_response()
                }
            }
        )*
    };
}

// Every DTO that appears directly as an endpoint response body.
impl_into_response!(
    // wrappers
    OkMessage,
    // single-row DTOs
    CategoryDto,
    SupplierDto,
    ProductDto,
    CustomerDto,
    OrderDto,
    OrderItemDto,
    OrderDetailDto,
    DashboardDto,
    LowStockProduct,
    CategorySalesDto,
    TopCustomerDto,
    OrderSearchRowDto,
);

// The generic pagination envelope — implemented once for every item type.
impl<T: Serialize> IntoResponse for Page<T> {
    fn into_response(self) -> Response {
        axum::Json(self).into_response()
    }
}
