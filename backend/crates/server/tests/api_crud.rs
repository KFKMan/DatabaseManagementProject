//! CRUD, report and bulk-operation contract test.
//!
//! `api.rs` covers the money/order transaction path. This suite drives the
//! endpoints it does not touch — categories, suppliers, customers, filters,
//! reports, CSV, bulk operations — against the same real in-memory SQLite
//! router. It also walks the advertised `sort::*::ALL` lists, so a new sort
//! key is exercised through the HTTP layer, not only in the query builder.

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use sea_orm::ConnectionTrait;
use serde_json::{json, Value};
use server::app;
use server::constants::sort;
use server::db;
use server::state::AppState;

async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    body: Option<&str>,
) -> (StatusCode, String, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if body.is_some() {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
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
    // The CSV endpoint answers with text, so a non-JSON body is kept as a
    // string instead of being discarded.
    let json = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
    (status, content_type, json)
}

async fn get(app: &Router, uri: &str) -> (StatusCode, String, Value) {
    send(app, Method::GET, uri, None).await
}

async fn post(app: &Router, uri: &str, body: &str) -> (StatusCode, String, Value) {
    send(app, Method::POST, uri, Some(body)).await
}

async fn put(app: &Router, uri: &str, body: &str) -> (StatusCode, String, Value) {
    send(app, Method::PUT, uri, Some(body)).await
}

async fn patch(app: &Router, uri: &str, body: &str) -> (StatusCode, String, Value) {
    send(app, Method::PATCH, uri, Some(body)).await
}

async fn delete(app: &Router, uri: &str) -> (StatusCode, String, Value) {
    send(app, Method::DELETE, uri, None).await
}

/// Assert the problem contract and return the body.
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
    value.clone()
}

async fn boot() -> Router {
    let url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| "sqlite::memory:".into());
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
        .expect("migrations and seed apply");

    let services = server::service::Services::new(connection.clone());
    app::build(AppState {
        db: connection,
        services,
    })
}

#[tokio::test]
async fn crud_reports_and_bulk_contract() {
    let app = boot().await;

    // ---------------------------------------------------------- categories
    for (i, key) in sort::category::ALL.iter().enumerate() {
        let (status, _, page) = get(&app, &format!("/api/categories?sort={key}")).await;
        assert_eq!(status, StatusCode::OK, "category sort {key}: {page}");
        assert!(page["total"].as_i64().unwrap() >= 1);
        assert_eq!(page["page"], 1, "sort {i} must not change the page");
    }

    let (status, content_type, problem) = post(
        &app,
        "/api/categories",
        r#"{"name":"12345","description":"only digits"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let problem = expect_problem(&content_type, &problem, status, "validation");
    assert_eq!(problem["field"], "name");

    let (status, _, category) = post(
        &app,
        "/api/categories",
        r#"{"name":"Garden","description":"Outdoor living"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{category}");
    let category_id = category["id"].as_i64().unwrap();

    let (status, _, renamed) = put(
        &app,
        &format!("/api/categories/{category_id}"),
        r#"{"name":"Garden and Patio","description":"Outdoor living and tools"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{renamed}");
    assert_eq!(renamed["name"], "Garden and Patio");

    let (status, _, search) = get(&app, "/api/categories?search=garden&per_page=5").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        search["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["id"] == json!(category_id)),
        "search must find the new category: {search}"
    );

    // A product in the new category blocks its delete; after the product is
    // gone the category can be removed.
    let (status, _, product) = post(
        &app,
        "/api/products",
        &format!(
            r#"{{"name":"Bird Feeder","barcode":"9990000000101","price_minor":12500,"currency":"TRY","stock":4,"category_id":{category_id},"supplier_id":1}}"#
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{product}");
    let product_id = product["id"].as_i64().unwrap();

    let (status, content_type, problem) =
        delete(&app, &format!("/api/categories/{category_id}")).await;
    assert_eq!(status, StatusCode::CONFLICT);
    expect_problem(&content_type, &problem, status, "conflict");

    // ------------------------------------------------- products: patch/filter
    let (status, _, patched) = patch(
        &app,
        &format!("/api/products/{product_id}"),
        r#"{"price_minor":9900,"stock":6}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{patched}");
    assert_eq!(patched["price_minor"], 9900);
    assert_eq!(patched["stock"], 6);

    let (status, content_type, problem) = patch(
        &app,
        &format!("/api/products/{product_id}"),
        r#"{"price_minor":0}"#,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let problem = expect_problem(&content_type, &problem, status, "validation");
    assert_eq!(problem["field"], "price_minor");

    let (status, _, filters) = get(&app, "/api/products/filters").await;
    assert_eq!(status, StatusCode::OK, "{filters}");
    assert!(filters["categories"].as_array().unwrap().len() >= 2);
    assert!(!filters["suppliers"].as_array().unwrap().is_empty());

    for key in sort::product::ALL {
        let (status, _, page) = get(&app, &format!("/api/products?sort={key}&per_page=3")).await;
        assert_eq!(status, StatusCode::OK, "product sort {key}: {page}");
        assert!(page["items"].as_array().unwrap().len() <= 3);
    }

    // ------------------------------------------------------------- suppliers
    let (status, _, supplier) = post(
        &app,
        "/api/suppliers",
        r#"{"name":"Green Supply","contact_person":"Zeynep Kaya","phone":"+90 212 555 01 01","email":"zeynep@green.example","address":"Üsküdar, İstanbul"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{supplier}");
    let supplier_id = supplier["id"].as_i64().unwrap();

    for key in sort::supplier::ALL {
        let (status, _, page) = get(&app, &format!("/api/suppliers?sort={key}")).await;
        assert_eq!(status, StatusCode::OK, "supplier sort {key}: {page}");
    }

    let (status, _, updated) = put(
        &app,
        &format!("/api/suppliers/{supplier_id}"),
        r#"{"name":"Green Supply Co","contact_person":"Zeynep Kaya","phone":"+90 212 555 01 02","email":"zeynep@green.example","address":"Üsküdar, İstanbul"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(updated["name"], "Green Supply Co");

    let (status, _, second_product) = post(
        &app,
        "/api/products",
        &format!(
            r#"{{"name":"Compost Bin","barcode":"9990000000102","price_minor":45000,"currency":"TRY","stock":2,"category_id":1,"supplier_id":{supplier_id}}}"#
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{second_product}");
    let second_product_id = second_product["id"].as_i64().unwrap();

    let (status, content_type, problem) =
        delete(&app, &format!("/api/suppliers/{supplier_id}")).await;
    assert_eq!(status, StatusCode::CONFLICT);
    expect_problem(&content_type, &problem, status, "conflict");

    let (status, _, _) = delete(&app, &format!("/api/products/{second_product_id}")).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, removed) = delete(&app, &format!("/api/suppliers/{supplier_id}")).await;
    assert_eq!(status, StatusCode::OK, "{removed}");
    assert_eq!(removed["ok"], true);

    // --------------------------------------------------------------- customers
    let (status, content_type, problem) = post(
        &app,
        "/api/customers",
        r#"{"first_name":"Ayşe","last_name":"Yılmaz","email":"not-an-email","phone":"+90 505 111 22 33","address":"Kadıköy, İstanbul"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let problem = expect_problem(&content_type, &problem, status, "validation");
    assert_eq!(problem["field"], "email");

    let (status, _, customer) = post(
        &app,
        "/api/customers",
        r#"{"first_name":"Ayşe","last_name":"Yılmaz","email":"ayse.crud@example.com","phone":"+90 505 111 22 33","address":"Kadıköy, İstanbul"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{customer}");
    let customer_id = customer["id"].as_i64().unwrap();

    for key in sort::customer::ALL {
        let (status, _, page) = get(&app, &format!("/api/customers?sort={key}")).await;
        assert_eq!(status, StatusCode::OK, "customer sort {key}: {page}");
    }

    let (status, _, patched) = patch(
        &app,
        &format!("/api/customers/{customer_id}"),
        r#"{"address":"Beşiktaş, İstanbul","last_name":"Demir"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{patched}");
    assert_eq!(patched["last_name"], "Demir");

    let (status, _, found) = get(&app, "/api/customers?search=demir").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        found["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["id"] == json!(customer_id)),
        "{found}"
    );

    // ---------------------------------------------------------------- reports
    let (status, _, by_category) = get(&app, "/api/reports/sales-by-category").await;
    assert_eq!(status, StatusCode::OK, "{by_category}");
    assert!(!by_category.as_array().unwrap().is_empty());
    assert!(by_category[0]["units_sold"].is_i64());
    assert!(by_category[0]["revenue_minor"].is_i64());

    let (status, _, top) = get(&app, "/api/reports/top-customers").await;
    assert_eq!(status, StatusCode::OK, "{top}");
    assert!(top.as_array().unwrap().len() <= 10);

    for key in sort::order::ALL {
        let (status, _, page) = get(&app, &format!("/api/orders?sort={key}&per_page=2")).await;
        assert_eq!(status, StatusCode::OK, "order sort {key}: {page}");
        assert!(page["items"].as_array().unwrap().len() <= 2);
    }

    let (status, _, rows) = get(
        &app,
        "/api/reports/search-orders?search=milk&status=PAID&from=2020-01-01&to=2030-12-31",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{rows}");
    assert!(rows.is_array());

    let (status, content_type, problem) =
        get(&app, "/api/reports/search-orders?status=teleported").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let problem = expect_problem(&content_type, &problem, status, "validation");
    assert_eq!(problem["field"], "status");

    let (status, content_type, csv) = get(&app, "/api/reports/export-csv").await;
    assert_eq!(status, StatusCode::OK);
    assert!(content_type.starts_with("text/csv"));
    let csv = csv.as_str().expect("CSV is sent as text");
    assert!(csv.starts_with('\u{feff}'), "Excel BOM is present");
    assert!(csv.contains("Order ID,Date,Status"));
    assert!(!csv.trim_end().is_empty());

    // ------------------------------------------------------- orders: bulk ops
    let (status, _, create_data) = get(&app, "/api/orders/create-data").await;
    assert_eq!(status, StatusCode::OK, "{create_data}");
    assert!(!create_data["customers"].as_array().unwrap().is_empty());
    assert!(!create_data["products"].as_array().unwrap().is_empty());

    let (status, _, order) = post(
        &app,
        "/api/orders",
        &format!(
            r#"{{"customer_id":{customer_id},"items":[{{"product_id":{product_id},"quantity":2}}]}}"#
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{order}");
    let order_id = order["id"].as_i64().unwrap();

    let (status, _, bulk) = post(
        &app,
        "/api/orders/bulk/status",
        &format!(r#"{{"ids":[{order_id}],"status":"paid"}}"#),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{bulk}");
    assert_eq!(bulk["succeeded"], 1);
    assert_eq!(bulk["failed"], 0);

    let (status, _, bulk) = send(
        &app,
        Method::DELETE,
        "/api/orders/bulk",
        Some(&format!(r#"{{"ids":[{order_id}]}}"#)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{bulk}");
    assert_eq!(bulk["succeeded"], 1);
    assert_eq!(bulk["errors"], json!([]));

    // ------------------------------------------------------------- cleanup
    let (status, _, _) = delete(&app, &format!("/api/products/{product_id}")).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, _) = delete(&app, &format!("/api/categories/{category_id}")).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, _) = delete(&app, &format!("/api/customers/{customer_id}")).await;
    assert_eq!(status, StatusCode::OK);
}
