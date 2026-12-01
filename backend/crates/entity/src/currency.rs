//! ============================================================================
//! Table: `currencies`
//! ----------------------------------------------------------------------------
//! ISO-4217 currency metadata. Money is **never** stored as a floating point
//! number: every amount column in this schema is an INTEGER count of the
//! currency's smallest unit (kuruş, cent, …). This table is what tells the
//! API and the UI how many minor units make one major unit, and how to
//! render the symbol.
//!
//! Constraints:
//!   * `code`       — CHAR(3) primary key, e.g. "TRY"
//!   * `name`       — VARCHAR(64),  NOT NULL
//!   * `symbol`     — VARCHAR(8),   NOT NULL
//!   * `minor_unit` — SMALLINT,     NOT NULL, CHECK (minor_unit BETWEEN 0 AND 4)
//!   * `is_base`    — BOOLEAN,      NOT NULL (the store's accounting currency)
//!
//! ============================================================================

use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize, ToSchema)]
#[sea_orm(table_name = "currencies")]
pub struct Model {
    /// ISO-4217 alphabetic code, e.g. "TRY".
    #[sea_orm(primary_key, auto_increment = false, column_type = "Char(Some(3))")]
    pub code: String,

    /// Human readable name, e.g. "Turkish Lira".
    #[sea_orm(column_type = "String(StringLen::N(64))")]
    pub name: String,

    /// Display symbol, e.g. "₺".
    #[sea_orm(column_type = "String(StringLen::N(8))")]
    pub symbol: String,

    /// Number of decimal digits: 2 for TRY/USD/EUR, 0 for JPY.
    pub minor_unit: i16,

    /// True for the single currency the store keeps its books in.
    pub is_base: bool,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    /// Products priced in this currency.
    #[sea_orm(has_many = "super::product::Entity")]
    Product,
    /// Orders booked in this currency.
    #[sea_orm(has_many = "super::order::Entity")]
    Order,
    /// Order lines priced in this currency.
    #[sea_orm(has_many = "super::order_item::Entity")]
    OrderItem,
}

impl ActiveModelBehavior for ActiveModel {}
