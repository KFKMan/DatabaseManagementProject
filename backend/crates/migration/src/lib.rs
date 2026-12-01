//! ============================================================================
//! Migration crate root.
//!
//! The database is *generated from Rust code* (code-first design):
//!
//!   Migration 0 — creates the `categories`, `suppliers`, `products`,
//!                 `customers`, `orders` and `order_items` tables together
//!                 with every constraint:
//!                   - NOT NULL on every column (requirement IV)
//!                   - UNIQUE keys (barcode, e-mail, category name, ...)
//!                   - CHECK constraints (price > 0, stock >= 0, quantity > 0,
//!                     e-mail format, phone format, order status whitelist)
//!                   - FOREIGN KEYs with the correct ON DELETE behaviour
//!   Migration 1 — inserts realistic seed data so the UI has content.
//!   Migration 2 — converts money columns to minor units.
//!   Migration 3 — adds single-column indexes for sorting and range filters.
//!   Migration 4 — replaces redundant prefixes with composite list indexes.
//!   Migration 5 — protects order history by making `order_items.product_id`
//!                 RESTRICT instead of CASCADE.
//! ============================================================================

pub use sea_orm_migration::prelude::*;

mod m20260101_000001_create_tables;
mod m20260101_000002_seed_data;
mod m20260101_000003_money_minor_units;
mod m20260101_000004_query_indexes;
mod m20260101_000005_covering_list_indexes;
mod m20260101_000006_protect_order_history;

/// Ordered list of all migrations; `Migrator::up` applies them in order.
pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20260101_000001_create_tables::Migration),
            Box::new(m20260101_000002_seed_data::Migration),
            Box::new(m20260101_000003_money_minor_units::Migration),
            Box::new(m20260101_000004_query_indexes::Migration),
            Box::new(m20260101_000005_covering_list_indexes::Migration),
            Box::new(m20260101_000006_protect_order_history::Migration),
        ]
    }
}
