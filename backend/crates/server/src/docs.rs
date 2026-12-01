//! ============================================================================
//! OpenAPI documentation — utoipa collects every `#[utoipa::path]` macro into
//! a single OpenAPI 3.1 document, served at:
//!
//! - `/api/openapi.json` — machine-readable schema, used by the Svelte front-end
//!   code-generation pipeline. It is built once at startup, never per request.
//! - `/docs` — interactive Swagger UI (canonical, used in the report).
//! - `/redoc` — ReDoc, a three-panel read-only reference.
//! - `/scalar` — Scalar, a modern try-it-out client.
//!
//! ReDoc and Scalar load their JavaScript from `/api/docs/*.js`, where this
//! module serves committed, version-pinned bundles. Unlike the upstream crate
//! defaults, nothing is fetched from a CDN, so all three viewers work on an
//! offline demo machine.
//!
//! ============================================================================

use axum::http::{header, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use utoipa::OpenApi;
use utoipa_redoc::{Redoc, Servable as RedocServable};
use utoipa_scalar::{Scalar, Servable as ScalarServable};
use utoipa_swagger_ui::SwaggerUi;

use crate::constants::{cache, media};
use crate::dto::*;
use crate::error::ProblemDetails;

/// Version-pinned viewer bundles (see `assets/docs/README.md`).
static REDOC_JS: &[u8] = include_bytes!("../assets/docs/redoc.standalone.js");
static SCALAR_JS: &[u8] = include_bytes!("../assets/docs/scalar.standalone.js");
static REDOC_HTML: &str = include_str!("../assets/docs/redoc.html");
static SCALAR_HTML: &str = include_str!("../assets/docs/scalar.html");
pub const REDOC_ASSET_PATH: &str = "/api/docs/redoc-2.5.0.js";
pub const SCALAR_ASSET_PATH: &str = "/api/docs/scalar-1.78.1.js";

/// All documentation pages. The application merges this before applying its
/// middleware stack, and the UI tests can mount it without a database.
pub fn ui_router<S>() -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    Router::<S>::new()
        .merge(SwaggerUi::new("/docs").url("/api/openapi.json", ApiDoc::openapi()))
        .merge(Redoc::with_url("/redoc", ApiDoc::openapi()).custom_html(REDOC_HTML))
        .merge(
            Scalar::with_url("/scalar", ApiDoc::openapi())
                .custom_html(SCALAR_HTML)
                .title("TechMart API · Scalar"),
        )
}

/// The versioned JavaScript bundles referenced by the ReDoc and Scalar pages.
/// Mounted under `/api/docs` so the gateway's `/api/` proxy already covers them.
pub fn asset_router<S>() -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    Router::<S>::new()
        .route("/redoc-2.5.0.js", get(redoc_js))
        .route("/scalar-1.78.1.js", get(scalar_js))
}

async fn redoc_js() -> Response {
    javascript(REDOC_JS)
}

async fn scalar_js() -> Response {
    javascript(SCALAR_JS)
}

/// Immutable because the filename tracks the pinned version; gzip comes from
/// the application's `CompressionLayer`.
fn javascript(bytes: &'static [u8]) -> Response {
    (
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static(media::JAVASCRIPT),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static(cache::IMMUTABLE),
            ),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
        ],
        bytes,
    )
        .into_response()
}

#[derive(OpenApi)]
#[openapi(
    info(title = "TechMart Retail Information System API",
         version = "1.0.0",
         description = "REST API for the Database Management course project.\n\n\
                        A store information system backed by SQLite or PostgreSQL: categories, \
                        suppliers, products, customers, orders and order items. \
                        Every endpoint validates its input; constraint violations \
                        surface as HTTP 400/409 with a machine-readable error envelope.\n\n\
                        This document is rendered by Swagger UI (`/docs`), ReDoc (`/redoc`) \
                        and Scalar (`/scalar`); all three work offline.",
         contact(name = "TechMart Backend", email = "team@techmart.example"),
         license(name = "MIT")),
    // All documented operations — grouped by tag, which becomes the Swagger
    // UI navigation on the left.
    paths(
        crate::routes::health::health,
        crate::routes::health::ready,
        crate::routes::currencies::list_currencies,
        crate::routes::currencies::get_currency,
        crate::routes::currencies::get_base_currency,
        crate::routes::categories::list_categories,
        crate::routes::categories::get_category,
        crate::routes::categories::create_category,
        crate::routes::categories::update_category,
        crate::routes::categories::delete_category,
        crate::routes::suppliers::list_suppliers,
        crate::routes::suppliers::get_supplier,
        crate::routes::suppliers::create_supplier,
        crate::routes::suppliers::update_supplier,
        crate::routes::suppliers::delete_supplier,
        crate::routes::products::list_products,
        crate::routes::products::get_product,
        crate::routes::products::create_product,
        crate::routes::products::patch_product,
        crate::routes::products::delete_product,
        crate::routes::customers::list_customers,
        crate::routes::customers::get_customer,
        crate::routes::customers::list_customers_for_order,
        crate::routes::customers::create_customer,
        crate::routes::customers::patch_customer,
        crate::routes::customers::delete_customer,
        crate::routes::orders::list_orders,
        crate::routes::orders::get_order,
        crate::routes::orders::create_order,
        crate::routes::orders::update_order_status,
        crate::routes::orders::delete_order,
        crate::routes::dashboard::dashboard,
        crate::routes::reports::sales_by_category,
        crate::routes::reports::top_customers,
        crate::routes::reports::search_orders,
        crate::routes::reports::export_csv,
    ),
    // All documented schemas — DTOs plus the row types that appear in
    // responses. `Page<T>` is generic and instantiated for paged endpoints.
    components(schemas(
        ProblemDetails, OkMessage,
        Page<ProductDto>,
        CurrencyDto,
        CategoryDto, CategoryInput,
        SupplierDto, SupplierInput,
        ProductDto, ProductInput, ProductPatch, ProductQuery,
        CustomerDto, CustomerInput, CustomerPatch, CustomerQuery,
        OrderItemInput, OrderInput, OrderDto, OrderItemDto, OrderDetailDto,
        OrderQuery, OrderStatusInput,
        DashboardDto, LowStockProduct,
        CategorySalesDto, TopCustomerDto, OrderSearchRowDto, OrderSearchQuery,
    )),
    tags(
        (name = "Currencies", description = "ISO-4217 currencies and their minor-unit scale"),
        (name = "Categories", description = "Product families (Dairy, Electronics, ...)"),
        (name = "Suppliers", description = "Companies delivering goods to the store"),
        (name = "Products", description = "Items on sale with stock and pricing"),
        (name = "Customers", description = "Registered shoppers"),
        (name = "Orders", description = "Purchases: header + lines, transactional creation"),
        (name = "Dashboard", description = "Aggregated KPIs for the landing page"),
        (name = "Reports", description = "Multi-table JOIN reports and search"),
    )
)]
pub struct ApiDoc;

/// The schema is generated **once per build** (`cargo run -- --openapi`) and
/// committed to `frontend/openapi.json`; the process serves that single
/// in-memory document. This test is the guard that keeps the committed copy
/// identical to the Rust handlers, so the typed client can never be stale.
#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{to_bytes, Body, Bytes};
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    #[test]
    fn openapi_snapshot_is_up_to_date() {
        let generated: serde_json::Value =
            serde_json::to_value(ApiDoc::openapi()).expect("the OpenAPI document is serializable");
        // Read at runtime rather than with `include_str!`: the file lives one
        // workspace above the backend. Compile-time inclusion made the crate
        // impossible to build in cargo-mutants' temporary workspace copy.
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../frontend/openapi.json");
        let raw = match std::fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                eprintln!(
                    "skipping OpenAPI snapshot: {} is not in this tree",
                    path.display()
                );
                return;
            }
            Err(error) => panic!("failed to read {}: {error}", path.display()),
        };
        let committed: serde_json::Value =
            serde_json::from_str(&raw).expect("frontend/openapi.json is valid JSON");
        assert_eq!(
            committed, generated,
            "frontend/openapi.json is stale — run `deno task api:generate` in frontend/"
        );
    }

    /// The CSV handler is easy to forget in the `paths(...)` list because it
    /// returns a plain string instead of a JSON DTO; this guard keeps the
    /// endpoint visible in Swagger and in the generated typed client.
    #[test]
    fn csv_export_is_documented() {
        let schema = serde_json::to_value(ApiDoc::openapi()).unwrap();
        assert!(
            schema["paths"]["/api/reports/export-csv"].is_object(),
            "the CSV export must be part of the OpenAPI document"
        );
    }

    #[test]
    fn every_money_schema_documents_minor_units() {
        let schema = serde_json::to_value(ApiDoc::openapi()).unwrap();
        let product = &schema["components"]["schemas"]["ProductDto"]["properties"];
        assert!(product["price_minor"].is_object());
        assert!(product["minor_unit"].is_object());
        assert!(product["currency"].is_object());
    }

    async fn get(app: &Router, path: &str) -> (StatusCode, axum::http::HeaderMap, Bytes) {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(path)
                    .body(Body::empty())
                    .expect("valid request"),
            )
            .await
            .expect("router responds");
        let status = response.status();
        let headers = response.headers().clone();
        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("body is collectable");
        (status, headers, body)
    }

    /// Swagger, ReDoc and Scalar must all be served from this process. The
    /// no-CDN assertion is what keeps the offline demo promise honest.
    #[tokio::test]
    async fn all_three_documentation_views_are_self_contained() {
        let app = ui_router::<()>();

        // The Swagger router canonicalises /docs to /docs/.
        let (status, headers, _) = get(&app, "/docs").await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        assert_eq!(
            headers
                .get(header::LOCATION)
                .and_then(|value| value.to_str().ok()),
            Some("/docs/")
        );

        let views = [
            ("/docs/", "swagger"),
            ("/redoc", REDOC_ASSET_PATH),
            ("/scalar", SCALAR_ASSET_PATH),
        ];

        for (path, marker) in views {
            let (status, headers, body) = get(&app, path).await;
            assert_eq!(status, StatusCode::OK, "{path} is served");
            let content_type = headers
                .get(header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .unwrap_or_default();
            assert!(
                content_type.starts_with("text/html"),
                "{path} is HTML, got {content_type}"
            );
            let html = String::from_utf8_lossy(&body).to_lowercase();
            assert!(
                html.contains(&marker.to_lowercase()),
                "{path} does not contain {marker}"
            );
            assert!(
                !html.contains("cdn."),
                "{path} still loads an asset from a CDN"
            );
        }
    }

    #[tokio::test]
    async fn viewer_bundles_are_served_with_immutable_cache_headers() {
        let app = ui_router::<()>().nest("/api/docs", asset_router::<()>());

        for path in [REDOC_ASSET_PATH, SCALAR_ASSET_PATH] {
            let (status, headers, body) = get(&app, path).await;
            assert_eq!(status, StatusCode::OK, "{path} is served");
            assert_eq!(
                headers
                    .get(header::CONTENT_TYPE)
                    .and_then(|value| value.to_str().ok()),
                Some("application/javascript; charset=utf-8")
            );
            assert!(
                headers
                    .get(header::CACHE_CONTROL)
                    .and_then(|value| value.to_str().ok())
                    .unwrap_or_default()
                    .contains("immutable"),
                "{path} is cacheable"
            );
            assert!(body.len() > 100_000, "{path} looks truncated");
        }
    }

    #[tokio::test]
    async fn openapi_json_is_served_next_to_the_views() {
        let app = ui_router::<()>();
        let (status, headers, body) = get(&app, "/api/openapi.json").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            headers
                .get(header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok()),
            Some("application/json")
        );
        let schema = String::from_utf8_lossy(&body);
        assert!(schema.contains("\"openapi\""));
        assert!(schema.contains("/api/products"));
    }
}
