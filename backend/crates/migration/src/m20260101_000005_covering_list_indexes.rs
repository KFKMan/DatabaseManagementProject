//! ============================================================================
//! Composite indexes for the stable paginated list access paths
//! ----------------------------------------------------------------------------
//! Migration 4 introduced single-column status and stock indexes. Query review
//! showed that both paths also use a deterministic second sort key:
//!
//! - orders filtered by status are ordered by `order_date DESC, id DESC`;
//! - low-stock products are ordered by `stock ASC`, and the catalogue's stock
//!   sort adds `name ASC` as its tie-breaker.
//!
//! The composites below cover those keys in index order. The standalone status
//! and stock indexes from migration 4 are replaced because each is a strict
//! leading-column prefix of its composite. The standalone order-date index is
//! retained: the dashboard's unfiltered recent-orders query cannot use an
//! index whose leading column is `status`.
//!
//! B-tree indexes may still lose to sequential scans on the small seeded data
//! set. This migration improves the available plan as the data grows; it makes
//! no claim of a measured speedup for the course fixture.
//! ============================================================================

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(
                Index::drop()
                    .name("idx_orders_status")
                    .table(Orders::Table)
                    .to_owned(),
            )
            .await?;
        manager
            .drop_index(
                Index::drop()
                    .name("idx_products_stock")
                    .table(Products::Table)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_orders_status_date_id")
                    .table(Orders::Table)
                    .col(Orders::Status)
                    .col(Orders::OrderDate)
                    .col(Orders::Id)
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name("idx_products_stock_name")
                    .table(Products::Table)
                    .col(Products::Stock)
                    .col(Products::Name)
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(
                Index::drop()
                    .name("idx_products_stock_name")
                    .table(Products::Table)
                    .to_owned(),
            )
            .await?;
        manager
            .drop_index(
                Index::drop()
                    .name("idx_orders_status_date_id")
                    .table(Orders::Table)
                    .to_owned(),
            )
            .await?;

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
                    .name("idx_products_stock")
                    .table(Products::Table)
                    .col(Products::Stock)
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}

#[derive(DeriveIden)]
enum Orders {
    Table,
    Status,
    OrderDate,
    Id,
}

#[derive(DeriveIden)]
enum Products {
    Table,
    Stock,
    Name,
}
