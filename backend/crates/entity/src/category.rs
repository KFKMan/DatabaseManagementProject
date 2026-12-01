//! ============================================================================
//! Table: `categories`
//! ----------------------------------------------------------------------------
//! Stores the families of products sold by the store (e.g. "Fruits",
//! "Electronics", "Cleaning"). Every product belongs to exactly one category.
//!
//! Constraints implemented here (requirement 3 of the project):
//!   * `id`          — auto-incrementing INTEGER primary key (requirement V)
//!   * `name`        — VARCHAR(100), NOT NULL, UNIQUE  (no NULL allowed)
//!   * `description` — VARCHAR(500), NOT NULL         (no NULL allowed)
//!
//! ============================================================================

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// The SeaORM model — mirrors one row of the `categories` table.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize, ToSchema)]
#[sea_orm(table_name = "categories")]
pub struct Model {
    /// Auto-increment primary key. Never written by the API; PostgreSQL
    /// assigns the next value of the `categories_id_seq` sequence.
    #[sea_orm(primary_key, auto_increment = true)]
    pub id: i32,

    /// Human readable category name, e.g. "Electronics". Unique + NOT NULL.
    #[sea_orm(
        column_type = "String(StringLen::N(100))",
        unique_key = "uq_categories_name"
    )]
    pub name: String,

    /// Short marketing/shelf description. NOT NULL (empty string allowed,
    /// NULL is not — the whole project forbids NULL values).
    #[sea_orm(column_type = "String(StringLen::N(500))")]
    pub description: String,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    /// One category has many products.
    #[sea_orm(has_many = "super::product::Entity")]
    Product,
}

impl Related<super::product::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::Product.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
