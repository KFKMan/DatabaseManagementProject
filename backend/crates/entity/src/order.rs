//! ============================================================================
//! Table: `orders`
//! ----------------------------------------------------------------------------
//! One purchase made by one customer. The order lines live in `order_items`
//! and CASCADE with the order; the customer also CASCADES to orders.
//!
//! Constraints:
//!   * `id`           — auto-incrementing INTEGER primary key
//!   * `customer_id`  — FK → customers.id, NOT NULL
//!   * `order_date`   — TIMESTAMP, NOT NULL, DEFAULT now()
//!   * `status`       — VARCHAR(20), NOT NULL, CHECK (status ∈ 5 states)
//!   * `total_amount_minor` — BIGINT, NOT NULL, CHECK (>= 0), summed from the
//!     order lines in integer minor units
//!   * `currency_code`      — CHAR(3), NOT NULL, FK → currencies.code
//!
//! ============================================================================

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};
use std::fmt;
use utoipa::ToSchema;

/// The five states an order can be in. Stored as the plain strings below in
/// the database via SeaORM's `ActiveEnum` mechanism.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, EnumIter, DeriveActiveEnum, Serialize, Deserialize, ToSchema,
)]
#[sea_orm(rs_type = "String", db_type = "String(StringLen::N(20))")]
#[serde(rename_all = "UPPERCASE")]
pub enum OrderStatus {
    /// Basket created, payment not received yet.
    #[sea_orm(string_value = "PENDING")]
    Pending,
    /// Money received, goods not shipped.
    #[sea_orm(string_value = "PAID")]
    Paid,
    /// On the delivery van.
    #[sea_orm(string_value = "SHIPPED")]
    Shipped,
    /// In the hands of the customer — the happy end.
    #[sea_orm(string_value = "DELIVERED")]
    Delivered,
    /// Money returned, order abandoned.
    #[sea_orm(string_value = "CANCELLED")]
    Cancelled,
}

impl fmt::Display for OrderStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OrderStatus::Pending => write!(f, "PENDING"),
            OrderStatus::Paid => write!(f, "PAID"),
            OrderStatus::Shipped => write!(f, "SHIPPED"),
            OrderStatus::Delivered => write!(f, "DELIVERED"),
            OrderStatus::Cancelled => write!(f, "CANCELLED"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize, ToSchema)]
#[sea_orm(table_name = "orders")]
pub struct Model {
    /// Auto-increment primary key (requirement V).
    #[sea_orm(primary_key, auto_increment = true)]
    pub id: i32,

    /// FK → customers.id. When the customer row is deleted, the database
    /// deletes the orders (and their items) automatically — ON DELETE CASCADE.
    pub customer_id: i32,

    /// When the basket was created. Defaults to `now()` in the database.
    pub order_date: DateTime,

    /// Lifecycle state of the order (CHECK constraint in the migration).
    pub status: OrderStatus,

    /// Sum of all `order_items` lines in the currency's minor unit (kuruş),
    /// kept up to date by the API inside a transaction. Never negative
    /// (CHECK constraint) and exact, because it is an integer.
    pub total_amount_minor: i64,

    /// ISO-4217 code of the total (FK → currencies.code).
    #[sea_orm(column_type = "Char(Some(3))")]
    pub currency_code: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    /// The customer who placed this order.
    #[sea_orm(
        belongs_to = "super::customer::Entity",
        from = "Column::CustomerId",
        to = "super::customer::Column::Id"
    )]
    Customer,
    /// The lines of this order.
    #[sea_orm(has_many = "super::order_item::Entity")]
    OrderItem,
    /// The currency the order is booked in.
    #[sea_orm(
        belongs_to = "super::currency::Entity",
        from = "Column::CurrencyCode",
        to = "super::currency::Column::Code"
    )]
    Currency,
}

impl Related<super::customer::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Customer.def()
    }
}

impl Related<super::order_item::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::OrderItem.def()
    }
}

impl Related<super::currency::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Currency.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}

#[cfg(test)]
mod tests {
    use super::OrderStatus;

    #[test]
    fn display_uses_the_wire_values() {
        assert_eq!(OrderStatus::Pending.to_string(), "PENDING");
        assert_eq!(OrderStatus::Paid.to_string(), "PAID");
        assert_eq!(OrderStatus::Shipped.to_string(), "SHIPPED");
        assert_eq!(OrderStatus::Delivered.to_string(), "DELIVERED");
        assert_eq!(OrderStatus::Cancelled.to_string(), "CANCELLED");
    }
}
