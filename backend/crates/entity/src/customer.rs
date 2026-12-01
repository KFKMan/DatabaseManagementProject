//! ============================================================================
//! Table: `customers`
//! ----------------------------------------------------------------------------
//! Registered shoppers of the store. Deleting a customer *cascades* to their
//! orders and order items — this is exactly what requirement VIII asks for
//! ("delete data from one table and parallel others where it is stored").
//!
//! Constraints:
//!   * `id`         — auto-incrementing INTEGER primary key
//!   * `first_name` — VARCHAR(100), NOT NULL
//!   * `last_name`  — VARCHAR(100), NOT NULL
//!   * `email`      — VARCHAR(150), NOT NULL, UNIQUE (validated: e-mail regex)
//!   * `phone`      — VARCHAR(20),  NOT NULL            (validated: phone regex)
//!   * `address`    — VARCHAR(255), NOT NULL
//!
//! ============================================================================

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize, ToSchema)]
#[sea_orm(table_name = "customers")]
pub struct Model {
    /// Auto-increment primary key (requirement V).
    #[sea_orm(primary_key, auto_increment = true)]
    pub id: i32,

    /// Given name of the customer.
    #[sea_orm(column_type = "String(StringLen::N(100))")]
    pub first_name: String,

    /// Family name of the customer.
    #[sea_orm(column_type = "String(StringLen::N(100))")]
    pub last_name: String,

    /// Login / contact e-mail, unique per customer, must match an e-mail
    /// pattern — validated on the API layer AND by a DB CHECK constraint.
    #[sea_orm(
        column_type = "String(StringLen::N(150))",
        unique_key = "uq_customers_email"
    )]
    pub email: String,

    /// Contact phone, must match an international-ish phone pattern.
    #[sea_orm(column_type = "String(StringLen::N(20))")]
    pub phone: String,

    /// Postal address, used for deliveries.
    #[sea_orm(column_type = "String(StringLen::N(255))")]
    pub address: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    /// A customer places many orders.
    #[sea_orm(has_many = "super::order::Entity")]
    Order,
}

impl Related<super::order::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Order.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
