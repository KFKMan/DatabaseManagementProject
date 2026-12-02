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
        Some(sort::category::PRODUCTS_DESC),
    ));
    assert!(
        order_by(&categories).contains(r#"count("products"."id") desc"#),
        "categories sorted by product count: {categories}"
    );

    let suppliers = sql(SeaOrmSupplierRepository::sorted(
        Supplier::find(),
        Some(sort::supplier::PRODUCTS_ASC),
    ));
    assert!(
        order_by(&suppliers).contains(r#"count("products"."id") asc"#),
        "suppliers sorted by product count: {suppliers}"
    );

    let customers = sql(SeaOrmCustomerRepository::sorted(
        Customer::find(),
        Some(sort::customer::ORDERS_DESC),
    ));
    assert!(
        order_by(&customers).contains(r#"count("orders"."id") desc"#),
        "customers sorted by order count: {customers}"
    );
}

/// The customer list renders "spent" with the base currency's scale, so the
/// aggregate must ignore orders priced in another currency — and customers
/// without any order must still appear with a zero total.
#[test]
fn customer_spend_counts_base_currency_orders_only() {
    let query = SeaOrmCustomerRepository::customer_query()
        .into_partial_model::<CustomerDto>()
        .into_statement(DbBackend::Postgres)
        .sql;
    assert!(
        query.contains(r#""currencies"."is_base""#),
        "customer spend reads the joined base-currency flag: {query}"
    );
    assert!(
        query.contains(r#"LEFT JOIN "currencies""#),
        "customers without orders are kept by a LEFT JOIN: {query}"
    );
}

/// A `LIMIT/OFFSET` page is only correct when the order is total: every
/// branch must end with the primary key, otherwise equal keys may swap
/// between two requests and a row is shown twice (or never).
#[test]
fn every_list_sort_breaks_ties_on_the_primary_key() {
    // Walk the same `ALL` slices the repositories advertise, so adding a key
    // to the constants without a match arm (or vice versa) fails here.
    let product_sorts = std::iter::once(None).chain(sort::product::ALL.iter().copied().map(Some));
    for key in product_sorts {
        let query = sql(SeaOrmProductRepository::sorted(Product::find(), key));
        assert!(
            order_by(&query).contains(r#""products"."id""#),
            "sort {key:?} needs a tie-breaker: {query}"
        );
    }

    let category_sorts = std::iter::once(None).chain(sort::category::ALL.iter().copied().map(Some));
    for key in category_sorts {
        let query = sql(SeaOrmCategoryRepository::sorted(Category::find(), key));
        assert!(
            order_by(&query).contains(r#""categories"."id""#),
            "sort {key:?} needs a tie-breaker: {query}"
        );
    }

    let supplier_sorts = std::iter::once(None).chain(sort::supplier::ALL.iter().copied().map(Some));
    for key in supplier_sorts {
        let query = sql(SeaOrmSupplierRepository::sorted(Supplier::find(), key));
        assert!(
            order_by(&query).contains(r#""suppliers"."id""#),
            "sort {key:?} needs a tie-breaker: {query}"
        );
    }

    let customer_sorts = std::iter::once(None).chain(sort::customer::ALL.iter().copied().map(Some));
    for key in customer_sorts {
        let query = sql(SeaOrmCustomerRepository::sorted(Customer::find(), key));
        assert!(
            order_by(&query).contains(r#""customers"."id""#),
            "sort {key:?} needs a tie-breaker: {query}"
        );
    }

    let order_sorts = std::iter::once(None).chain(sort::order::ALL.iter().copied().map(Some));
    for key in order_sorts {
        let query = sql(SeaOrmOrderRepository::sorted(Order::find(), key));
        assert!(
            order_by(&query).contains(r#""orders"."id""#),
            "sort {key:?} needs a tie-breaker: {query}"
        );
    }
}

#[test]
fn every_sort_key_maps_to_its_documented_columns_and_direction() {
    let product_cases = [
        (
            sort::product::NAME,
            r#""products"."name" asc, "products"."id" asc"#,
        ),
        (
            sort::product::NAME_DESC,
            r#""products"."name" desc, "products"."id" desc"#,
        ),
        (
            sort::product::PRICE_ASC,
            r#""products"."price_minor" asc, "products"."name" asc, "products"."id" asc"#,
        ),
        (
            sort::product::PRICE_DESC,
            r#""products"."price_minor" desc, "products"."name" asc, "products"."id" asc"#,
        ),
        (
            sort::product::STOCK_ASC,
            r#""products"."stock" asc, "products"."name" asc, "products"."id" asc"#,
        ),
        (
            sort::product::STOCK_DESC,
            r#""products"."stock" desc, "products"."name" asc, "products"."id" asc"#,
        ),
    ];
    for (key, expected) in product_cases {
        let query = sql(SeaOrmProductRepository::sorted(Product::find(), Some(key)));
        assert_eq!(order_by(&query), expected, "product sort {key}");
    }

    let order_cases = [
        (
            sort::order::OLDEST,
            r#""orders"."order_date" asc, "orders"."id" asc"#,
        ),
        (
            sort::order::TOTAL_ASC,
            r#""orders"."total_amount_minor" asc, "orders"."id" asc"#,
        ),
        (
            sort::order::TOTAL_DESC,
            r#""orders"."total_amount_minor" desc, "orders"."id" desc"#,
        ),
        (
            sort::order::CUSTOMER,
            r#""customers"."last_name" asc, "customers"."first_name" asc, "orders"."id" asc"#,
        ),
        (
            sort::order::CUSTOMER_DESC,
            r#""customers"."last_name" desc, "customers"."first_name" desc, "orders"."id" desc"#,
        ),
    ];
    for (key, expected) in order_cases {
        let query = sql(SeaOrmOrderRepository::sorted(Order::find(), Some(key)));
        assert_eq!(order_by(&query), expected, "order sort {key}");
    }
}

#[test]
fn catalog_sorts_use_the_visible_columns_and_direction() {
    let category_cases: &[(&str, &[&str])] = &[
        (
            sort::category::NAME_DESC,
            &[r#""categories"."name" desc"#, r#""categories"."id" desc"#],
        ),
        (
            sort::category::PRODUCTS_ASC,
            &[r#"count("products"."id") asc"#, r#""categories"."id" asc"#],
        ),
        (
            sort::category::PRODUCTS_DESC,
            &[r#"count("products"."id") desc"#, r#""categories"."id" asc"#],
        ),
    ];
    for (key, fragments) in category_cases {
        let query = sql(SeaOrmCategoryRepository::sorted(
            Category::find(),
            Some(key),
        ));
        for fragment in *fragments {
            assert!(
                order_by(&query).contains(fragment),
                "category sort {key} must contain {fragment}: {query}"
            );
        }
    }

    let customer_cases: &[(&str, &[&str])] = &[
        (
            sort::customer::NAME_DESC,
            &[
                r#""customers"."last_name" desc"#,
                r#""customers"."id" desc"#,
            ],
        ),
        (
            sort::customer::EMAIL,
            &[r#""customers"."email" asc"#, r#""customers"."id" asc"#],
        ),
        (
            sort::customer::EMAIL_DESC,
            &[r#""customers"."email" desc"#, r#""customers"."id" asc"#],
        ),
        (
            sort::customer::ORDERS_ASC,
            &[r#"count("orders"."id") asc"#, r#""customers"."id" asc"#],
        ),
        (
            sort::customer::ORDERS_DESC,
            &[r#"count("orders"."id") desc"#, r#""customers"."id" asc"#],
        ),
    ];
    for (key, fragments) in customer_cases {
        let query = sql(SeaOrmCustomerRepository::sorted(
            Customer::find(),
            Some(key),
        ));
        for fragment in *fragments {
            assert!(
                order_by(&query).contains(fragment),
                "customer sort {key} must contain {fragment}: {query}"
            );
        }
    }

    let supplier_cases: &[(&str, &[&str])] = &[
        (
            sort::supplier::NAME_DESC,
            &[r#""suppliers"."name" desc"#, r#""suppliers"."id" desc"#],
        ),
        (
            sort::supplier::PRODUCTS_ASC,
            &[r#"count("products"."id") asc"#, r#""suppliers"."id" asc"#],
        ),
        (
            sort::supplier::PRODUCTS_DESC,
            &[r#"count("products"."id") desc"#, r#""suppliers"."id" asc"#],
        ),
    ];
    for (key, fragments) in supplier_cases {
        let query = sql(SeaOrmSupplierRepository::sorted(
            Supplier::find(),
            Some(key),
        ));
        for fragment in *fragments {
            assert!(
                order_by(&query).contains(fragment),
                "supplier sort {key} must contain {fragment}: {query}"
            );
        }
    }
}

#[test]
fn order_sorts_use_the_visible_columns_and_keep_a_tie_breaker() {
    let by_total = sql(SeaOrmOrderRepository::sorted(
        Order::find(),
        Some(sort::order::TOTAL_DESC),
    ));
    let total_order = order_by(&by_total);
    assert!(
        total_order.contains(r#""orders"."total_amount_minor" desc"#)
            && total_order.ends_with(r#""orders"."id" desc"#),
        "orders sorted by total: {by_total}"
    );

    let by_customer = sql(SeaOrmOrderRepository::sorted(
        Order::find(),
        Some(sort::order::CUSTOMER),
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

/// `None` and the documented default key must produce identical SQL; a drift
/// here would make the endpoint sort differently before and after a client
/// sends the default explicitly.
#[test]
fn an_omitted_sort_equals_the_documented_default() {
    assert_eq!(
        order_by(&sql(SeaOrmProductRepository::sorted(Product::find(), None))),
        order_by(&sql(SeaOrmProductRepository::sorted(
            Product::find(),
            Some(sort::product::DEFAULT)
        )))
    );
    assert_eq!(
        order_by(&sql(SeaOrmOrderRepository::sorted(Order::find(), None))),
        order_by(&sql(SeaOrmOrderRepository::sorted(
            Order::find(),
            Some(sort::order::DEFAULT)
        )))
    );
    assert_eq!(
        order_by(&sql(SeaOrmCategoryRepository::sorted(
            Category::find(),
            None
        ))),
        order_by(&sql(SeaOrmCategoryRepository::sorted(
            Category::find(),
            Some(sort::category::DEFAULT)
        )))
    );
}

#[test]
fn every_sort_list_contains_its_default_exactly_once() {
    let catalogues: [&[&str]; 5] = [
        sort::product::ALL,
        sort::category::ALL,
        sort::supplier::ALL,
        sort::customer::ALL,
        sort::order::ALL,
    ];
    let defaults = [
        sort::product::DEFAULT,
        sort::category::DEFAULT,
        sort::supplier::DEFAULT,
        sort::customer::DEFAULT,
        sort::order::DEFAULT,
    ];
    for (keys, default) in catalogues.into_iter().zip(defaults) {
        assert_eq!(
            keys.iter().filter(|key| **key == default).count(),
            1,
            "the default {default:?} must be advertised once"
        );
        let unique: std::collections::BTreeSet<_> = keys.iter().collect();
        assert_eq!(
            unique.len(),
            keys.len(),
            "a sort key is duplicated in {keys:?}"
        );
    }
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
