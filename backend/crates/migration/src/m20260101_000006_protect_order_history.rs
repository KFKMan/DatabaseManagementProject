//! Migration 6 — protect historical order lines from product deletion.
//! ----------------------------------------------------------------------------
//! `order_items.product_id` used to be `ON DELETE CASCADE`, so deleting a
//! product silently removed the lines that belonged to past orders. The order
//! header kept its stored total, which meant the order detail no longer added
//! up to the header and revenue reports lost sales that really happened.
//!
//! Order history is immutable from the catalogue's point of view, so the
//! foreign key becomes `RESTRICT`: a product can only be deleted while no
//! order line references it. The API checks this first and answers with a
//! readable 409 Conflict instead of exposing the database error.
//!
//! Deleting a *customer* still cascades through orders and order lines
//! (assignment requirement VIII); only the product reference is protected.

use sea_orm::DbBackend;
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

const PRODUCT_FK: &str = entity::constraints::FK_ORDER_ITEMS_PRODUCT;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // Migration 1 already created the final RESTRICT key on SQLite; SQLite
        // also cannot DROP a foreign key in place, so rebuilding the table here
        // would add risk without changing the resulting schema.
        if manager.get_database_backend() == DbBackend::Sqlite {
            return Ok(());
        }

        manager
            .alter_table(
                Table::alter()
                    .table(OrderItems::Table)
                    .drop_foreign_key(Alias::new(PRODUCT_FK))
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(OrderItems::Table)
                    .add_foreign_key(
                        &TableForeignKey::new()
                            .name(PRODUCT_FK)
                            .from_tbl(OrderItems::Table)
                            .from_col(OrderItems::ProductId)
                            .to_tbl(Products::Table)
                            .to_col(Products::Id)
                            .on_delete(ForeignKeyAction::Restrict)
                            .on_update(ForeignKeyAction::Cascade)
                            .to_owned(),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.get_database_backend() == DbBackend::Sqlite {
            return Ok(());
        }

        manager
            .alter_table(
                Table::alter()
                    .table(OrderItems::Table)
                    .drop_foreign_key(Alias::new(PRODUCT_FK))
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(OrderItems::Table)
                    .add_foreign_key(
                        &TableForeignKey::new()
                            .name(PRODUCT_FK)
                            .from_tbl(OrderItems::Table)
                            .from_col(OrderItems::ProductId)
                            .to_tbl(Products::Table)
                            .to_col(Products::Id)
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade)
                            .to_owned(),
                    )
                    .to_owned(),
            )
            .await
    }
}

#[derive(DeriveIden)]
enum OrderItems {
    Table,
    ProductId,
}

#[derive(DeriveIden)]
enum Products {
    Table,
    Id,
}
