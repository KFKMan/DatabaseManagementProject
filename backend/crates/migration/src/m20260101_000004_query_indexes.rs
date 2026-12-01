//! ============================================================================
//! Query indexes for the two hottest access paths
//! ----------------------------------------------------------------------------
//! PostgreSQL indexes primary keys and UNIQUE columns automatically, but not
//! the columns used by `ORDER BY` or by the dashboard's low-stock range scan.
//! The order list sorts by `order_date DESC`, the status filter narrows the
//! same list, and the dashboard asks for `stock <= 10` ordered by stock.
//!
//! These three indexes are deliberately separate from the foreign-key indexes
//! in migration 1: that migration keeps JOINs fast, this one keeps sorting and
//! range filters fast. On the course data set the planner may still choose a
//! sequential scan (ten products fit in one page); the indexes matter as the
//! tables grow, and they are visible in `\d orders` / `\d products`.
//! ============================================================================

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_index(
                Index::create()
                    .name("idx_orders_status")
                    .table(Orders::Table)
                    .col(Orders::Status)
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_orders_order_date")
                    .table(Orders::Table)
                    .col(Orders::OrderDate)
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_products_stock")
                    .table(Products::Table)
                    .col(Products::Stock)
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(
                Index::drop()
                    .name("idx_products_stock")
                    .table(Products::Table)
                    .to_owned(),
            )
            .await?;
        manager
            .drop_index(
                Index::drop()
                    .name("idx_orders_order_date")
                    .table(Orders::Table)
                    .to_owned(),
            )
            .await?;
        manager
            .drop_index(
                Index::drop()
                    .name("idx_orders_status")
                    .table(Orders::Table)
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}

/// Only the identifiers this migration touches; migration 1 owns the full
/// table definitions.
#[derive(DeriveIden)]
enum Orders {
    Table,
    Status,
    OrderDate,
}

#[derive(DeriveIden)]
enum Products {
    Table,
    Stock,
}
