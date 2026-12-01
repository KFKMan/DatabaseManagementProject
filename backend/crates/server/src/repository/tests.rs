// ============================================================================
// Query-shape tests — no database needed
// ============================================================================

use super::orders::{stock_effect, StockEffect};
use super::*;
use sea_orm::DbBackend;
use sea_orm::QueryTrait;

/// Render the SQL SeaORM would send to PostgreSQL. `build` only touches
/// the query builder, so these tests run offline like the rest.
fn sql<E: EntityTrait>(select: sea_orm::Select<E>) -> String {
    select.build(DbBackend::Postgres).to_string()
}

/// The stock ledger rule behind `update_status`, tested offline: a real
/// PostgreSQL round-trip is opt-in (`TEST_DATABASE_URL`), the decision
/// itself is pure and must be right in both directions.
#[test]
fn cancelling_returns_stock_and_reopening_takes_it_back() {
    use OrderStatus::{Cancelled, Delivered, Paid, Pending};

    assert_eq!(stock_effect(Pending, Cancelled), Some(StockEffect::Restore));
    assert_eq!(
        stock_effect(Delivered, Cancelled),
        Some(StockEffect::Restore)
    );
    assert_eq!(stock_effect(Cancelled, Pending), Some(StockEffect::Consume));
    // Ordinary progressions and a repeat of the same status move nothing.
    assert_eq!(stock_effect(Pending, Paid), None);
    assert_eq!(stock_effect(Paid, Delivered), None);
    assert_eq!(stock_effect(Cancelled, Cancelled), None);
}

/// The `ORDER BY` clause of a rendered query, lowercased for comparison.
fn order_by(query: &str) -> String {
    query
        .split("ORDER BY")
        .nth(1)
        .unwrap_or_default()
        .trim()
        .to_lowercase()
}

#[test]
fn counted_sorts_order_by_the_count_the_page_shows() {
    let categories = sql(SeaOrmCategoryRepository::sorted(
        Category::find(),
        Some("products_desc"),
    ));
    assert!(
        order_by(&categories).contains(r#"count("products"."id") desc"#),
        "categories sorted by product count: {categories}"
    );

    let suppliers = sql(SeaOrmSupplierRepository::sorted(
        Supplier::find(),
        Some("products_asc"),
    ));
    assert!(
        order_by(&suppliers).contains(r#"count("products"."id") asc"#),
        "suppliers sorted by product count: {suppliers}"
    );

    let customers = sql(SeaOrmCustomerRepository::sorted(
        Customer::find(),
        Some("orders_desc"),
    ));
    assert!(
        order_by(&customers).contains(r#"count("orders"."id") desc"#),
        "customers sorted by order count: {customers}"
    );
}

/// A `LIMIT/OFFSET` page is only correct when the order is total: every
/// branch must end with the primary key, otherwise equal keys may swap
/// between two requests and a row is shown twice (or never).
#[test]
fn every_list_sort_breaks_ties_on_the_primary_key() {
    let product_sorts = [
        None,
        Some("name"),
        Some("name_desc"),
        Some("price_asc"),
        Some("price_desc"),
        Some("stock_asc"),
        Some("stock_desc"),
    ];
    for sort in product_sorts {
        let query = sql(SeaOrmProductRepository::sorted(Product::find(), sort));
        assert!(
            order_by(&query).contains(r#""products"."id""#),
            "sort {sort:?} needs a tie-breaker: {query}"
        );
    }

    let category_sorts = [None, Some("name"), Some("name_desc"), Some("products_asc")];
    for sort in category_sorts {
        let query = sql(SeaOrmCategoryRepository::sorted(Category::find(), sort));
        assert!(
            order_by(&query).contains(r#""categories"."id""#),
            "sort {sort:?} needs a tie-breaker: {query}"
        );
    }

    let supplier_sorts = [None, Some("name_desc"), Some("products_desc")];
    for sort in supplier_sorts {
        let query = sql(SeaOrmSupplierRepository::sorted(Supplier::find(), sort));
        assert!(
            order_by(&query).contains(r#""suppliers"."id""#),
            "sort {sort:?} needs a tie-breaker: {query}"
        );
    }

    let customer_sorts = [
        None,
        Some("name"),
        Some("name_desc"),
        Some("email"),
        Some("email_desc"),
        Some("orders_asc"),
        Some("orders_desc"),
    ];
    for sort in customer_sorts {
        let query = sql(SeaOrmCustomerRepository::sorted(Customer::find(), sort));
        assert!(
            order_by(&query).contains(r#""customers"."id""#),
            "sort {sort:?} needs a tie-breaker: {query}"
        );
    }
}

#[test]
fn order_sorts_use_the_visible_columns_and_keep_a_tie_breaker() {
    let by_total = sql(SeaOrmOrderRepository::sorted(
        Order::find(),
        Some("total_desc"),
    ));
    let total_order = order_by(&by_total);
    assert!(
        total_order.contains(r#""orders"."total_amount_minor" desc"#)
            && total_order.ends_with(r#""orders"."id" desc"#),
        "orders sorted by total: {by_total}"
    );

    let by_customer = sql(SeaOrmOrderRepository::sorted(
        Order::find(),
        Some("customer"),
    ));
    let customer_order = order_by(&by_customer);
    assert!(
        customer_order.contains(r#""customers"."last_name" asc"#)
            && customer_order.contains(r#""customers"."first_name" asc"#)
            && customer_order.ends_with(r#""orders"."id" asc"#),
        "orders sorted by customer name: {by_customer}"
    );
}

#[test]
fn unknown_sort_falls_back_to_the_name_ascending_default() {
    let query = sql(SeaOrmProductRepository::sorted(
        Product::find(),
        Some("nonsense"),
    ));
    assert_eq!(
        order_by(&query),
        r#""products"."name" asc, "products"."id" asc"#
    );
}

#[test]
fn search_term_treats_blank_as_no_filter() {
    use super::search_term;
    assert_eq!(search_term(None), None);
    assert_eq!(search_term(Some("")), None);
    assert_eq!(search_term(Some("   ")), None);
    assert_eq!(search_term(Some("milk")), Some("milk"));
    assert_eq!(search_term(Some("  milk  ")), Some("milk"));
}
