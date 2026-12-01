//! ============================================================================
//! Table: `products`
//! ----------------------------------------------------------------------------
//! The items the store sells. Each product references exactly one category
//! and one supplier (foreign keys with real referential integrity).
//!
//! Constraints:
//!   * `id`          — auto-incrementing INTEGER primary key
//!   * `name`        — VARCHAR(150), NOT NULL
//!   * `barcode`     — VARCHAR(32),  NOT NULL, UNIQUE (EAN-13 style)
//!   * `price_minor` — BIGINT, NOT NULL, CHECK (price_minor > 0), integer minor
//!     units (kuruş), never a float
//!   * `currency_code` — CHAR(3), NOT NULL, FK → currencies.code
//!   * `stock`       — INTEGER, NOT NULL, CHECK (stock >= 0)
//!   * `category_id` — FK → categories.id, NOT NULL
//!   * `supplier_id` — FK → suppliers.id,  NOT NULL
//!
//! NOTE: the CHECK constraints are declared in the `migration` crate because
//! SeaORM's entity derive does not model CHECKs; the migration is still
//! code-first — the whole DDL is produced from Rust.
//!
//! ============================================================================

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize, ToSchema)]
#[sea_orm(table_name = "products")]
pub struct Model {
    /// Auto-increment primary key (requirement V).
    #[sea_orm(primary_key, auto_increment = true)]
    pub id: i32,

    /// Product display name, e.g. "Milk 1L".
    #[sea_orm(column_type = "String(StringLen::N(150))")]
    pub name: String,

    /// EAN barcode string, unique across the store.
    #[sea_orm(
        column_type = "String(StringLen::N(32))",
        unique_key = "uq_products_barcode"
    )]
    pub barcode: String,

    /// Sale price in the currency's *minor* unit (kuruş for TRY): 21.50 TRY
    /// is stored as 2150. Always > 0 thanks to a database CHECK constraint,
    /// and exact because it is an integer.
    pub price_minor: i64,

    /// ISO-4217 code of the price above (FK → currencies.code).
    #[sea_orm(column_type = "Char(Some(3))")]
    pub currency_code: String,

    /// Units currently on the shelf, never negative (CHECK constraint).
    pub stock: i32,

    /// FK → categories.id. Deleting the *last* category is refused while
    /// products still reference it (RESTRICT — enforced by the database).
    pub category_id: i32,

    /// FK → suppliers.id. Same RESTRICT behaviour as category_id.
    pub supplier_id: i32,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    /// The category this product belongs to.
    #[sea_orm(
        belongs_to = "super::category::Entity",
        from = "Column::CategoryId",
        to = "super::category::Column::Id"
    )]
    Category,
    /// The supplier this product is bought from.
    #[sea_orm(
        belongs_to = "super::supplier::Entity",
        from = "Column::SupplierId",
        to = "super::supplier::Column::Id"
    )]
    Supplier,
    /// The currency the price is expressed in.
    #[sea_orm(
        belongs_to = "super::currency::Entity",
        from = "Column::CurrencyCode",
        to = "super::currency::Column::Code"
    )]
    Currency,
    /// Every order line references one product.
    #[sea_orm(has_many = "super::order_item::Entity")]
    OrderItem,
}

impl Related<super::category::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Category.def()
    }
}

impl Related<super::supplier::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Supplier.def()
    }
}

impl Related<super::currency::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Currency.def()
    }
}

impl Related<super::order_item::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::OrderItem.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
