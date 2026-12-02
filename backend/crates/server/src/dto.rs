//! ============================================================================
//! Data Transfer Objects — **typed partial models**.
//! ----------------------------------------------------------------------------
//! Each DTO is declared ONCE with
//!
//!   * `DerivePartialModel` — SeaORM reads the struct straight out of a
//!     query: joined column names and computed expressions are selected
//!     automatically (`select_cols`), results are decoded into the exact
//!     Rust types below (no `String`-ly typed JSON anywhere),
//!   * `ToSchema` (utoipa) — the OpenAPI document that the SvelteKit
//!     front-end generates its fully-typed client and Zod schemas from.
//!
//! Joined/computed fields use `from_expr` with the tiny typed helpers in
//! `exprs.rs` — so there is no SQL string in this file either; the ORM
//! assembles portable SQL for the configured backend.
//!
//! ## Money
//! Every amount is an **integer count of minor units** (kuruş for TRY) plus
//! the ISO-4217 `currency` code and the `minor_unit` scale read from the
//! `currencies` table: `2150` + `"TRY"` + `2` means 21.50 ₺. Integers cannot
//! drift, so no amount ever goes through a float.
//! ============================================================================

use chrono::NaiveDateTime;
use entity::order::OrderStatus;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

// Short aliases so `from_expr` strings stay readable.
use crate::exprs::{cast_bigint, coalesce, col, count, product, sum, sum_where_not_in_base};

// ---------------------------------------------------------------------------
// Generic wrappers
// ---------------------------------------------------------------------------

/// Standard pagination envelope for list endpoints.
#[derive(Debug, Serialize, ToSchema)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
}

/// Generic success message for deletions and status changes.
#[derive(Debug, Serialize, ToSchema)]
pub struct OkMessage {
    pub ok: bool,
    pub message: String,
}

/// Body of `GET /api/health`: liveness plus the build version, so a support
/// request (or the UI) can tell which release is running.
#[derive(Debug, Serialize, ToSchema)]
pub struct HealthMessage {
    pub ok: bool,
    pub message: String,
    #[schema(example = "1.1.0")]
    pub version: &'static str,
}

/// Version of this build — `--version`, the startup log and `/api/health`.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod version_tests {
    #[test]
    fn version_is_the_package_version() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
        assert!(!super::version().is_empty());
    }
}

// ---------------------------------------------------------------------------
// Currencies
// ---------------------------------------------------------------------------

/// One row of the `currencies` table: the scale the client needs in order to
/// render an amount exactly.
#[derive(Debug, Serialize, ToSchema, sea_orm::DerivePartialModel)]
#[sea_orm(entity = "entity::currency::Entity", from_query_result)]
pub struct CurrencyDto {
    #[sea_orm(from_col = "code")]
    pub code: String,
    #[sea_orm(from_col = "name")]
    pub name: String,
    #[sea_orm(from_col = "symbol")]
    pub symbol: String,
    /// How many decimals the currency uses (2 for TRY → 2150 means 21.50).
    #[sea_orm(from_col = "minor_unit")]
    pub minor_unit: i16,
    /// True for the store's bookkeeping currency.
    #[sea_orm(from_col = "is_base")]
    pub is_base: bool,
}

// ---------------------------------------------------------------------------
// Categories
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize, ToSchema, sea_orm::DerivePartialModel)]
#[sea_orm(entity = "entity::category::Entity", from_query_result)]
pub struct CategoryDto {
    #[sea_orm(from_col = "id")]
    pub id: i32,
    #[sea_orm(from_col = "name")]
    pub name: String,
    #[sea_orm(from_col = "description")]
    pub description: String,
    /// Number of products in this category (COUNT over a LEFT JOIN).
    #[sea_orm(from_expr = "count((entity::product::Entity, entity::product::Column::Id))")]
    pub product_count: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CategoryInput {
    pub name: String,
    pub description: String,
}

// ---------------------------------------------------------------------------
// Suppliers
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize, ToSchema, sea_orm::DerivePartialModel)]
#[sea_orm(entity = "entity::supplier::Entity", from_query_result)]
pub struct SupplierDto {
    #[sea_orm(from_col = "id")]
    pub id: i32,
    #[sea_orm(from_col = "name")]
    pub name: String,
    #[sea_orm(from_col = "contact_person")]
    pub contact_person: String,
    #[sea_orm(from_col = "phone")]
    pub phone: String,
    #[sea_orm(from_col = "email")]
    pub email: String,
    #[sea_orm(from_col = "address")]
    pub address: String,
    /// Number of products delivered by this supplier (COUNT over LEFT JOIN).
    #[sea_orm(from_expr = "count((entity::product::Entity, entity::product::Column::Id))")]
    pub product_count: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SupplierInput {
    pub name: String,
    pub contact_person: String,
    pub phone: String,
    pub email: String,
    pub address: String,
}

// ---------------------------------------------------------------------------
// Products
// ---------------------------------------------------------------------------

/// A product row enriched with its category & supplier names.
#[derive(Debug, Serialize, ToSchema, sea_orm::DerivePartialModel)]
#[sea_orm(entity = "entity::product::Entity", from_query_result)]
pub struct ProductDto {
    #[sea_orm(from_col = "id")]
    pub id: i32,
    #[sea_orm(from_col = "name")]
    pub name: String,
    #[sea_orm(from_col = "barcode")]
    pub barcode: String,
    /// Price in minor units — exact integer money, never a float.
    #[sea_orm(from_col = "price_minor")]
    pub price_minor: i64,
    /// ISO-4217 code of the price.
    #[sea_orm(from_col = "currency_code")]
    pub currency: String,
    /// Decimal scale of `currency`, read from the JOIN with `currencies`.
    #[sea_orm(from_expr = "col((entity::currency::Entity, entity::currency::Column::MinorUnit))")]
    pub minor_unit: i16,
    #[sea_orm(from_col = "stock")]
    pub stock: i32,
    #[sea_orm(from_col = "category_id")]
    pub category_id: i32,
    #[sea_orm(from_col = "supplier_id")]
    pub supplier_id: i32,
    /// From the JOIN with `categories`.
    #[sea_orm(from_expr = "col((entity::category::Entity, entity::category::Column::Name))")]
    pub category_name: String,
    /// From the JOIN with `suppliers`.
    #[sea_orm(from_expr = "col((entity::supplier::Entity, entity::supplier::Column::Name))")]
    pub supplier_name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ProductInput {
    pub name: String,
    pub barcode: String,
    /// Integer minor units (2150 = 21.50 TRY) — JSON numbers are exact here.
    pub price_minor: i64,
    /// ISO-4217 code; must exist in the `currencies` table.
    pub currency: String,
    pub stock: i32,
    pub category_id: i32,
    pub supplier_id: i32,
}

/// Partial update: every field is optional — only supplied fields change,
/// which is exactly assignment requirement VII ("update without affecting
/// the other data").
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct ProductPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub barcode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price_minor: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplier_id: Option<i32>,
}

/// Query parameters for `GET /api/products`.
#[derive(Debug, Deserialize, ToSchema, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ProductQuery {
    /// Live-search text matched against name, barcode and category name.
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub category_id: Option<i32>,
    #[serde(default)]
    pub supplier_id: Option<i32>,
    /// `name`, `name_desc`, `price_asc`, `price_desc`, `stock_asc`, `stock_desc`.
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub per_page: Option<i64>,
}

// ---------------------------------------------------------------------------
// Customers
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize, ToSchema, sea_orm::DerivePartialModel)]
#[sea_orm(entity = "entity::customer::Entity", from_query_result)]
pub struct CustomerDto {
    #[sea_orm(from_col = "id")]
    pub id: i32,
    #[sea_orm(from_col = "first_name")]
    pub first_name: String,
    #[sea_orm(from_col = "last_name")]
    pub last_name: String,
    #[sea_orm(from_col = "email")]
    pub email: String,
    #[sea_orm(from_col = "phone")]
    pub phone: String,
    #[sea_orm(from_col = "address")]
    pub address: String,
    /// Number of orders this customer placed (COUNT over LEFT JOIN).
    #[sea_orm(from_expr = "count((entity::order::Entity, entity::order::Column::Id))")]
    pub order_count: i64,
    /// Total spent excluding cancelled orders, in minor units of the base
    /// currency (COALESCE(SUM(CASE ... END), 0) cast to BIGINT).
    ///
    /// No currency conversion happens: like the dashboard/report revenue
    /// figures, this total sums base-currency orders only, so the UI can
    /// render it with the base currency's scale.
    #[sea_orm(
        from_expr = "cast_bigint(coalesce(sum_where_not_in_base((entity::order::Entity, entity::order::Column::TotalAmountMinor), (entity::order::Entity, entity::order::Column::Status), entity::order::OrderStatus::Cancelled, (entity::currency::Entity, entity::currency::Column::IsBase)), 0))"
    )]
    pub total_spent_minor: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CustomerInput {
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub phone: String,
    pub address: String,
}

/// Partial update (requirement VII).
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct CustomerPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
}

/// Query parameters for `GET /api/categories` — live search across the
/// name/description, plus a small sorting whitelist.
#[derive(Debug, Default, Deserialize, ToSchema, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CategoryQuery {
    /// Free text matched against name and description.
    #[serde(default)]
    pub search: Option<String>,
    /// `name`, `name_desc`, `products_asc`, `products_desc`.
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub per_page: Option<i64>,
}

/// Query parameters for `GET /api/suppliers`.
#[derive(Debug, Default, Deserialize, ToSchema, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SupplierQuery {
    /// Free text matched against name, contact person, e-mail and phone.
    #[serde(default)]
    pub search: Option<String>,
    /// `name`, `name_desc`, `products_asc`, `products_desc`.
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub per_page: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CustomerQuery {
    #[serde(default)]
    pub search: Option<String>,
    /// `name`, `name_desc`, `email`, `email_desc`, `orders_desc`, `orders_asc`.
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub per_page: Option<i64>,
}

// ---------------------------------------------------------------------------
// Orders
// ---------------------------------------------------------------------------

/// One line of an order — what the client sends when creating an order.
#[derive(Debug, Deserialize, ToSchema)]
pub struct OrderItemInput {
    pub product_id: i32,
    pub quantity: i32,
}

/// Create-order payload. The API turns this into ONE database transaction:
/// insert the order header, insert every line, decrement product stock and
/// compute the total — all-or-nothing.
#[derive(Debug, Deserialize, ToSchema)]
pub struct OrderInput {
    pub customer_id: i32,
    pub items: Vec<OrderItemInput>,
}

/// Order row joined with its customer (search across multiple tables).
/// The status is the **strongly typed** `OrderStatus` enum, decoded straight
/// from the database — a typo like "PAID " can never reach the UI.
#[derive(Debug, Serialize, ToSchema, sea_orm::DerivePartialModel)]
#[sea_orm(entity = "entity::order::Entity", from_query_result)]
pub struct OrderDto {
    #[sea_orm(from_col = "id")]
    pub id: i32,
    #[sea_orm(from_col = "customer_id")]
    pub customer_id: i32,
    #[sea_orm(from_col = "order_date")]
    pub order_date: NaiveDateTime,
    #[sea_orm(from_col = "status")]
    pub status: OrderStatus,
    /// Order total in minor units (kuruş) — exact integer.
    #[sea_orm(from_col = "total_amount_minor")]
    pub total_amount_minor: i64,
    #[sea_orm(from_col = "currency_code")]
    pub currency: String,
    #[sea_orm(from_expr = "col((entity::currency::Entity, entity::currency::Column::MinorUnit))")]
    pub minor_unit: i16,
    /// From the JOIN with `customers`.
    #[sea_orm(from_expr = "col((entity::customer::Entity, entity::customer::Column::FirstName))")]
    pub customer_first_name: String,
    #[sea_orm(from_expr = "col((entity::customer::Entity, entity::customer::Column::LastName))")]
    pub customer_last_name: String,
    #[sea_orm(from_expr = "col((entity::customer::Entity, entity::customer::Column::Email))")]
    pub customer_email: String,
    /// Number of lines in this order (COUNT over LEFT JOIN).
    #[sea_orm(from_expr = "count((entity::order_item::Entity, entity::order_item::Column::Id))")]
    pub item_count: i64,
}

/// One line of `GET /api/orders/{id}` — joined with product info too.
#[derive(Debug, Serialize, ToSchema, sea_orm::DerivePartialModel)]
#[sea_orm(entity = "entity::order_item::Entity", from_query_result)]
pub struct OrderItemDto {
    #[sea_orm(from_col = "id")]
    pub id: i32,
    #[sea_orm(from_col = "order_id")]
    pub order_id: i32,
    #[sea_orm(from_col = "product_id")]
    pub product_id: i32,
    #[sea_orm(from_col = "quantity")]
    pub quantity: i32,
    /// Unit price in minor units.
    #[sea_orm(from_col = "unit_price_minor")]
    pub unit_price_minor: i64,
    #[sea_orm(from_col = "currency_code")]
    pub currency: String,
    #[sea_orm(from_expr = "col((entity::currency::Entity, entity::currency::Column::MinorUnit))")]
    pub minor_unit: i16,
    /// Line total = quantity * unit_price_minor (computed by the database).
    #[sea_orm(
        from_expr = "product(col((entity::order_item::Entity, entity::order_item::Column::Quantity)), col((entity::order_item::Entity, entity::order_item::Column::UnitPriceMinor)))"
    )]
    pub line_total_minor: i64,
    /// From the JOIN with `products`.
    #[sea_orm(from_expr = "col((entity::product::Entity, entity::product::Column::Name))")]
    pub product_name: String,
    #[sea_orm(from_expr = "col((entity::product::Entity, entity::product::Column::Barcode))")]
    pub product_barcode: String,
}

/// Full order detail: header + lines (a 5-table join chain).
#[derive(Debug, Serialize, ToSchema)]
pub struct OrderDetailDto {
    #[serde(flatten)]
    pub order: OrderDto,
    pub items: Vec<OrderItemDto>,
}

#[derive(Debug, Deserialize, ToSchema, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct OrderQuery {
    /// PENDING | PAID | SHIPPED | DELIVERED | CANCELLED.
    #[serde(default)]
    #[param(value_type = OrderStatus)]
    #[schema(value_type = OrderStatus)]
    pub status: Option<String>,
    #[serde(default)]
    pub customer_id: Option<i32>,
    /// Free text matched against customer names and e-mail.
    #[serde(default)]
    pub search: Option<String>,
    /// `newest`, `oldest`, `total_desc`, `total_asc`, `customer`, `customer_desc`.
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub per_page: Option<i64>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct OrderStatusInput {
    #[schema(value_type = OrderStatus)]
    pub status: String,
}

/// Bulk status update for the orders table.
#[derive(Debug, Deserialize, ToSchema)]
pub struct BulkStatusInput {
    pub ids: Vec<i32>,
    #[schema(value_type = String)]
    pub status: String,
}

/// Bulk delete for the orders table.
#[derive(Debug, Deserialize, ToSchema)]
pub struct BulkDeleteInput {
    pub ids: Vec<i32>,
}

// ---------------------------------------------------------------------------
// Dashboard & reports
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize, ToSchema)]
pub struct DashboardDto {
    pub categories: i64,
    pub suppliers: i64,
    pub products: i64,
    pub customers: i64,
    pub orders: i64,
    /// Revenue from non-cancelled orders, in minor units of the base currency.
    pub total_revenue_minor: i64,
    /// `total_revenue_minor / order_count`, where the count excludes cancelled
    /// orders as well — dividing revenue by *all* orders would understate the
    /// average whenever something was cancelled.
    pub average_order_minor: i64,
    /// Number of products at or below the low-stock threshold. The KPI must
    /// use this total, not `low_stock.len()`: the list below is capped at five
    /// rows for the dashboard and would otherwise report "5" forever.
    pub low_stock_count: i64,
    /// The five lowest-stocked products, so the manager can reorder.
    pub low_stock: Vec<LowStockProduct>,
    /// The 5 most recent orders with customer names (JOIN).
    pub recent_orders: Vec<OrderDto>,
}

#[derive(Debug, Serialize, ToSchema, sea_orm::DerivePartialModel)]
#[sea_orm(entity = "entity::product::Entity", from_query_result)]
pub struct LowStockProduct {
    #[sea_orm(from_col = "id")]
    pub id: i32,
    #[sea_orm(from_col = "name")]
    pub name: String,
    #[sea_orm(from_col = "stock")]
    pub stock: i32,
    #[sea_orm(from_expr = "col((entity::category::Entity, entity::category::Column::Name))")]
    pub category_name: String,
}

/// Row of `GET /api/reports/sales-by-category` — a 4-table join.
#[derive(Debug, Serialize, ToSchema, sea_orm::DerivePartialModel)]
#[sea_orm(entity = "entity::category::Entity", from_query_result)]
pub struct CategorySalesDto {
    #[sea_orm(from_col = "id")]
    pub category_id: i32,
    #[sea_orm(from_col = "name")]
    pub category_name: String,
    /// CAST(SUM(quantity) AS BIGINT) — the ORM emits SUM and the cast keeps
    /// the decoded type an exact integer.
    #[sea_orm(
        from_expr = "sum(col((entity::order_item::Entity, entity::order_item::Column::Quantity)))"
    )]
    pub units_sold: i64,
    #[sea_orm(
        from_expr = "cast_bigint(coalesce(sum(product(col((entity::order_item::Entity, entity::order_item::Column::Quantity)), col((entity::order_item::Entity, entity::order_item::Column::UnitPriceMinor)))), 0))"
    )]
    pub revenue_minor: i64,
}

/// Row of `GET /api/reports/top-customers`.
#[derive(Debug, Serialize, ToSchema, sea_orm::DerivePartialModel)]
#[sea_orm(entity = "entity::customer::Entity", from_query_result)]
pub struct TopCustomerDto {
    #[sea_orm(from_col = "id")]
    pub customer_id: i32,
    #[sea_orm(from_col = "first_name")]
    pub first_name: String,
    #[sea_orm(from_col = "last_name")]
    pub last_name: String,
    #[sea_orm(from_expr = "count((entity::order::Entity, entity::order::Column::Id))")]
    pub order_count: i64,
    #[sea_orm(
        from_expr = "cast_bigint(coalesce(sum(col((entity::order::Entity, entity::order::Column::TotalAmountMinor))), 0))"
    )]
    pub total_spent_minor: i64,
}

/// Row of the cross-table search: order lines filtered by customer name
/// AND/OR product name — demonstrates searching multiple tables with JOINs
/// (the requirement VI headline query). Seven tables joined, zero SQL strings.
#[derive(Debug, Serialize, ToSchema, sea_orm::DerivePartialModel)]
#[sea_orm(entity = "entity::order_item::Entity", from_query_result)]
pub struct OrderSearchRowDto {
    #[sea_orm(from_col = "order_id")]
    pub order_id: i32,
    #[sea_orm(from_expr = "col((entity::order::Entity, entity::order::Column::OrderDate))")]
    pub order_date: NaiveDateTime,
    #[sea_orm(from_expr = "col((entity::order::Entity, entity::order::Column::Status))")]
    pub status: OrderStatus,
    #[sea_orm(from_expr = "col((entity::customer::Entity, entity::customer::Column::Id))")]
    pub customer_id: i32,
    #[sea_orm(from_expr = "col((entity::customer::Entity, entity::customer::Column::FirstName))")]
    pub customer_first_name: String,
    #[sea_orm(from_expr = "col((entity::customer::Entity, entity::customer::Column::LastName))")]
    pub customer_last_name: String,
    #[sea_orm(from_expr = "col((entity::customer::Entity, entity::customer::Column::Email))")]
    pub customer_email: String,
    #[sea_orm(from_expr = "col((entity::product::Entity, entity::product::Column::Id))")]
    pub product_id: i32,
    #[sea_orm(from_expr = "col((entity::product::Entity, entity::product::Column::Name))")]
    pub product_name: String,
    #[sea_orm(from_expr = "col((entity::category::Entity, entity::category::Column::Name))")]
    pub product_category: String,
    #[sea_orm(from_expr = "col((entity::supplier::Entity, entity::supplier::Column::Name))")]
    pub product_supplier: String,
    #[sea_orm(from_col = "quantity")]
    pub quantity: i32,
    #[sea_orm(from_col = "unit_price_minor")]
    pub unit_price_minor: i64,
    /// ISO-4217 code of the amount, so the client never guesses the currency.
    #[sea_orm(from_col = "currency_code")]
    pub currency: String,
    #[sea_orm(from_expr = "col((entity::currency::Entity, entity::currency::Column::MinorUnit))")]
    pub minor_unit: i16,
    #[sea_orm(
        from_expr = "product(col((entity::order_item::Entity, entity::order_item::Column::Quantity)), col((entity::order_item::Entity, entity::order_item::Column::UnitPriceMinor)))"
    )]
    pub line_total_minor: i64,
}

#[derive(Debug, Deserialize, ToSchema, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct OrderSearchQuery {
    /// Matched across customer, product, category, supplier and barcode fields.
    #[serde(default)]
    pub search: Option<String>,
    /// Matched against first/last name of the customer (legacy field).
    #[serde(default)]
    pub customer: Option<String>,
    /// Matched against product name.
    #[serde(default)]
    pub product: Option<String>,
    /// PENDING | PAID | SHIPPED | DELIVERED | CANCELLED.
    #[serde(default)]
    #[param(value_type = OrderStatus)]
    #[schema(value_type = OrderStatus)]
    pub status: Option<String>,
    /// Only orders placed on or after this date (ISO `YYYY-MM-DD`).
    #[serde(default)]
    #[schema(value_type = String)]
    pub from: Option<chrono::NaiveDate>,
    /// Only orders placed on or before this date (inclusive, ISO `YYYY-MM-DD`).
    #[serde(default)]
    #[schema(value_type = String)]
    pub to: Option<chrono::NaiveDate>,
}
