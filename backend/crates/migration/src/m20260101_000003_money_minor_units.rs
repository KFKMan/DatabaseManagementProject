//! ============================================================================
//! Migration 3 — upgrade a pre-minor-unit database in place
//! ----------------------------------------------------------------------------
//! Earlier versions stored money as `NUMERIC(p,2)` columns (`products.price`,
//! `orders.total_amount`, `order_items.unit_price`). The current schema stores
//! exact integers in **minor units** plus a `currency_code` foreign key.
//!
//! A fresh database never sees this migration do anything: migration 1 already
//! created the new columns, so the upgrade detects that there is no legacy
//! `products.price` and returns immediately. An existing database — where
//! migrations 1 and 2 are already recorded as applied — gets its rows
//! converted instead of being dropped:
//!
//!   * `currencies` is created and populated with TRY (base), USD and EUR;
//!   * `*_minor` BIGINT columns are added and back-filled
//!     (`ROUND(amount * 100)`, exact for two-decimal data);
//!   * the legacy NUMERIC columns are removed once the data is copied;
//!   * the new NOT NULL, CHECK and FOREIGN KEY constraints are added.
//!
//! This is raw SQL on purpose: `IF NOT EXISTS` / conditioned `ALTER TABLE` are
//! exactly the statements sea-query's portable builders do not express, and an
//! in-place data migration is inherently PostgreSQL-specific.
//! ============================================================================

use sea_orm::{DbBackend, Statement};
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// Statements executed in order. Each entry is a single statement because the
/// driver prepares them one by one.
const UPGRADE: &[&str] = &[
    // ---- 1. The currency catalogue the money columns point at.
    r#"CREATE TABLE IF NOT EXISTS currencies (
           code       VARCHAR(3)  NOT NULL PRIMARY KEY,
           name       VARCHAR(64) NOT NULL,
           symbol     VARCHAR(8)  NOT NULL,
           minor_unit SMALLINT    NOT NULL,
           is_base    BOOLEAN     NOT NULL DEFAULT FALSE,
           CONSTRAINT ck_currencies_code_len  CHECK (char_length(code) = 3),
           CONSTRAINT ck_currencies_name      CHECK (name <> ''),
           CONSTRAINT ck_currencies_symbol    CHECK (symbol <> ''),
           CONSTRAINT ck_currencies_scale     CHECK (minor_unit BETWEEN 0 AND 4)
       )"#,
    r#"INSERT INTO currencies (code, name, symbol, minor_unit, is_base) VALUES
           ('TRY', 'Turkish Lira', '₺', 2, TRUE),
           ('USD', 'US Dollar',    '$', 2, FALSE),
           ('EUR', 'Euro',         '€', 2, FALSE)
       ON CONFLICT (code) DO NOTHING"#,
    // Exactly one base currency, enforced by the database.
    r#"CREATE UNIQUE INDEX IF NOT EXISTS uq_currencies_single_base
           ON currencies (is_base) WHERE is_base"#,
    // ---- 2. products.price NUMERIC(10,2) -> price_minor BIGINT
    r#"ALTER TABLE products ADD COLUMN IF NOT EXISTS currency_code VARCHAR(3) NOT NULL DEFAULT 'TRY'"#,
    r#"ALTER TABLE products ADD COLUMN IF NOT EXISTS price_minor BIGINT"#,
    r#"DO $$
       BEGIN
           IF EXISTS (SELECT 1 FROM information_schema.columns
                      WHERE table_name = 'products' AND column_name = 'price') THEN
               EXECUTE 'UPDATE products SET price_minor = ROUND(price * 100)::BIGINT
                        WHERE price_minor IS NULL';
           END IF;
       END $$"#,
    r#"DO $$
       BEGIN
           IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'ck_products_price_minor_positive') THEN
               ALTER TABLE products ADD CONSTRAINT ck_products_price_minor_positive
                   CHECK (price_minor > 0);
           END IF;
       END $$"#,
    r#"ALTER TABLE products ALTER COLUMN price_minor SET NOT NULL"#,
    r#"ALTER TABLE products DROP COLUMN IF EXISTS price"#,
    // ---- 3. orders.total_amount NUMERIC(12,2) -> total_amount_minor BIGINT
    r#"ALTER TABLE orders ADD COLUMN IF NOT EXISTS currency_code VARCHAR(3) NOT NULL DEFAULT 'TRY'"#,
    r#"ALTER TABLE orders ADD COLUMN IF NOT EXISTS total_amount_minor BIGINT"#,
    r#"DO $$
       BEGIN
           IF EXISTS (SELECT 1 FROM information_schema.columns
                      WHERE table_name = 'orders' AND column_name = 'total_amount') THEN
               EXECUTE 'UPDATE orders SET total_amount_minor = ROUND(total_amount * 100)::BIGINT
                        WHERE total_amount_minor IS NULL';
           END IF;
       END $$"#,
    r#"ALTER TABLE orders ALTER COLUMN total_amount_minor SET DEFAULT 0"#,
    r#"DO $$
       BEGIN
           IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'ck_orders_total_minor_nonnegative') THEN
               ALTER TABLE orders ADD CONSTRAINT ck_orders_total_minor_nonnegative
                   CHECK (total_amount_minor >= 0);
           END IF;
       END $$"#,
    r#"ALTER TABLE orders ALTER COLUMN total_amount_minor SET NOT NULL"#,
    r#"ALTER TABLE orders DROP COLUMN IF EXISTS total_amount"#,
    // ---- 4. order_items.unit_price NUMERIC(10,2) -> unit_price_minor BIGINT
    r#"ALTER TABLE order_items ADD COLUMN IF NOT EXISTS currency_code VARCHAR(3) NOT NULL DEFAULT 'TRY'"#,
    r#"ALTER TABLE order_items ADD COLUMN IF NOT EXISTS unit_price_minor BIGINT"#,
    r#"DO $$
       BEGIN
           IF EXISTS (SELECT 1 FROM information_schema.columns
                      WHERE table_name = 'order_items' AND column_name = 'unit_price') THEN
               EXECUTE 'UPDATE order_items SET unit_price_minor = ROUND(unit_price * 100)::BIGINT
                        WHERE unit_price_minor IS NULL';
           END IF;
       END $$"#,
    r#"DO $$
       BEGIN
           IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'ck_order_items_unit_price_minor_positive') THEN
               ALTER TABLE order_items ADD CONSTRAINT ck_order_items_unit_price_minor_positive
                   CHECK (unit_price_minor > 0);
           END IF;
       END $$"#,
    r#"ALTER TABLE order_items ALTER COLUMN unit_price_minor SET NOT NULL"#,
    r#"ALTER TABLE order_items DROP COLUMN IF EXISTS unit_price"#,
    // ---- 5. Referential integrity for the new currency columns.
    r#"DO $$
       BEGIN
           IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'fk_products_currency') THEN
               ALTER TABLE products ADD CONSTRAINT fk_products_currency
                   FOREIGN KEY (currency_code) REFERENCES currencies (code)
                   ON DELETE RESTRICT ON UPDATE CASCADE;
           END IF;
       END $$"#,
    r#"DO $$
       BEGIN
           IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'fk_orders_currency') THEN
               ALTER TABLE orders ADD CONSTRAINT fk_orders_currency
                   FOREIGN KEY (currency_code) REFERENCES currencies (code)
                   ON DELETE RESTRICT ON UPDATE CASCADE;
           END IF;
       END $$"#,
    r#"DO $$
       BEGIN
           IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'fk_order_items_currency') THEN
               ALTER TABLE order_items ADD CONSTRAINT fk_order_items_currency
                   FOREIGN KEY (currency_code) REFERENCES currencies (code)
                   ON DELETE RESTRICT ON UPDATE CASCADE;
           END IF;
       END $$"#,
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // This migration upgrades the old PostgreSQL schema from before money
        // was stored in minor units. SQLite support starts at the current
        // schema, so there is no legacy SQLite database to convert and the
        // PostgreSQL-only information_schema probe must not run there.
        if manager.get_database_backend() != DbBackend::Postgres {
            return Ok(());
        }

        let db = manager.get_connection();

        // A fresh database was created by migration 1 with the new columns.
        let probe = Statement::from_string(
            DbBackend::Postgres,
            "SELECT 1 FROM information_schema.columns \
             WHERE table_name = 'products' AND column_name = 'price'"
                .to_owned(),
        );
        let legacy = db.query_one_raw(probe).await?;
        if legacy.is_none() {
            return Ok(());
        }

        for sql in UPGRADE {
            db.execute_unprepared(sql).await?;
        }
        Ok(())
    }

    /// The conversion is lossless in the forward direction, but the old
    /// NUMERIC columns are gone; rebuilding them would lose nothing either,
    /// so `down` restores their shape with the same exact values.
    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        if manager.get_database_backend() != DbBackend::Postgres {
            return Ok(());
        }

        let db = manager.get_connection();
        for sql in [
            "ALTER TABLE products ADD COLUMN IF NOT EXISTS price NUMERIC(10,2)",
            "UPDATE products SET price = price_minor::NUMERIC / 100 WHERE price IS NULL",
            "ALTER TABLE products DROP COLUMN IF EXISTS price_minor",
            "ALTER TABLE products DROP COLUMN IF EXISTS currency_code",
            "ALTER TABLE orders ADD COLUMN IF NOT EXISTS total_amount NUMERIC(12,2)",
            "UPDATE orders SET total_amount = total_amount_minor::NUMERIC / 100 WHERE total_amount IS NULL",
            "ALTER TABLE orders DROP COLUMN IF EXISTS total_amount_minor",
            "ALTER TABLE orders DROP COLUMN IF EXISTS currency_code",
            "ALTER TABLE order_items ADD COLUMN IF NOT EXISTS unit_price NUMERIC(10,2)",
            "UPDATE order_items SET unit_price = unit_price_minor::NUMERIC / 100 WHERE unit_price IS NULL",
            "ALTER TABLE order_items DROP COLUMN IF EXISTS unit_price_minor",
            "ALTER TABLE order_items DROP COLUMN IF EXISTS currency_code",
            "DROP TABLE IF EXISTS currencies",
        ] {
            db.execute_unprepared(sql).await?;
        }
        Ok(())
    }
}
