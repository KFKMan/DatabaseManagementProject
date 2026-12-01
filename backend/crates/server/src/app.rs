//! ============================================================================
//! The HTTP application — every layer, in one place
//! ----------------------------------------------------------------------------
//! [`build`] turns a database connection into the complete router: routes,
//! CORS, compression, timeouts, body limits, tracing, problem-document
//! middleware and the OpenAPI documentation endpoints (Swagger, ReDoc, Scalar).
//!
//! Keeping this in the library (instead of `main.rs`) means the router can be
//! exercised by integration tests through `tower::ServiceExt::oneshot` without
//! binding a port, and the binary stays a thin bootstrap wrapper.
//! ============================================================================

use std::time::Duration;

use axum::extract::DefaultBodyLimit;
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::routing::get;
use axum::Router;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{Any, CorsLayer};
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

use crate::constants::{env, messages};
use crate::state::AppState;
use crate::{docs, error, routes, ui};

/// Largest accepted request body. Orders with 50 lines are a few kilobytes;
/// 256 KiB leaves room while refusing anything that could exhaust memory.
pub const MAX_BODY_BYTES: usize = 256 * 1024;

/// Hard ceiling for a single request, so a stuck query cannot pin a worker.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// Build the complete application for a given state.
pub fn build(state: AppState) -> Router {
    let api = Router::new()
        .nest("/currencies", routes::currencies::router())
        .nest("/categories", routes::categories::router())
        .nest("/suppliers", routes::suppliers::router())
        .nest("/products", routes::products::router())
        .nest("/customers", routes::customers::router())
        .nest("/orders", routes::orders::router())
        .nest("/dashboard", routes::dashboard::router())
        .nest("/reports", routes::reports::router())
        .route("/health", get(routes::health::health))
        .route("/ready", get(routes::health::ready))
        // Pinned ReDoc/Scalar bundles used by the documentation views.
        .nest("/docs", docs::asset_router())
        // Every unknown API path and wrong method still answers with an
        // RFC 9457 problem document instead of an empty 404/405.
        .fallback(api_not_found)
        .method_not_allowed_fallback(api_method_not_allowed)
        .layer(axum::middleware::from_fn(error::problem_instance));

    // OpenAPI JSON at /api/openapi.json plus Swagger UI (/docs), ReDoc
    // (/redoc) and Scalar (/scalar), all served from this process.
    Router::new()
        .nest("/api", api)
        .merge(docs::ui_router())
        // Release binaries embed the static SvelteKit build. Unknown non-API
        // paths get the SPA shell so browser-side routes work on refresh.
        .fallback(ui::serve)
        .layer(cors_layer(
            &std::env::var(env::CORS_ORIGINS).unwrap_or_default(),
        ))
        // Compress JSON responses (the report/dashboard payloads benefit most).
        .layer(CompressionLayer::new())
        // Reject oversized bodies before they are buffered.
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        // Never let one slow request hold a connection forever.
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            REQUEST_TIMEOUT,
        ))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

/// Local development and preview origins used when `CORS_ORIGINS` is unset.
const DEFAULT_CORS_ORIGINS: [&str; 4] = [
    "http://localhost:5173",
    "http://127.0.0.1:5173",
    "http://localhost:4173",
    "http://localhost:3000",
];

/// Parse one configured origin. A CORS origin is a scheme, host and optional
/// port — never a path, query or arbitrary header value.
fn parse_origin(origin: &str) -> Option<HeaderValue> {
    let uri: axum::http::Uri = origin.parse().ok()?;
    let scheme_ok = matches!(uri.scheme_str(), Some("http" | "https"));
    let path_ok = matches!(uri.path(), "" | "/");
    if !scheme_ok || uri.authority().is_none() || !path_ok || uri.query().is_some() {
        return None;
    }
    origin.parse::<HeaderValue>().ok()
}

/// Parse `CORS_ORIGINS` into the list of trusted origins.
///
/// `None` means the operator explicitly opted into a wildcard; an empty or
/// unparsable list falls back to the local development origins. Keeping this
/// pure makes the security-sensitive policy directly testable.
fn cors_policy(configured: &str) -> Option<Vec<HeaderValue>> {
    if configured.trim() == "*" {
        return None;
    }

    let origins: Vec<HeaderValue> = configured
        .split(',')
        .map(str::trim)
        .filter(|origin| !origin.is_empty())
        .filter_map(parse_origin)
        .collect();

    if origins.is_empty() {
        Some(
            DEFAULT_CORS_ORIGINS
                .into_iter()
                .filter_map(parse_origin)
                .collect(),
        )
    } else {
        Some(origins)
    }
}

/// Explicit CORS layer. No origin is trusted implicitly.
fn cors_layer(configured: &str) -> CorsLayer {
    let layer = CorsLayer::new()
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::CONTENT_TYPE, header::ACCEPT]);

    match cors_policy(configured) {
        None => layer.allow_origin(Any),
        Some(origins) => layer.allow_origin(origins),
    }
}

/// Fallback for unknown `/api/*` paths — a typed 404 problem.
async fn api_not_found() -> error::ApiError {
    error::ApiError::NotFound(messages::API_NOT_FOUND.into())
}

/// Fallback for a known path used with an unsupported HTTP method.
async fn api_method_not_allowed() -> error::ApiError {
    error::ApiError::MethodNotAllowed(messages::BAD_METHOD.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::extract::Request;
    use tower::ServiceExt;

    fn allowed_origins(policy: Option<Vec<HeaderValue>>) -> Vec<String> {
        policy
            .expect("explicit origin list")
            .into_iter()
            .map(|origin| origin.to_str().unwrap().to_owned())
            .collect()
    }

    fn default_origins() -> Vec<String> {
        DEFAULT_CORS_ORIGINS
            .iter()
            .map(|origin| (*origin).to_owned())
            .collect()
    }

    #[test]
    fn body_limit_is_exactly_256_kib() {
        assert_eq!(MAX_BODY_BYTES, 262_144);
    }

    #[test]
    fn cors_policy_requires_explicit_wildcard_opt_in() {
        assert!(cors_policy("*").is_none());
        assert!(cors_policy(" * ").is_none());
    }

    #[test]
    fn cors_policy_uses_defaults_when_unset_or_unparsable() {
        let defaults = default_origins();
        assert_eq!(allowed_origins(cors_policy("")), defaults);
        assert_eq!(allowed_origins(cors_policy(", ,")), defaults);
        assert_eq!(allowed_origins(cors_policy("not an origin")), defaults);
    }

    #[tokio::test]
    async fn cors_layer_emits_headers_only_for_trusted_origins() {
        let app = Router::new()
            .route("/", get(|| async { "ok" }))
            .layer(cors_layer("https://admin.example"));

        let preflight = |origin: &'static str| {
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/")
                .header(header::ORIGIN, origin)
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
                .body(axum::body::Body::empty())
                .unwrap()
        };

        let allowed = app
            .clone()
            .oneshot(preflight("https://admin.example"))
            .await
            .unwrap();
        assert_eq!(
            allowed
                .headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .and_then(|value| value.to_str().ok()),
            Some("https://admin.example")
        );

        let denied = app
            .oneshot(preflight("https://evil.example"))
            .await
            .unwrap();
        assert!(
            denied
                .headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .is_none(),
            "an unconfigured origin must never receive CORS permission"
        );
    }

    #[test]
    fn cors_policy_keeps_every_valid_configured_origin() {
        assert_eq!(
            allowed_origins(cors_policy(
                " https://admin.example , http://localhost:5173 "
            )),
            ["https://admin.example", "http://localhost:5173"]
        );
        // A trailing comma must not discard the real origin and fall back to
        // the development defaults.
        assert_eq!(
            allowed_origins(cors_policy("https://admin.example,")),
            ["https://admin.example"]
        );
        // An invalid entry only drops itself, never the valid neighbours.
        assert_eq!(
            allowed_origins(cors_policy("https://admin.example, not an origin")),
            ["https://admin.example"]
        );
        for invalid in [
            "ftp://files.example",
            "https://admin.example/path",
            "https://admin.example?query=1",
            "localhost:5173",
        ] {
            assert_eq!(
                allowed_origins(cors_policy(invalid)),
                default_origins(),
                "{invalid:?} is not an origin and must be ignored"
            );
        }
    }
}
