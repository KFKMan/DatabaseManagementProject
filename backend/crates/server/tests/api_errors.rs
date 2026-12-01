//! Failure-path contract test.
//!
//! `api.rs` proves the happy money path, `api_crud.rs` walks the CRUD and
//! report surface. This suite covers what remains: every 404/409/422 branch,
//! the stock ledger around cancelled orders, cascade deletes, the new
//! reference endpoints and partially successful bulk operations.
//!
//! It runs against the same real in-memory SQLite router and seed data, so a
//! regression in any handler is caught through HTTP, not by calling a
//! repository directly.

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use sea_orm::ConnectionTrait;
use serde_json::Value;
use server::app;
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
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let bytes = axum::body::to_bytes(response.into_body(), 4 * 1024 * 1024)
        .await
        .expect("body is readable");
    let value = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
    (status, content_type, value)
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

async fn stock_of(app: &Router, product_id: i64) -> i64 {
    let (status, _, product) = get(app, &format!("/api/products/{product_id}")).await;
    assert_eq!(status, StatusCode::OK, "product {product_id}: {product}");
    product["stock"].as_i64().expect("stock is an integer")
}

async fn create_order(app: &Router, customer_id: i64, product_id: i64, quantity: i64) -> i64 {
    let (status, _, order) = post(
        app,
        "/api/orders",
        &format!(
            r#"{{"customer_id":{customer_id},"items":[{{"product_id":{product_id},"quantity":{quantity}}}]}}"#
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "order: {order}");
    order["id"].as_i64().expect("order id")
}

#[tokio::test]
async fn error_inventory_and_bulk_contract() {
    let app = boot().await;

    // ------------------------------------------------------- reference data
    let (status, _, base) = get(&app, "/api/currencies/base").await;
    assert_eq!(status, StatusCode::OK, "{base}");
    assert_eq!(base["code"], "TRY");
    assert_eq!(base["is_base"], true);

    let (status, _, usd) = get(&app, "/api/currencies/usd").await;
    assert_eq!(status, StatusCode::OK, "{usd}");
    assert_eq!(usd["code"], "USD");
    assert_eq!(usd["minor_unit"], 2);

    let (status, content_type, problem) = get(&app, "/api/currencies/ZZZ").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    expect_problem(&content_type, &problem, status, "not-found");

    let (status, _, picker) = get(&app, "/api/customers/for-order").await;
    assert_eq!(status, StatusCode::OK, "{picker}");
    let picker = picker.as_array().expect("a customer list");
    assert!(picker.len() >= 5);
    assert!(picker
        .iter()
        .all(|row| row["id"].is_i64() && row["order_count"].is_i64()));

    // Detail routes for every resource, including the three that only had a
    // list before.
    for (uri, expected_id) in [
        ("/api/categories/1", 1),
        ("/api/suppliers/1", 1),
        ("/api/customers/1", 1),
        ("/api/products/1", 1),
    ] {
        let (status, _, row) = get(&app, uri).await;
        assert_eq!(status, StatusCode::OK, "{uri}: {row}");
        // The endpoint returns the same row shape as the list page.
        assert!(row["id"].is_i64(), "{uri}: {row}");
        assert_eq!(row["id"], expected_id, "{uri}: {row}");
    }

    // --------------------------------------------------------------- 404s
    for uri in [
        "/api/categories/99999",
        "/api/suppliers/99999",
        "/api/customers/99999",
        "/api/products/99999",
        "/api/orders/99999",
    ] {
        let (status, content_type, problem) = get(&app, uri).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{uri}: {problem}");
        expect_problem(&content_type, &problem, status, "not-found");
    }

    for (method, uri, body) in [
        (Method::PATCH, "/api/products/99999", Some(r#"{"stock":1}"#)),
        (Method::DELETE, "/api/products/99999", None),
        (
            Method::PUT,
            "/api/categories/99999",
            Some(r#"{"name":"Ghost","description":"Ghost"}"#),
        ),
        (Method::DELETE, "/api/categories/99999", None),
        (
            Method::PUT,
            "/api/suppliers/99999",
            Some(
                r#"{"name":"Ghost Supply","contact_person":"Ghost","phone":"+90 555 000 00 00","email":"ghost@example.com","address":"Nowhere"}"#,
            ),
        ),
        (Method::DELETE, "/api/suppliers/99999", None),
        (
            Method::PATCH,
            "/api/customers/99999",
            Some(r#"{"first_name":"Ghost"}"#),
        ),
        (Method::DELETE, "/api/customers/99999", None),
        (Method::DELETE, "/api/orders/99999", None),
        (
            Method::POST,
            "/api/orders/99999/status",
            Some(r#"{"status":"PAID"}"#),
        ),
    ] {
        let (status, content_type, problem) = send(&app, method.clone(), uri, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {uri}: {problem}");
        expect_problem(&content_type, &problem, status, "not-found");
    }

    // --------------------------------------------- product reference checks
    for (body, field) in [
        (r#"{"category_id":99999}"#, "category_id"),
        (r#"{"supplier_id":99999}"#, "supplier_id"),
        (r#"{"currency":"ZZZ"}"#, "currency"),
    ] {
        let (status, content_type, problem) = patch(&app, "/api/products/1", body).await;
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{body}: {problem}"
        );
        let problem = expect_problem(&content_type, &problem, status, "validation");
        assert_eq!(problem["field"], field);
    }

    // ------------------------------------------------------- duplicate 409s
    let (status, content_type, problem) = post(
        &app,
        "/api/categories",
        r#"{"name":"Dairy","description":"Duplicate"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{problem}");
    expect_problem(&content_type, &problem, status, "conflict");

    let (status, content_type, problem) = put(
        &app,
        "/api/categories/1",
        r#"{"name":"Electronics","description":"Duplicate"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{problem}");
    expect_problem(&content_type, &problem, status, "conflict");

    let (status, _, problem) = post(
        &app,
        "/api/suppliers",
        r#"{"name":"Another Supplier","contact_person":"Ghost","phone":"+90 555 000 00 00","email":"sales@anadolufood.example.com","address":"Nowhere"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{problem}");

    let (status, _, problem) = put(
        &app,
        "/api/suppliers/1",
        r#"{"name":"TechImport Ltd.","contact_person":"Ayhan Şahin","phone":"+90 532 100 40 50","email":"sales@anadolufood.example.com","address":"İzmir"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{problem}");

    let (status, _, problem) = post(
        &app,
        "/api/customers",
        r#"{"first_name":"Ayşe","last_name":"Yılmaz","email":"ayse.yilmaz@example.com","phone":"+90 505 111 22 33","address":"Kadıköy"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{problem}");

    let (status, _, problem) = patch(
        &app,
        "/api/customers/2",
        r#"{"email":"ayse.yilmaz@example.com"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{problem}");

    // ------------------------------------------------------- order failures
    let (status, content_type, problem) =
        post(&app, "/api/orders", r#"{"customer_id":1,"items":[]}"#).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");
    let problem = expect_problem(&content_type, &problem, status, "validation");
    assert_eq!(problem["field"], "items");

    let (status, _, problem) = post(
        &app,
        "/api/orders",
        r#"{"customer_id":99999,"items":[{"product_id":1,"quantity":1}]}"#,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");
    assert_eq!(problem["field"], "customer_id");

    let (status, _, problem) = post(
        &app,
        "/api/orders",
        r#"{"customer_id":1,"items":[{"product_id":99999,"quantity":1}]}"#,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");
    assert_eq!(problem["field"], "items");

    let (status, _, problem) = post(
        &app,
        "/api/orders",
        r#"{"customer_id":1,"items":[{"product_id":1,"quantity":0}]}"#,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");
    assert_eq!(problem["field"], "items");

    // Duplicate product lines merge into one line before stock is touched.
    let (status, _, merged) = post(
        &app,
        "/api/orders",
        r#"{"customer_id":1,"items":[{"product_id":1,"quantity":1},{"product_id":1,"quantity":2}]}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{merged}");
    let merged_id = merged["id"].as_i64().unwrap();
    assert_eq!(merged["items"].as_array().unwrap().len(), 1);
    assert_eq!(merged["items"][0]["quantity"], 3);
    assert_eq!(
        delete(&app, &format!("/api/orders/{merged_id}")).await.0,
        StatusCode::OK
    );

    // Mixed currencies are rejected before any header is inserted.
    let (status, _, usd_product) = post(
        &app,
        "/api/products",
        r#"{"name":"Dollar Widget","barcode":"9990000000201","price_minor":1000,"currency":"USD","stock":5,"category_id":1,"supplier_id":1}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{usd_product}");
    let usd_product_id = usd_product["id"].as_i64().unwrap();

    let (status, _, problem) = post(
        &app,
        "/api/orders",
        &format!(
            r#"{{"customer_id":1,"items":[{{"product_id":1,"quantity":1}},{{"product_id":{usd_product_id},"quantity":1}}]}}"#
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");
    assert_eq!(problem["field"], "items");
    assert_eq!(
        delete(&app, &format!("/api/products/{usd_product_id}"))
            .await
            .0,
        StatusCode::OK
    );

    // ------------------------------------------------- status transitions
    let order_id = create_order(&app, 1, 2, 1).await;
    let (status, _, same) = post(
        &app,
        &format!("/api/orders/{order_id}/status"),
        r#"{"status":"PENDING"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{same}");
    assert_eq!(same["status"], "PENDING");

    let (status, _, problem) = post(
        &app,
        &format!("/api/orders/{order_id}/status"),
        r#"{"status":"teleported"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");
    assert_eq!(problem["field"], "status");

    // Cancelling restores stock; deleting the cancelled order must not
    // restore it a second time.
    let before_cancel = stock_of(&app, 2).await;
    let (status, _, cancelled) = post(
        &app,
        &format!("/api/orders/{order_id}/status"),
        r#"{"status":"CANCELLED"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{cancelled}");
    assert_eq!(stock_of(&app, 2).await, before_cancel + 1);
    assert_eq!(
        delete(&app, &format!("/api/orders/{order_id}")).await.0,
        StatusCode::OK
    );
    assert_eq!(stock_of(&app, 2).await, before_cancel + 1);

    // Reopening a cancelled order refuses when the units were sold meanwhile.
    let reopen_id = create_order(&app, 1, 3, 1).await;
    assert_eq!(
        post(
            &app,
            &format!("/api/orders/{reopen_id}/status"),
            r#"{"status":"CANCELLED"}"#
        )
        .await
        .0,
        StatusCode::OK
    );
    let available = stock_of(&app, 3).await;
    let blocker = create_order(&app, 1, 3, available).await;
    assert_eq!(stock_of(&app, 3).await, 0);

    let (status, content_type, problem) = post(
        &app,
        &format!("/api/orders/{reopen_id}/status"),
        r#"{"status":"PENDING"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");
    let problem = expect_problem(&content_type, &problem, status, "validation");
    assert_eq!(problem["field"], "status");

    assert_eq!(
        delete(&app, &format!("/api/orders/{blocker}")).await.0,
        StatusCode::OK
    );
    assert_eq!(
        delete(&app, &format!("/api/orders/{reopen_id}")).await.0,
        StatusCode::OK
    );

    // Reopening succeeds when the restored stock exactly covers the order;
    // an off-by-one `<`/`<=` here would reject a valid reopen.
    let (status, _, exact_product) = post(
        &app,
        "/api/products",
        r#"{"name":"Exact Stock Product","barcode":"9990000000401","price_minor":100,"currency":"TRY","stock":1,"category_id":1,"supplier_id":1}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{exact_product}");
    let exact_product = exact_product["id"].as_i64().unwrap();
    let exact_order = create_order(&app, 1, exact_product, 1).await;
    assert_eq!(stock_of(&app, exact_product).await, 0);
    assert_eq!(
        post(
            &app,
            &format!("/api/orders/{exact_order}/status"),
            r#"{"status":"CANCELLED"}"#
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(stock_of(&app, exact_product).await, 1);
    assert_eq!(
        post(
            &app,
            &format!("/api/orders/{exact_order}/status"),
            r#"{"status":"PENDING"}"#
        )
        .await
        .0,
        StatusCode::OK,
        "one restored unit is exactly enough to reopen"
    );
    assert_eq!(stock_of(&app, exact_product).await, 0);
    assert_eq!(
        delete(&app, &format!("/api/orders/{exact_order}")).await.0,
        StatusCode::OK
    );
    assert_eq!(
        delete(&app, &format!("/api/products/{exact_product}"))
            .await
            .0,
        StatusCode::OK
    );

    // The line cap is inclusive: exactly MAX_LINES is accepted, one more is
    // a validation error that names the limit.
    let (status, _, cap_product) = post(
        &app,
        "/api/products",
        r#"{"name":"Line Cap Product","barcode":"9990000000402","price_minor":100,"currency":"TRY","stock":50,"category_id":1,"supplier_id":1}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{cap_product}");
    let cap_product_id = cap_product["id"].as_i64().unwrap();

    let lines_51 = (0..51)
        .map(|_| format!(r#"{{"product_id":{cap_product_id},"quantity":1}}"#))
        .collect::<Vec<_>>()
        .join(",");
    let (status, _, problem) = post(
        &app,
        "/api/orders",
        &format!(r#"{{"customer_id":1,"items":[{lines_51}]}}"#),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");
    assert!(
        problem["detail"]
            .as_str()
            .unwrap_or_default()
            .contains("at most 50"),
        "{problem}"
    );

    let lines_50 = (0..50)
        .map(|_| format!(r#"{{"product_id":{cap_product_id},"quantity":1}}"#))
        .collect::<Vec<_>>()
        .join(",");
    let (status, _, capped_order) = post(
        &app,
        "/api/orders",
        &format!(r#"{{"customer_id":1,"items":[{lines_50}]}}"#),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{capped_order}");
    assert_eq!(stock_of(&app, cap_product_id).await, 0);
    assert_eq!(
        delete(&app, &format!("/api/orders/{}", capped_order["id"]))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        delete(&app, &format!("/api/products/{cap_product_id}"))
            .await
            .0,
        StatusCode::OK
    );

    // ------------------------------------------------ customer cascade + stock
    let (status, _, customer) = post(
        &app,
        "/api/customers",
        r#"{"first_name":"Cascade","last_name":"Tester","email":"cascade@example.com","phone":"+90 555 111 22 33","address":"Test Mah."}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{customer}");
    let cascade_customer = customer["id"].as_i64().unwrap();

    let (status, _, product) = post(
        &app,
        "/api/products",
        r#"{"name":"Cascade Product","barcode":"9990000000301","price_minor":500,"currency":"TRY","stock":5,"category_id":1,"supplier_id":1}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{product}");
    let cascade_product = product["id"].as_i64().unwrap();

    create_order(&app, cascade_customer, cascade_product, 2).await;
    assert_eq!(stock_of(&app, cascade_product).await, 3);

    let (status, _, removed) = delete(&app, &format!("/api/customers/{cascade_customer}")).await;
    assert_eq!(status, StatusCode::OK, "{removed}");
    assert_eq!(
        stock_of(&app, cascade_product).await,
        5,
        "cascade delete returns the stock of live orders"
    );
    assert_eq!(
        delete(&app, &format!("/api/products/{cascade_product}"))
            .await
            .0,
        StatusCode::OK
    );

    // ------------------------------------------------------- order filters
    for uri in [
        "/api/orders?status=PAID&customer_id=1&search=ayse&per_page=5",
        "/api/orders?status=paid",
        "/api/orders?search=milk",
        "/api/orders?customer_id=1&sort=total_asc",
    ] {
        let (status, _, page) = get(&app, uri).await;
        assert_eq!(status, StatusCode::OK, "{uri}: {page}");
        assert!(page["items"].is_array(), "{uri}: {page}");
    }

    let (status, content_type, problem) = get(&app, "/api/orders?status=teleported").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");
    expect_problem(&content_type, &problem, status, "validation");

    // ------------------------------------------------------------ reports
    let (status, _, dashboard) = get(&app, "/api/dashboard").await;
    assert_eq!(status, StatusCode::OK, "{dashboard}");
    assert!(dashboard["total_revenue_minor"].is_i64());
    assert!(dashboard["orders"].is_i64());

    for uri in [
        "/api/reports/search-orders?customer=ayse&product=milk&status=pending&from=2020-01-01&to=2030-12-31",
        "/api/reports/search-orders?search=8690000000018",
        "/api/reports/export-csv?customer=ayse&product=milk&status=PAID",
    ] {
        let (status, content_type, body) = get(&app, uri).await;
        assert_eq!(status, StatusCode::OK, "{uri}: {body}");
        if uri.contains("export-csv") {
            assert!(content_type.starts_with("text/csv"), "{content_type}");
            assert!(body.as_str().unwrap_or_default().contains("Order ID"));
        } else {
            assert!(body.is_array(), "{uri}: {body}");
        }
    }

    // --------------------------------------------------- bulk partial results
    let bulk_order = create_order(&app, 1, 4, 1).await;
    let (status, _, bulk) = post(
        &app,
        "/api/orders/bulk/status",
        &format!(r#"{{"ids":[{bulk_order},99999],"status":"paid"}}"#),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{bulk}");
    assert_eq!(bulk["succeeded"], 1);
    assert_eq!(bulk["failed"], 1);
    assert!(
        bulk["errors"][0]
            .as_str()
            .unwrap_or_default()
            .contains("not found"),
        "{bulk}"
    );

    let (status, _, bulk) = send(
        &app,
        Method::DELETE,
        "/api/orders/bulk",
        Some(&format!(r#"{{"ids":[{bulk_order},99999]}}"#)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{bulk}");
    assert_eq!(bulk["succeeded"], 1);
    assert_eq!(bulk["failed"], 1);
    assert_eq!(bulk["errors"].as_array().unwrap().len(), 1);

    // A second delete of the same id is a 404, not a silent success.
    let (status, content_type, problem) = delete(&app, &format!("/api/orders/{bulk_order}")).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{problem}");
    expect_problem(&content_type, &problem, status, "not-found");

    // The seeded data is still consistent after all those operations.
    let (status, _, orders) = get(&app, "/api/orders?per_page=100").await;
    assert_eq!(status, StatusCode::OK, "{orders}");
    assert!(orders["total"].as_i64().unwrap() >= 3);
    assert!(orders["items"]
        .as_array()
        .unwrap()
        .iter()
        .all(|order| { order["total_amount_minor"].is_i64() && order["currency"].is_string() }));
}
