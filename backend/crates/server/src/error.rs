//! ============================================================================
//! Error handling — RFC 9457 "Problem Details for HTTP APIs".
//! ----------------------------------------------------------------------------
//! The API reports every failure in the **industry-standard format** defined
//! by RFC 9457 (successor of RFC 7807): a JSON document with the media type
//! `application/problem+json` and the standard members
//!
//!   * `type`     — a URI that identifies the error class,
//!   * `title`    — short human-readable summary (the canonical HTTP phrase),
//!   * `status`   — the HTTP status code,
//!   * `detail`   — human-readable explanation of THIS occurrence,
//!   * `instance` — the request path that produced the problem,
//!
//! plus one extension member for form fields:
//!   * `field`    — the input field the error belongs to (validation only).
//!
//! Example:
//! ```json
//! HTTP/1.1 422 Unprocessable Entity
//! Content-Type: application/problem+json
//! {
//!   "type": "https://techmart.example/problems/validation",
//!   "title": "Validation failed",
//!   "status": 422,
//!   "detail": "E-mail is not in a valid format",
//!   "instance": "/api/customers",
//!   "field": "email"
//! }
//! ```
//!
//! Database constraint violations (UNIQUE / CHECK / FOREIGN KEY) are mapped
//! to precise 400/409 problems instead of raw 500s — this is how the
//! "the form does not allow submission" requirement is enforced end-to-end.
//! ============================================================================

use axum::{
    body::{to_bytes, Body},
    extract::Request,
    http::{header, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use utoipa::ToSchema;

use crate::constants::{media, messages, problem as problem_kind};

/// Base URI for all problem types (RFC 9457 §4.2 — a relative URI is also
/// legal, an absolute one is friendlier for humans reading API docs).
pub const PROBLEMS_BASE: &str = "https://techmart.example/problems/";

/// Largest problem document the middleware will buffer. Validation details
/// are a sentence, so 64 KiB is already generous; anything larger is passed
/// through untouched instead of being copied into memory.
const PROBLEM_BODY_LIMIT: usize = 64 * 1024;

/// Context used when a `DbErr` is converted through `?` rather than through
/// a repository-specific `map_db_error` call.
const DEFAULT_DB_CONTEXT: &str = "database operation";

/// The RFC 9457 problem document.
#[derive(Debug, Serialize, ToSchema)]
pub struct ProblemDetails {
    /// URI identifying the problem class, e.g. `.../problems/validation`.
    #[serde(rename = "type")]
    pub type_uri: String,
    /// Canonical HTTP status phrase, e.g. "Unprocessable Entity".
    pub title: String,
    /// The HTTP status code.
    pub status: u16,
    /// Explanation of this specific occurrence.
    pub detail: String,
    /// Request path that produced the problem (RFC 9457 `instance`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    /// Extension member: which form field caused a validation problem.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}

/// All error variants the handlers can raise.
#[derive(Debug)]
pub enum ApiError {
    /// 404 — the requested row does not exist.
    NotFound(String),

    /// 422 — the client sent data that fails a validation rule. This is what
    /// makes an invalid form submission impossible (assignment point 3).
    Validation {
        message: String,
        /// Owning form field, when the failure can be pinned to one.
        field: Option<String>,
    },

    /// 415 — a body was sent without `Content-Type: application/json`.
    UnsupportedMediaType(String),

    /// 413 — the body exceeded the server's 256 KiB limit.
    PayloadTooLarge(String),

    /// 409 — conflict with existing data (duplicate e-mail, duplicate
    /// barcode, ...) or a RESTRICT foreign key on delete.
    Conflict(String),

    /// 400 — the request would violate a database CHECK constraint.
    CheckViolation(String),

    /// 405 — the path exists but this HTTP method is not supported.
    MethodNotAllowed(String),

    /// 500 — unexpected failure (bug or infrastructure problem).
    Internal(sea_orm::DbErr),
}

impl ApiError {
    /// 404 with the canonical `"<Entity> not found"` sentence.
    ///
    /// Every repository raises the same shape of message; naming the entity
    /// here keeps the wording consistent without repeating the literal.
    pub fn not_found(entity: &str) -> Self {
        ApiError::NotFound(format!("{entity} not found"))
    }

    /// Shorthand for a validation error tied to a form field.
    pub fn field_error(field: impl Into<String>, message: impl Into<String>) -> Self {
        let field = field.into();
        debug_assert!(!field.is_empty(), "a field problem needs a field name");
        ApiError::Validation {
            message: message.into(),
            field: Some(field),
        }
    }

    /// Shorthand for a general validation error (no specific field).
    pub fn general(message: impl Into<String>) -> Self {
        ApiError::Validation {
            message: message.into(),
            field: None,
        }
    }

    /// HTTP status for each variant.
    fn status(&self) -> StatusCode {
        match self {
            ApiError::NotFound(_) => StatusCode::NOT_FOUND,
            ApiError::Validation { .. } => StatusCode::UNPROCESSABLE_ENTITY,
            ApiError::Conflict(_) => StatusCode::CONFLICT,
            ApiError::CheckViolation(_) => StatusCode::BAD_REQUEST,
            ApiError::UnsupportedMediaType(_) => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            ApiError::PayloadTooLarge(_) => StatusCode::PAYLOAD_TOO_LARGE,
            ApiError::MethodNotAllowed(_) => StatusCode::METHOD_NOT_ALLOWED,
            ApiError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// Build the RFC 9457 document from the error.
    fn problem(&self) -> ProblemDetails {
        let status = self.status();
        let (type_uri, detail, field) = match self {
            ApiError::NotFound(msg) => (
                format!("{PROBLEMS_BASE}{}", problem_kind::NOT_FOUND),
                msg.clone(),
                None,
            ),
            ApiError::Validation { message, field } => (
                format!("{PROBLEMS_BASE}{}", problem_kind::VALIDATION),
                message.clone(),
                field.clone(),
            ),
            ApiError::UnsupportedMediaType(msg) => (
                format!("{PROBLEMS_BASE}{}", problem_kind::UNSUPPORTED_MEDIA_TYPE),
                msg.clone(),
                None,
            ),
            ApiError::PayloadTooLarge(msg) => (
                format!("{PROBLEMS_BASE}{}", problem_kind::PAYLOAD_TOO_LARGE),
                msg.clone(),
                None,
            ),
            ApiError::Conflict(msg) => (
                format!("{PROBLEMS_BASE}{}", problem_kind::CONFLICT),
                msg.clone(),
                None,
            ),
            ApiError::CheckViolation(msg) => (
                format!("{PROBLEMS_BASE}{}", problem_kind::CONSTRAINT_VIOLATION),
                msg.clone(),
                None,
            ),
            ApiError::MethodNotAllowed(msg) => (
                format!("{PROBLEMS_BASE}{}", problem_kind::METHOD_NOT_ALLOWED),
                msg.clone(),
                None,
            ),
            ApiError::Internal(err) => {
                // Full details go to the server log only — never leak them.
                tracing::error!("internal error: {err:?}");
                (
                    format!("{PROBLEMS_BASE}{}", problem_kind::INTERNAL),
                    messages::INTERNAL_SERVER_ERROR.to_string(),
                    None,
                )
            }
        };
        ProblemDetails {
            type_uri,
            title: status.canonical_reason().unwrap_or("Error").to_string(),
            status: status.as_u16(),
            detail,
            instance: None,
            field,
        }
    }
}

/// The bare detail sentence of the problem, without the HTTP wrapper.
///
/// Used where an error is embedded in another payload — the bulk endpoints
/// report `"Order #7: Order not found"` per failed id. Internal details are
/// never exposed; `problem()` logs them and returns the generic sentence.
impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.problem().detail)
    }
}

/// Database failures can be propagated with `?` and are translated into
/// validation, conflict or internal problems by `map_db_error`.
impl From<sea_orm::DbErr> for ApiError {
    fn from(err: sea_orm::DbErr) -> Self {
        map_db_error(err, DEFAULT_DB_CONTEXT)
    }
}

/// Turn the error into the `application/problem+json` response.
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status();
        let body = self.problem();
        (
            status,
            [(header::CONTENT_TYPE, media::PROBLEM_JSON)],
            Json(body),
        )
            .into_response()
    }
}

/// Convenience alias used by every handler.
pub type ApiResult<T> = Result<T, ApiError>;

/// Fill in the RFC 9457 `instance` member from the request path.
///
/// `ApiError::into_response` has no access to the incoming request, so this
/// middleware adds the missing member to every `application/problem+json`
/// body after the handler has run. The rest of the document is untouched.
pub async fn problem_instance(request: Request, next: Next) -> Response {
    let instance = request.uri().path().to_owned();
    let response = next.run(request).await;

    let is_problem = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with(media::PROBLEM_JSON));

    if !is_problem {
        return response;
    }

    let (mut parts, body) = response.into_parts();
    let bytes = match to_bytes(body, PROBLEM_BODY_LIMIT).await {
        Ok(bytes) => bytes,
        Err(_) => {
            let problem = ProblemDetails {
                type_uri: format!("{PROBLEMS_BASE}{}", problem_kind::INTERNAL),
                title: StatusCode::INTERNAL_SERVER_ERROR
                    .canonical_reason()
                    .unwrap_or("Error")
                    .to_owned(),
                status: StatusCode::INTERNAL_SERVER_ERROR.as_u16(),
                detail: messages::ERROR_BODY_UNREADABLE.into(),
                instance: Some(instance),
                field: None,
            };
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                [(header::CONTENT_TYPE, media::PROBLEM_JSON)],
                Json(problem),
            )
                .into_response();
        }
    };

    let mut value: serde_json::Value = match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        // If it is not JSON after all, pass the original bytes through.
        Err(_) => return Response::from_parts(parts, Body::from(bytes)),
    };

    if let Some(object) = value.as_object_mut() {
        object.insert("instance".into(), serde_json::Value::String(instance));
    }

    let body = serde_json::to_vec(&value).unwrap_or_default();
    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(media::PROBLEM_JSON),
    );
    Response::from_parts(parts, Body::from(body))
}

/// Translate SeaORM database errors into precise HTTP problems. This mapping
/// is what the assignment means by "constraints are implemented on each
/// table": the database refuses bad rows and the API explains *why*.
pub fn map_db_error(err: sea_orm::DbErr, context: &str) -> ApiError {
    let message = err.to_string();
    // PostgreSQL names the constraint; SQLite says `UNIQUE constraint failed:
    // products.barcode` or just `FOREIGN KEY constraint failed`. Match both
    // dialects so the standalone SQLite build keeps the same problem contract.
    let lower = message.to_ascii_lowercase();

    if message.contains("duplicate key value violates unique constraint")
        || lower.contains("unique constraint failed")
    {
        // Which constraint fired? Map it to a human sentence.
        let detail = if lower.contains("email") {
            "This e-mail address is already registered"
        } else if lower.contains("barcode") {
            "A product with this barcode already exists"
        } else if lower.contains("name") {
            "This name is already used"
        } else {
            "A row with the same unique value already exists"
        };
        return ApiError::Conflict(format!("{detail} ({context})"));
    }

    if lower.contains("violates foreign key constraint")
        || lower.contains("foreign key constraint failed")
    {
        if message.contains(entity::constraints::FK_PRODUCTS_CATEGORY) {
            return ApiError::Conflict(
                "Category cannot be deleted: it still has products (database RESTRICT)".into(),
            );
        }
        if message.contains(entity::constraints::FK_PRODUCTS_SUPPLIER) {
            return ApiError::Conflict(
                "Supplier cannot be deleted: it still delivers products (database RESTRICT)".into(),
            );
        }
        if message.contains(entity::constraints::FK_ORDER_ITEMS_PRODUCT)
            || message.contains(entity::constraints::FK_PRODUCTS_PREFIX)
        {
            return ApiError::Conflict("Referenced record is still in use".into());
        }
        return ApiError::Conflict(format!("Operation violates a foreign key ({context})"));
    }

    if lower.contains("violates check constraint") || lower.contains("check constraint failed") {
        // Report *which* check failed so the form can show the right hint.
        let detail = if lower.contains("email_format") || lower.contains("email") {
            "E-mail must look like name@domain.tld"
        } else if lower.contains("phone_length") || lower.contains("phone") {
            "Phone must be 7-20 characters long"
        } else if lower.contains("price_positive") || lower.contains("price_minor") {
            "Price must be greater than zero"
        } else if lower.contains("stock_nonnegative") || lower.contains("stock") {
            "Stock cannot be negative"
        } else if lower.contains("qty_positive") || lower.contains("quantity") {
            "Quantity must be at least 1"
        } else if lower.contains("nonempty") {
            "This field cannot be empty"
        } else {
            "The value violates a database constraint"
        };
        return ApiError::CheckViolation(format!("{detail} ({context})"));
    }

    ApiError::Internal(err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::routing::get;
    use axum::Router;
    use tower::ServiceExt;

    #[test]
    fn validation_problem_carries_status_and_field() {
        use crate::validate::{field, message};
        let problem = ApiError::field_error(field::NAME, message::NAME_DIGITS_ONLY).problem();
        assert_eq!(problem.status, 422);
        assert_eq!(problem.title, "Unprocessable Entity");
        assert_eq!(problem.field.as_deref(), Some(field::NAME));
        assert_eq!(problem.instance, None);
        assert!(problem.type_uri.ends_with("/validation"));
    }

    #[test]
    fn not_found_is_a_standard_problem() {
        let error = ApiError::not_found("Order");
        assert_eq!(error.status(), StatusCode::NOT_FOUND);
        assert_eq!(error.to_string(), "Order not found");
        assert!(error.problem().type_uri.ends_with("/not-found"));
    }

    #[test]
    fn body_contract_violations_have_their_own_problems() {
        let too_large = ApiError::PayloadTooLarge("The request body is too large".into());
        assert_eq!(too_large.status(), StatusCode::PAYLOAD_TOO_LARGE);
        assert!(too_large.problem().type_uri.ends_with("/payload-too-large"));

        let media = ApiError::UnsupportedMediaType("send JSON".into());
        assert_eq!(media.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
        assert!(media
            .problem()
            .type_uri
            .ends_with("/unsupported-media-type"));
    }

    #[test]
    fn unsupported_method_is_405() {
        let error = ApiError::MethodNotAllowed("No PUT here".into());
        assert_eq!(error.status(), StatusCode::METHOD_NOT_ALLOWED);
    }

    #[test]
    fn conflict_check_and_general_validation_have_their_own_status() {
        let conflict = ApiError::Conflict("in use".into());
        assert_eq!(conflict.status(), StatusCode::CONFLICT);
        assert!(conflict.problem().type_uri.ends_with("/conflict"));

        let check = ApiError::CheckViolation("bad value".into());
        assert_eq!(check.status(), StatusCode::BAD_REQUEST);
        assert!(check.problem().type_uri.ends_with("/constraint-violation"));

        let general = ApiError::general("Choose at least one row");
        let problem = general.problem();
        assert_eq!(problem.status, 422);
        assert!(problem.field.is_none());
    }

    #[test]
    fn unknown_unique_and_check_constraints_get_generic_sentences() {
        let unique = map_db_error(
            sea_orm::DbErr::Custom("duplicate key value violates unique constraint".into()),
            "insert row",
        );
        assert!(unique.to_string().contains("same unique value"));

        for (constraint, expected) in [
            ("phone_length", "Phone must be 7-20 characters long"),
            ("qty_positive", "Quantity must be at least 1"),
            ("products_nonempty", "This field cannot be empty"),
            ("mystery_check", "violates a database constraint"),
            // These names match only the second half of each `a || b`
            // predicate, so an accidental `&&` cannot hide behind a name
            // that contains both spellings.
            ("email", "E-mail must look like name@domain.tld"),
            ("phone", "Phone must be 7-20 characters long"),
            ("price_minor", "Price must be greater than zero"),
            ("stock", "Stock cannot be negative"),
            ("quantity", "Quantity must be at least 1"),
        ] {
            let error = map_db_error(
                sea_orm::DbErr::Custom(format!(
                    "new row violates check constraint \"{constraint}\""
                )),
                "insert row",
            );
            assert!(
                error.to_string().contains(expected),
                "{constraint}: {error}"
            );
        }
    }

    #[test]
    fn display_is_the_problem_detail() {
        assert_eq!(ApiError::not_found("Order").to_string(), "Order not found");
        let internal = ApiError::Internal(sea_orm::DbErr::Custom("secret dsn".into()));
        assert_eq!(internal.to_string(), "Internal server error");
    }

    #[test]
    fn internal_errors_never_leak_details() {
        let error = ApiError::Internal(sea_orm::DbErr::Custom("connection string leaked".into()));
        let problem = error.problem();
        assert_eq!(problem.status, 500);
        assert_eq!(problem.detail, "Internal server error");
        assert!(!problem.detail.contains("connection string"));
    }

    #[test]
    fn known_foreign_keys_get_specific_conflicts() {
        fn conflict_message(constraint: &str) -> String {
            let error = map_db_error(
                sea_orm::DbErr::Custom(format!(
                    "insert or update violates foreign key constraint \"{constraint}\" on table"
                )),
                "delete product",
            );
            match error {
                ApiError::Conflict(message) => message,
                other => panic!("expected a conflict, got {other:?}"),
            }
        }

        assert_eq!(
            conflict_message(entity::constraints::FK_ORDER_ITEMS_PRODUCT),
            "Referenced record is still in use"
        );
        assert_eq!(
            conflict_message(entity::constraints::FK_PRODUCTS_PREFIX),
            "Referenced record is still in use"
        );
        assert!(conflict_message(entity::constraints::FK_PRODUCTS_CATEGORY)
            .contains("Category cannot be deleted"));
        assert!(conflict_message(entity::constraints::FK_PRODUCTS_SUPPLIER)
            .contains("Supplier cannot be deleted"));
        assert!(conflict_message("some_other_fk").contains("violates a foreign key"));
    }

    #[test]
    fn map_db_error_classifies_unique_constraints() {
        let email = map_db_error(
            sea_orm::DbErr::Custom(
                "duplicate key value violates unique constraint \"fk_customers_email\"".into(),
            ),
            "insert customer",
        );
        assert!(matches!(email, ApiError::Conflict(_)));
        assert!(email
            .to_string()
            .contains("e-mail address is already registered"));

        let barcode = map_db_error(
            sea_orm::DbErr::Custom(
                "duplicate key value violates unique constraint \"product_barcode_key\"".into(),
            ),
            "insert product",
        );
        assert!(barcode.to_string().contains("barcode already exists"));

        // SQLite names the table and column instead of a constraint.
        let sqlite_barcode = map_db_error(
            sea_orm::DbErr::Custom("UNIQUE constraint failed: products.barcode".into()),
            "insert product",
        );
        assert!(matches!(sqlite_barcode, ApiError::Conflict(_)));
        assert!(sqlite_barcode
            .to_string()
            .contains("barcode already exists"));

        let name = map_db_error(
            sea_orm::DbErr::Custom(
                "duplicate key value violates unique constraint \"category_name_key\"".into(),
            ),
            "insert category",
        );
        assert!(name.to_string().contains("name is already used"));
    }

    #[test]
    fn map_db_error_classifies_check_constraints() {
        let price = map_db_error(
            sea_orm::DbErr::Custom(
                "new row for relation \"products\" violates check constraint \"price_positive\""
                    .into(),
            ),
            "insert product",
        );
        assert!(matches!(price, ApiError::CheckViolation(_)));
        assert!(price
            .to_string()
            .contains("Price must be greater than zero"));

        let stock = map_db_error(
            sea_orm::DbErr::Custom("violates check constraint \"stock_nonnegative\"".into()),
            "update product",
        );
        assert!(stock.to_string().contains("Stock cannot be negative"));

        let unknown_check = map_db_error(
            sea_orm::DbErr::Custom("violates check constraint \"some_weird_check\"".into()),
            "insert order",
        );
        assert!(matches!(unknown_check, ApiError::CheckViolation(_)));

        let sqlite_check = map_db_error(
            sea_orm::DbErr::Custom("CHECK constraint failed: products".into()),
            "insert product",
        );
        assert!(matches!(sqlite_check, ApiError::CheckViolation(_)));

        let sqlite_fk = map_db_error(
            sea_orm::DbErr::Custom("FOREIGN KEY constraint failed".into()),
            "delete product",
        );
        assert!(matches!(sqlite_fk, ApiError::Conflict(_)));
    }

    #[test]
    fn map_db_error_unknown_error_stays_internal() {
        let err = map_db_error(
            sea_orm::DbErr::Custom("connection timed out".into()),
            "query",
        );
        assert!(matches!(err, ApiError::Internal(_)));
        assert_eq!(err.to_string(), "Internal server error");
    }

    #[tokio::test]
    async fn problem_instance_leaves_non_problems_untouched() {
        async fn plain() -> &'static str {
            "ok"
        }

        let app = Router::new()
            .route("/plain", get(plain))
            .layer(axum::middleware::from_fn(problem_instance));
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/plain")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), 1024).await.unwrap();
        assert_eq!(&bytes[..], b"ok");
    }

    #[tokio::test]
    async fn problem_instance_passes_through_a_non_json_problem_body() {
        async fn broken() -> Response {
            (
                StatusCode::BAD_GATEWAY,
                [(header::CONTENT_TYPE, media::PROBLEM_JSON)],
                "proxy said no",
            )
                .into_response()
        }

        let app = Router::new()
            .route("/broken", get(broken))
            .layer(axum::middleware::from_fn(problem_instance));
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/broken")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
        let bytes = to_bytes(response.into_body(), 1024).await.unwrap();
        assert_eq!(&bytes[..], b"proxy said no");
    }

    #[tokio::test]
    async fn problem_instance_rejects_a_body_over_the_limit() {
        async fn huge() -> Response {
            let detail = "x".repeat(PROBLEM_BODY_LIMIT + 1);
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                [(header::CONTENT_TYPE, media::PROBLEM_JSON)],
                Json(serde_json::json!({ "status": 422, "detail": detail })),
            )
                .into_response()
        }

        let app = Router::new()
            .route("/huge", get(huge))
            .layer(axum::middleware::from_fn(problem_instance));
        let response = app
            .oneshot(Request::builder().uri("/huge").body(Body::empty()).unwrap())
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let bytes = to_bytes(response.into_body(), 8 * 1024).await.unwrap();
        let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value["detail"], messages::ERROR_BODY_UNREADABLE);
        assert_eq!(value["instance"], "/huge");
    }

    #[tokio::test]
    async fn problem_instance_preserves_large_problem_bodies() {
        async fn large_problem() -> Response {
            let detail = "x".repeat(4 * 1024);
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                [(header::CONTENT_TYPE, media::PROBLEM_JSON)],
                Json(serde_json::json!({ "status": 422, "detail": detail })),
            )
                .into_response()
        }

        let app = Router::new()
            .route("/problem", get(large_problem))
            .layer(axum::middleware::from_fn(problem_instance));
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/problem")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let bytes = to_bytes(response.into_body(), 8 * 1024).await.unwrap();
        let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value["detail"].as_str().unwrap().len(), 4 * 1024);
        assert_eq!(value["instance"], "/problem");
    }
}
