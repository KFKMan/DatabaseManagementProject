//! ============================================================================
//! Table: `order_items`
//! ----------------------------------------------------------------------------
//! One line of an order: which product, how many units, at which unit price.
//! Deleting an order cascades to its lines. A product cannot be deleted while
//! a line still references it: order history is kept, because removing sold
//! lines would leave the order header total inconsistent.
//!
//! Constraints:
//!   * `id`         — auto-incrementing INTEGER primary key
//!   * `order_id`   — FK → orders.id,   NOT NULL, ON DELETE CASCADE
//!   * `product_id` — FK → products.id, NOT NULL, ON DELETE RESTRICT (migration 6)
//!   * `quantity`   — INTEGER, NOT NULL, CHECK (quantity > 0)
//!   * `unit_price_minor` — BIGINT, NOT NULL, CHECK (> 0) — integer minor units
//!   * `currency_code`    — CHAR(3), NOT NULL, FK → currencies.code
//!
//! ============================================================================

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize, ToSchema)]
#[sea_orm(table_name = "order_items")]
pub struct Model {
    /// Auto-increment primary key (requirement V).
    #[sea_orm(primary_key, auto_increment = true)]
    pub id: i32,

    /// FK → orders.id. CASCADE: order deleted → lines deleted.
    pub order_id: i32,

    /// FK → products.id. RESTRICT: a product with order history is protected.
    pub product_id: i32,

    /// How many units were bought. Must be > 0 (CHECK constraint).
    pub quantity: i32,

    /// Price per unit *at the moment of sale* (prices change, history must
    /// not), in the currency's minor unit. Must be > 0 (CHECK constraint).
    pub unit_price_minor: i64,

    /// ISO-4217 code the line was priced in (FK → currencies.code).
    #[sea_orm(column_type = "Char(Some(3))")]
    pub currency_code: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    /// The order this line belongs to.
    #[sea_orm(
        belongs_to = "super::order::Entity",
        from = "Column::OrderId",
        to = "super::order::Column::Id"
    )]
    Order,
    /// The product that was bought.
    #[sea_orm(
        belongs_to = "super::product::Entity",
        from = "Column::ProductId",
        to = "super::product::Column::Id"
    )]
    Product,
    /// The currency the line is priced in.
    #[sea_orm(
        belongs_to = "super::currency::Entity",
        from = "Column::CurrencyCode",
        to = "super::currency::Column::Code"
    )]
    Currency,
}

impl Related<super::order::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Order.def()
    }
}

impl Related<super::product::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Product.def()
    }
}

impl Related<super::currency::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Currency.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
