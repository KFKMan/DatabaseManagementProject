//! ============================================================================
//! Embedded SvelteKit UI
//! ----------------------------------------------------------------------------
//! Release binaries contain the static SvelteKit build, so serving the web app
//! is just another Axum fallback: no Node process, no `npm install`, no
//! `frontend/` directory next to the executable. `scripts/build-standalone.ts`
//! (and the release workflow) copies `frontend/build` into `assets/web` before
//! Cargo compiles this crate.
//!
//! In a source checkout without that copy, a small placeholder index is served
//! so `cargo test` and local API development still build.
//! ============================================================================

use axum::body::Body;
use axum::extract::Request;
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;

use crate::constants::{cache, media};

/// Entry point of the SPA shell.
const INDEX_HTML: &str = "index.html";
/// Vite's content-hashed asset directory.
const IMMUTABLE_PREFIX: &str = "_app/immutable/";
/// Methods the static handler answers.
const ALLOWED_METHODS: &str = "GET, HEAD";

/// Everything under `assets/web` is linked into the executable by rust-embed.
#[derive(RustEmbed)]
#[folder = "assets/web/"]
struct Assets;

/// Served only when the crate is compiled without a frontend build (unit tests,
/// local API-only development). Release staging always provides a real index.
const PLACEHOLDER: &str = include_str!("../assets/web-placeholder.html");

/// Serve a static asset, falling back to `index.html` for SPA routes such as
/// `/products` or `/orders/42`. Only GET/HEAD are valid.
pub async fn serve(request: Request) -> Response {
    if request.method() != Method::GET && request.method() != Method::HEAD {
        return (
            StatusCode::METHOD_NOT_ALLOWED,
            [(header::ALLOW, HeaderValue::from_static(ALLOWED_METHODS))],
            "Use GET for the web application",
        )
            .into_response();
    }

    let path = request.uri().path().trim_start_matches('/');
    let requested = if path.is_empty() { INDEX_HTML } else { path };
    let is_client_route = requested == INDEX_HTML
        || !requested
            .rsplit('/')
            .next()
            .is_some_and(|name| name.contains('.'));

    // Exact asset wins. A route without a file extension is a client-side
    // route and receives the SPA shell; a missing `.js`/`.css` stays a 404.
    let (bytes, mime, cache) = if let Some(asset) = Assets::get(requested) {
        let cache = if requested.starts_with(IMMUTABLE_PREFIX) {
            // Vite hashes these filenames, so a one-year immutable cache is safe.
            cache::IMMUTABLE
        } else if requested == INDEX_HTML {
            // The shell must always point at the current hashed asset names.
            cache::NO_CACHE
        } else {
            cache::ONE_HOUR
        };
        (
            asset.data.into_owned(),
            mime_guess::from_path(requested)
                .first_or_octet_stream()
                .to_string(),
            cache,
        )
    } else if is_client_route {
        let bytes = Assets::get(INDEX_HTML)
            .map(|asset| asset.data.into_owned())
            .unwrap_or_else(|| PLACEHOLDER.as_bytes().to_vec());
        (bytes, media::HTML.to_string(), cache::NO_CACHE)
    } else {
        return (StatusCode::NOT_FOUND, "Static asset not found").into_response();
    };

    let body = if request.method() == Method::HEAD {
        Body::empty()
    } else {
        Body::from(bytes)
    };

    let mut response = Response::new(body);
    *response.status_mut() = StatusCode::OK;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&mime).unwrap_or_else(|_| HeaderValue::from_static("text/plain")),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;

    fn request(method: Method, uri: &str) -> Request {
        Request::builder()
            .method(method)
            .uri(uri)
            .body(Body::empty())
            .unwrap()
    }

    #[tokio::test]
    async fn root_serves_the_embedded_index() {
        let response = serve(request(Method::GET, "/")).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert!(response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with("text/html")));
    }

    #[tokio::test]
    async fn index_html_is_never_cached() {
        let response = serve(request(Method::GET, "/index.html")).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response
                .headers()
                .get(header::CACHE_CONTROL)
                .and_then(|value| value.to_str().ok()),
            Some(cache::NO_CACHE)
        );
    }

    #[tokio::test]
    async fn client_side_routes_receive_the_spa_shell() {
        let response = serve(request(Method::GET, "/products")).await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
        assert!(String::from_utf8_lossy(&body).contains("<html"));
    }

    #[tokio::test]
    async fn missing_hashed_assets_are_real_404s() {
        let response = serve(request(Method::GET, "/_app/immutable/missing.js")).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn head_has_no_body_but_get_does() {
        let head = serve(request(Method::HEAD, "/")).await;
        assert_eq!(head.status(), StatusCode::OK);
        let bytes = to_bytes(head.into_body(), 64 * 1024).await.unwrap();
        assert!(bytes.is_empty());

        let get = serve(request(Method::GET, "/")).await;
        let bytes = to_bytes(get.into_body(), 64 * 1024).await.unwrap();
        assert!(!bytes.is_empty());
    }

    #[tokio::test]
    async fn writes_are_rejected() {
        let response = serve(request(Method::POST, "/")).await;
        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    }
}
