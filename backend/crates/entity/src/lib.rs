//! ============================================================================
//! Entity crate root — one module per database table.
//!
//! Tables (7):
//!   * `currency`   — ISO-4217 metadata: symbol + how many minor units
//!   * `category`   — product families (e.g. "Dairy", "Electronics")
//!   * `supplier`   — the companies that deliver goods to the store
//!   * `product`    — items on sale (FK → category, FK → supplier, FK → currency)
//!   * `customer`   — registered shoppers
//!   * `order`      — a purchase made by one customer (FK → customer)
//!   * `order_item` — one line of an order (FK → order, FK → product)
//!
//! Money is stored as an INTEGER count of minor units plus a currency code —
//! never a float and never an opaque NUMERIC whose scale has to be guessed.
//!
//! Foreign-key behaviour (important for requirement VIII "delete in parallel"):
//!   customer  ──cascade──▶ order ──cascade──▶ order_item
//!   product   ──restrict─▶ order_item   (order history is preserved)
//!   category  ──restrict─▶ product      (guarded in the API)
//!   supplier  ──restrict─▶ product      (guarded in the API)
//! ============================================================================

pub mod category;
pub mod constraints;
pub mod currency;
pub mod customer;
pub mod order;
pub mod order_item;
pub mod product;
pub mod supplier;

/// Convenience pre-import so the server can do `use entity::prelude::*;`
pub mod prelude {
    pub use super::category::{Entity as Category, Model as CategoryModel};
    pub use super::currency::{Entity as Currency, Model as CurrencyModel};
    pub use super::customer::{Entity as Customer, Model as CustomerModel};
    pub use super::order::{Entity as Order, Model as OrderModel, OrderStatus};
    pub use super::order_item::{Entity as OrderItem, Model as OrderItemModel};
    pub use super::product::{Entity as Product, Model as ProductModel};
    pub use super::supplier::{Entity as Supplier, Model as SupplierModel};
}
