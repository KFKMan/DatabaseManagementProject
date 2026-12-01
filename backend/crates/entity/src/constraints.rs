//! Names of the database objects the application refers to by name.
//!
//! The migrations create these objects and the server's RFC 9457 mapper turns
//! the resulting errors into human sentences. Keeping the spellings here means
//! renaming a constraint is a single edit instead of two files silently
//! drifting apart (a mismatch would degrade a precise 409 into a generic one).

/// Foreign keys implemented as RESTRICT: the parent row cannot disappear while
/// children still point at it.
pub const FK_PRODUCTS_CATEGORY: &str = "fk_products_category";
pub const FK_PRODUCTS_SUPPLIER: &str = "fk_products_supplier";
pub const FK_PRODUCTS_CURRENCY: &str = "fk_products_currency";
pub const FK_ORDERS_CUSTOMER: &str = "fk_orders_customer";
pub const FK_ORDERS_CURRENCY: &str = "fk_orders_currency";
pub const FK_ORDER_ITEMS_ORDER: &str = "fk_order_items_order";
pub const FK_ORDER_ITEMS_PRODUCT: &str = "fk_order_items_product";
pub const FK_ORDER_ITEMS_CURRENCY: &str = "fk_order_items_currency";

/// Prefix shared by every product foreign key. SQLite reports only
/// `FOREIGN KEY constraint failed`, so the error mapper also matches this
/// family name in the PostgreSQL message.
pub const FK_PRODUCTS_PREFIX: &str = "fk_products";
