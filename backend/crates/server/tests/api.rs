//! ============================================================================
//! End-to-end API test — real database, real router, real problem documents
//! ----------------------------------------------------------------------------
//! By default this suite runs against an in-memory SQLite database, so it is
//! hermetic and proves the standalone release path on every `cargo test`. To
//! exercise PostgreSQL instead:
//!
//! ```bash
//! export TEST_DATABASE_URL=postgres://dbm:dbm_secret@localhost:15432/dbm_it
//! cargo test --test api -- --nocapture
//! ```
//!
//! The suite applies the real migrations and seed, then drives the router
//! in-process through `tower::ServiceExt::oneshot` — no port, no flakiness —
//! covering the money model, validation, conflicts, transactions and the RFC
//! 9457 contract (including malformed bodies).
//! ============================================================================

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use sea_orm::ConnectionTrait;
use serde_json::{json, Value};
use server::app;
use server::db;
use server::state::AppState;

/// Send one request and decode the JSON body (empty bodies become `null`).
async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    body: Option<&str>,
    content_type: Option<&str>,
) -> (StatusCode, String, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(value) = content_type {
        builder = builder.header(header::CONTENT_TYPE, value);
    }
    let request = builder
        .body(body.map_or_else(Body::empty, |b| Body::from(b.to_owned())))
        .expect("request builds");

    let response = tower::ServiceExt::oneshot(app.clone(), request)
        .await
        .expect("router responds");
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let bytes = axum::body::to_bytes(response.into_body(), 4 * 1024 * 1024)
        .await
        .expect("body is readable");
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, content_type, json)
}

async fn get(app: &Router, uri: &str) -> (StatusCode, String, Value) {
    send(app, Method::GET, uri, None, None).await
}

async fn post(app: &Router, uri: &str, body: &str) -> (StatusCode, String, Value) {
    send(app, Method::POST, uri, Some(body), Some("application/json")).await
}

/// Assert an RFC 9457 document and return it.
fn expect_problem(content_type: &str, value: &Value, status: StatusCode, slug: &str) -> Value {
    assert!(
        content_type.starts_with("application/problem+json"),
        "expected a problem document, got {content_type}"
    );
    assert_eq!(value["status"], status.as_u16(), "problem: {value}");
    assert!(
        value["type"]
            .as_str()
            .unwrap_or_default()
            .ends_with(&format!("/{slug}")),
        "expected problem type /{slug}, got {value}"
    );
    assert!(
        value["instance"].as_str().is_some(),
        "instance member is filled by the middleware: {value}"
    );
    value.clone()
}

#[tokio::test]
async fn api_end_to_end() {
    // SQLite in-memory is the default: no service, no file, no cleanup. A
    // developer can opt into the PostgreSQL contract test with the same URL
    // variable the Docker CI uses.
    let url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| "sqlite::memory:".into());

    // ---- Boot: create the database if needed, reset it, then migrate + seed.
    let config = db::DbConfig {
        url: url.clone(),
        auto_migrate: true,
    };
    let connection = db::connect_and_prepare(&config)
        .await
        .expect("test database is reachable");

    if !db::is_sqlite(&url) {
        connection
            .execute_unprepared("DROP SCHEMA IF EXISTS public CASCADE")
            .await
            .expect("schema is dropped");
        connection
            .execute_unprepared("CREATE SCHEMA public")
            .await
            .expect("schema is recreated");
    }
    db::migrate(&connection)
        .await
        .expect("migrations and seed apply to an empty database");

    let services = server::service::Services::new(connection.clone());
    let app = app::build(AppState {
        db: connection,
        services,
    });

    // ---------------------------------------------------------------- health
    let (status, _, _) = get(&app, "/api/health").await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, _) = get(&app, "/api/ready").await;
    assert_eq!(
        status,
        StatusCode::OK,
        "readiness must prove the database works"
    );

    // ------------------------------------------------------------- currencies
    let (status, _, currencies) = get(&app, "/api/currencies").await;
    assert_eq!(status, StatusCode::OK);
    let base = currencies
        .as_array()
        .expect("currency list")
        .iter()
        .find(|c| c["is_base"] == json!(true))
        .expect("one base currency")
        .clone();
    assert_eq!(base["code"], "TRY");
    assert_eq!(base["minor_unit"], 2);

    // --------------------------------------------------------------- dashboard
    let (status, _, dashboard) = get(&app, "/api/dashboard").await;
    assert_eq!(status, StatusCode::OK, "dashboard: {dashboard}");
    assert!(
        dashboard["total_revenue_minor"].is_i64(),
        "revenue is an integer in minor units: {dashboard}"
    );
    assert!(dashboard["total_revenue_minor"].as_i64().unwrap() > 0);

    // The average divides revenue by the same billable (non-cancelled) orders.
    let (status, _, all_orders) = get(&app, "/api/orders?per_page=100").await;
    assert_eq!(status, StatusCode::OK, "orders for average: {all_orders}");
    let billable = all_orders["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|order| order["status"] != "CANCELLED")
        .count() as i64;
    assert!(billable > 0, "the seed has billable orders");
    assert_eq!(
        dashboard["average_order_minor"],
        dashboard["total_revenue_minor"].as_i64().unwrap() / billable,
        "average must divide by billable orders: {dashboard}"
    );
    assert!(
        dashboard["low_stock_count"].as_i64().unwrap()
            >= dashboard["low_stock"].as_array().unwrap().len() as i64,
        "the KPI counts every low-stock product, not just the displayed rows: {dashboard}"
    );
    let recent = &dashboard["recent_orders"][0];
    assert!(recent["currency"].is_string(), "money is self-describing");
    assert!(recent["minor_unit"].is_i64());
    assert!(recent["customer_first_name"].is_string(), "customer joined");

    // ----------------------------------------------------- paging count
    // `count_rows` feeds every Page.total. A broken count would either
    // under-report the catalogue or make pagination look complete after one
    // row, so compare it with the rows from a page large enough to hold all.
    let (status, _, first_product) = get(&app, "/api/products?per_page=1").await;
    assert_eq!(
        status,
        StatusCode::OK,
        "first product page: {first_product}"
    );
    let product_total = first_product["total"].as_i64().unwrap();
    assert!(
        product_total > 1,
        "the seed has several products: {first_product}"
    );
    let (status, _, all_products) = get(&app, "/api/products?per_page=100").await;
    assert_eq!(status, StatusCode::OK, "all products: {all_products}");
    assert_eq!(all_products["total"], json!(product_total));
    assert_eq!(
        all_products["items"].as_array().unwrap().len() as i64,
        product_total,
        "one full page must contain every counted product"
    );

    // The case/diacritic fold must use portable SQL. This used to call
    // PostgreSQL's translate(), which SQLite does not provide and which turned
    // every search into a 500 on the standalone release.
    let (status, _, matched) = get(&app, "/api/products?search=milk").await;
    assert_eq!(status, StatusCode::OK, "search: {matched}");
    assert!(
        matched["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["name"] == "Milk 1L"),
        "search must find the seed product: {matched}"
    );

    // SQLite's LOWER() only folds ASCII, so this catches a missing uppercase
    // Turkish REPLACE in the portable search expression.
    let (status, _, turkish) = post(
        &app,
        "/api/products",
        r#"{"name":"Şeker Kutusu","barcode":"9990000000014","price_minor":1000,"currency":"TRY","stock":1,"category_id":1,"supplier_id":1}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "Turkish product: {turkish}");
    let turkish_id = turkish["id"].as_i64().unwrap();
    let (status, _, folded) = get(&app, "/api/products?search=seker").await;
    assert_eq!(status, StatusCode::OK, "folded search: {folded}");
    assert!(
        folded["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["id"] == json!(turkish_id)),
        "search must fold Turkish letters: {folded}"
    );
    let (status, _, _) = send(
        &app,
        Method::DELETE,
        &format!("/api/products/{turkish_id}"),
        None,
        None,
    )
    .await;
    assert!(status.is_success(), "search fixture cleanup: {status}");

    // ------------------------------------------------------------ order list
    let (status, _, page) = get(&app, "/api/orders?per_page=5").await;
    assert_eq!(status, StatusCode::OK, "orders: {page}");
    let order_row = &page["items"][0];
    assert_eq!(order_row["currency"], "TRY");
    assert!(order_row["item_count"].as_i64().unwrap() >= 1);
    let order_id = order_row["id"].as_i64().unwrap();

    let (status, _, detail) = get(&app, &format!("/api/orders/{order_id}")).await;
    assert_eq!(status, StatusCode::OK, "detail: {detail}");
    let computed: i64 = detail["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line["unit_price_minor"].as_i64().unwrap() * line["quantity"].as_i64().unwrap())
        .sum();
    // `OrderDetailDto` flattens the header, so the lines sit next to it.
    assert_eq!(detail["total_amount_minor"], json!(computed));
    assert!(detail["items"][0]["currency"].is_string());
    assert!(
        detail["items"][0]["product_name"].is_string(),
        "product joined"
    );

    // ------------------------------------------------- malformed body (422)
    // A body without `currency` used to be answered in text/plain by axum;
    // the JsonBody extractor must keep it inside the problem contract.
    let (status, content_type, problem) = post(
        &app,
        "/api/products",
        r#"{"name":"Sleeve","barcode":"9990000000011","price_minor":1000,"stock":1,"category_id":1,"supplier_id":1}"#,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let problem = expect_problem(&content_type, &problem, status, "validation");
    assert_eq!(problem["field"], "currency");

    // ------------------------------------------------------ validation (422)
    let (status, content_type, problem) = post(
        &app,
        "/api/products",
        r#"{"name":"12345","barcode":"9990000000012","price_minor":1000,"currency":"TRY","stock":1,"category_id":1,"supplier_id":1}"#,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let problem = expect_problem(&content_type, &problem, status, "validation");
    assert_eq!(problem["field"], "name");

    // --------------------------------------------------------- create product
    let (status, _, product) = post(
        &app,
        "/api/products",
        r#"{"name":"Laptop Sleeve 14","barcode":"9990000000013","price_minor":24990,"currency":"TRY","stock":7,"category_id":1,"supplier_id":1}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "product: {product}");
    assert_eq!(product["price_minor"], 24990);
    assert_eq!(product["minor_unit"], 2);
    let product_id = product["id"].as_i64().unwrap();

    // ------------------------------------------------------ duplicate barcode
    let (status, content_type, problem) = post(
        &app,
        "/api/products",
        r#"{"name":"Another Sleeve","barcode":"9990000000013","price_minor":100,"currency":"TRY","stock":1,"category_id":1,"supplier_id":1}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    expect_problem(&content_type, &problem, status, "conflict");

    // ----------------------------------------------------------- create order
    let (_, _, customers) = get(&app, "/api/customers?per_page=1").await;
    let customer_id = customers["items"][0]["id"].as_i64().unwrap();
    let body = format!(
        r#"{{"customer_id":{customer_id},"items":[{{"product_id":{product_id},"quantity":3}},{{"product_id":1,"quantity":2}}]}}"#
    );
    let (status, _, created) = post(&app, "/api/orders", &body).await;
    assert_eq!(status, StatusCode::CREATED, "order: {created}");
    let total: i64 = created["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line["unit_price_minor"].as_i64().unwrap() * line["quantity"].as_i64().unwrap())
        .sum();
    assert_eq!(
        created["total_amount_minor"],
        json!(total),
        "the header total is the exact sum of the lines"
    );
    let created_id = created["id"].as_i64().unwrap();

    // ------------------------------------------------------ stock decremented
    let (_, _, after) = get(&app, &format!("/api/products/{product_id}")).await;
    assert_eq!(after["stock"], 4, "7 - 3 = 4");

    // ------------------------------------------------------- oversell (422)
    let body = format!(
        r#"{{"customer_id":{customer_id},"items":[{{"product_id":{product_id},"quantity":99}}]}}"#
    );
    let (status, content_type, problem) = post(&app, "/api/orders", &body).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    expect_problem(&content_type, &problem, status, "validation");

    // ------------------------------------------ cancel returns the stock
    let (status, _, cancelled) = post(
        &app,
        &format!("/api/orders/{created_id}/status"),
        r#"{"status":"CANCELLED"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "cancel: {cancelled}");
    assert_eq!(cancelled["status"], "CANCELLED");
    let (_, _, after_cancel) = get(&app, &format!("/api/products/{product_id}")).await;
    assert_eq!(after_cancel["stock"], 7, "cancelling returns the units");

    // ------------------------------------------- reopen takes them again
    let (status, _, reopened) = post(
        &app,
        &format!("/api/orders/{created_id}/status"),
        r#"{"status":"PENDING"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "reopen: {reopened}");
    let (_, _, after_reopen) = get(&app, &format!("/api/products/{product_id}")).await;
    assert_eq!(
        after_reopen["stock"], 4,
        "reopening a cancelled order takes the units out again"
    );

    // ------------------------------------ order history protects the product
    // The order above references this product, so deleting it must be
    // refused instead of cascading the line away and leaving the header total
    // pointing at rows that no longer exist.
    let (status, content_type, problem) = send(
        &app,
        Method::DELETE,
        &format!("/api/products/{product_id}"),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "product: {problem}");
    expect_problem(&content_type, &problem, status, "conflict");
    let (status, _, still_there) = get(&app, &format!("/api/products/{product_id}")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(still_there["id"], json!(product_id));

    // ------------------------------------------------ delete restores stock
    let (status, _, _) = send(
        &app,
        Method::DELETE,
        &format!("/api/orders/{created_id}"),
        None,
        None,
    )
    .await;
    assert!(status.is_success(), "delete answered {status}");
    let (_, _, restored) = get(&app, &format!("/api/products/{product_id}")).await;
    assert_eq!(
        restored["stock"], 7,
        "deleting a live order returns the units it holds"
    );

    // ------------------------------------------------- problem-document edges
    let (status, content_type, problem) = get(&app, "/api/does-not-exist").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    expect_problem(&content_type, &problem, status, "not-found");

    let (status, content_type, problem) =
        send(&app, Method::PUT, "/api/products", None, None).await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    expect_problem(&content_type, &problem, status, "method-not-allowed");

    // A body without the JSON content type is a 415 problem, not text/plain.
    let (status, content_type, problem) = send(
        &app,
        Method::POST,
        "/api/products",
        Some(r#"{"name":"X"}"#),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    expect_problem(&content_type, &problem, status, "unsupported-media-type");

    // A body above 256 KiB is a 413 problem.
    let huge = format!(r#"{{"pad":"{}"}}"#, "x".repeat(app::MAX_BODY_BYTES));
    let (status, content_type, problem) = post(&app, "/api/products", &huge).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    expect_problem(&content_type, &problem, status, "payload-too-large");

    // ---------------------------------------------------- cleanup the product
    let (status, _, _) = send(
        &app,
        Method::DELETE,
        &format!("/api/products/{product_id}"),
        None,
        None,
    )
    .await;
    assert!(status.is_success(), "product cleanup answered {status}");
}
