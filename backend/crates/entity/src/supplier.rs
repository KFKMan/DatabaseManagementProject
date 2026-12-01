//! ============================================================================
//! Table: `suppliers`
//! ----------------------------------------------------------------------------
//! Companies that deliver goods to the store. Products reference a supplier.
//!
//! Constraints:
//!   * `id`             — auto-incrementing INTEGER primary key
//!   * `name`           — VARCHAR(150), NOT NULL, UNIQUE
//!   * `contact_person` — VARCHAR(150), NOT NULL
//!   * `phone`          — VARCHAR(20),  NOT NULL (validated server-side)
//!   * `email`          — VARCHAR(150), NOT NULL, UNIQUE (validated server-side)
//!   * `address`        — VARCHAR(255), NOT NULL
//!
//! ============================================================================

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize, ToSchema)]
#[sea_orm(table_name = "suppliers")]
pub struct Model {
    /// Auto-increment primary key (requirement V).
    #[sea_orm(primary_key, auto_increment = true)]
    pub id: i32,

    /// Company / brand name, unique so two suppliers can never collide.
    #[sea_orm(
        column_type = "String(StringLen::N(150))",
        unique_key = "uq_suppliers_name"
    )]
    pub name: String,

    /// Name of the person we call when a delivery is late.
    #[sea_orm(column_type = "String(StringLen::N(150))")]
    pub contact_person: String,

    /// Business phone, e.g. "+90 555 010 2030".
    #[sea_orm(column_type = "String(StringLen::N(20))")]
    pub phone: String,

    /// Business e-mail, unique per supplier.
    #[sea_orm(
        column_type = "String(StringLen::N(150))",
        unique_key = "uq_suppliers_email"
    )]
    pub email: String,

    /// Postal address for deliveries.
    #[sea_orm(column_type = "String(StringLen::N(255))")]
    pub address: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    /// One supplier delivers many products.
    #[sea_orm(has_many = "super::product::Entity")]
    Product,
}

impl Related<super::product::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Product.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
