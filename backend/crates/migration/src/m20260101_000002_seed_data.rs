//! ============================================================================
//! Migration 2 — INSERT seed data (requirement III "Insert Data").
//! ----------------------------------------------------------------------------
//! Fills the freshly created tables with a realistic dataset: 4 categories,
//! 4 suppliers, 10 products, 5 customers and 3 orders with lines. The seed
//! uses SeaORM `ActiveModel` inserts (the same code path the REST API uses),
//! so what works here works through the web pages too.
//!
//! All inserted rows satisfy every constraint — the migration would fail
//! loudly otherwise, which is a nice self-test of the schema.
//! ============================================================================

use chrono::Duration;
use entity::prelude::*;
use sea_orm::DbBackend;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, IntoActiveModel, NotSet, QueryFilter, QuerySelect,
    Set,
};
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // `SchemaManagerConnection` implements `ConnectionTrait`, which is all
        // that `ActiveModel::insert` needs — the very same code path the API
        // uses for every web-form submission.
        let db = manager.get_connection();

        // ---------------------------------------------------------- currencies
        // Reference data every money column points at. `minor_unit` is the
        // number of decimal digits (2 for TRY, so 21.50 TRY = 2150 kuruş).
        let currencies: [(&str, &str, &str, i16, bool); 3] = [
            ("TRY", "Turkish Lira", "₺", 2, true),
            ("USD", "US Dollar", "$", 2, false),
            ("EUR", "Euro", "€", 2, false),
        ];
        for (code, name, symbol, minor_unit, is_base) in currencies {
            entity::currency::ActiveModel {
                code: Set(code.into()),
                name: Set(name.into()),
                symbol: Set(symbol.into()),
                minor_unit: Set(minor_unit),
                is_base: Set(is_base),
            }
            .insert(db)
            .await?;
        }

        // ---------------------------------------------------------- categories
        // ActiveModels built directly with `id: NotSet`, so PostgreSQL's
        // SERIAL sequence assigns every primary key (requirement V).
        let insert_category = |db, name: &str, description: &str| {
            entity::category::ActiveModel {
                id: NotSet,
                name: Set(name.into()),
                description: Set(description.into()),
            }
            .insert(db)
        };
        let dairy =
            insert_category(db, "Dairy", "Milk, yogurt and cheese fresh from the farm").await?;
        let electronics =
            insert_category(db, "Electronics", "Phones, computers and audio equipment").await?;
        let fruits = insert_category(db, "Fruits", "Seasonal fruits delivered daily").await?;
        let cleaning =
            insert_category(db, "Cleaning", "Household cleaning and hygiene products").await?;

        // ---------------------------------------------------------- suppliers
        let insert_supplier =
            |db, name: &str, contact_person: &str, phone: &str, email: &str, address: &str| {
                entity::supplier::ActiveModel {
                    id: NotSet,
                    name: Set(name.into()),
                    contact_person: Set(contact_person.into()),
                    phone: Set(phone.into()),
                    email: Set(email.into()),
                    address: Set(address.into()),
                }
                .insert(db)
            };
        let anadolu = insert_supplier(
            db,
            "Anadolu Food Co.",
            "Ayhan Şahin",
            "+90 532 100 40 50",
            "sales@anadolufood.example.com",
            "İzmir Atatürk OSB, 10020 Sk. No:3",
        )
        .await?;
        let tech = insert_supplier(
            db,
            "TechImport Ltd.",
            "Deniz Kurt",
            "+90 555 987 65 43",
            "orders@techimport.example.com",
            "Ankara Çankaya, Beytepe Mah. 6. Cad. No:12",
        )
        .await?;
        let fresh = insert_supplier(
            db,
            "Fresh Farm LLC",
            "Merve Doğan",
            "+90 533 222 11 00",
            "hello@freshfarm.example.com",
            "Antalya Serik, Köy Yolu 45",
        )
        .await?;
        let clean = insert_supplier(
            db,
            "CleanPro Trading",
            "Burak Efe",
            "+90 544 700 88 21",
            "info@cleanpro.example.com",
            "Istanbul Tuzla, İstasyon Cad. No:9",
        )
        .await?;

        // ---------------------------------------------------------- products
        // (name, barcode, price in kuruş, stock, category id, supplier id)
        let products: [(&str, &str, i64, i32, i32, i32); 10] = [
            ("Milk 1L", "8690000000018", 2_150, 120, dairy.id, anadolu.id),
            (
                "Yogurt 500g",
                "8690000000025",
                3_290,
                80,
                dairy.id,
                anadolu.id,
            ),
            (
                "Cheddar 200g",
                "8690000000032",
                5_400,
                45,
                dairy.id,
                anadolu.id,
            ),
            (
                "Smartphone X12",
                "8690000000049",
                2_499_900,
                15,
                electronics.id,
                tech.id,
            ),
            (
                "Wireless Headphones B3",
                "8690000000056",
                189_990,
                40,
                electronics.id,
                tech.id,
            ),
            (
                "USB-C Cable 2m",
                "8690000000063",
                12_950,
                200,
                electronics.id,
                tech.id,
            ),
            (
                "Apple Gala 1kg",
                "8690000000070",
                3_990,
                60,
                fruits.id,
                fresh.id,
            ),
            (
                "Banana Bunch 1kg",
                "8690000000087",
                3_450,
                90,
                fruits.id,
                fresh.id,
            ),
            (
                "Orange Juice 1L",
                "8690000000094",
                4_275,
                55,
                fruits.id,
                fresh.id,
            ),
            (
                "Dish Soap 750ml",
                "8690000000100",
                2_840,
                150,
                cleaning.id,
                clean.id,
            ),
        ];
        let mut product_ids = Vec::with_capacity(products.len());
        for (name, barcode, price_minor, stock, cat, sup) in products {
            let mut am = ProductModel {
                id: 0,
                name: name.into(),
                barcode: barcode.into(),
                price_minor,
                currency_code: "TRY".into(),
                stock,
                category_id: cat,
                supplier_id: sup,
            }
            .into_active_model();
            am.id = NotSet; // let the SERIAL sequence assign the primary key
            product_ids.push(am.insert(db).await?.id);
        }

        // ---------------------------------------------------------- customers
        let customers: [(&str, &str, &str, &str, &str); 5] = [
            (
                "Ayşe",
                "Yılmaz",
                "ayse.yilmaz@example.com",
                "+90 505 111 22 33",
                "Kadıköy, İstanbul",
            ),
            (
                "Mehmet",
                "Demir",
                "mehmet.demir@example.com",
                "+90 506 222 33 44",
                "Çankaya, Ankara",
            ),
            (
                "Elif",
                "Kaya",
                "elif.kaya@example.com",
                "+90 507 333 44 55",
                "Bornova, İzmir",
            ),
            (
                "Can",
                "Öztürk",
                "can.ozturk@example.com",
                "+90 508 444 55 66",
                "Nilüfer, Bursa",
            ),
            (
                "Zeynep",
                "Arslan",
                "zeynep.arslan@example.com",
                "+90 509 555 66 77",
                "Muratpaşa, Antalya",
            ),
        ];
        let mut customer_ids = Vec::with_capacity(customers.len());
        for (first, last, email, phone, address) in customers {
            let mut am = CustomerModel {
                id: 0,
                first_name: first.into(),
                last_name: last.into(),
                email: email.into(),
                phone: phone.into(),
                address: address.into(),
            }
            .into_active_model();
            am.id = NotSet;
            customer_ids.push(am.insert(db).await?.id);
        }

        // ---------------------------------------------------------- orders
        // Local async closures keep the seed readable; they borrow the id
        // vectors from this scope.
        let insert_order = |db, customer_id: i32, days_ago: i64, status: OrderStatus| {
            let mut am = OrderModel {
                id: 0,
                customer_id,
                order_date: chrono::Utc::now().naive_utc() - Duration::days(days_ago),
                status,
                total_amount_minor: 0,
                currency_code: "TRY".into(),
            }
            .into_active_model();
            am.id = NotSet;
            async move { am.insert(db).await.map(|m| m.id) }
        };
        // Insert one order line using the *current* product price.
        let insert_item = |db, product_ids: &[i32], order_id: i32, idx: usize, qty: i32| {
            let product_id = product_ids[idx];
            async move {
                let product = entity::prelude::Product::find_by_id(product_id)
                    .one(db)
                    .await?
                    .ok_or_else(|| DbErr::Custom("seed: product missing".into()))?;
                entity::order_item::ActiveModel {
                    id: NotSet,
                    order_id: Set(order_id),
                    product_id: Set(product.id),
                    quantity: Set(qty),
                    unit_price_minor: Set(product.price_minor),
                    currency_code: Set(product.currency_code.clone()),
                }
                .insert(db)
                .await?;
                Ok::<(), sea_orm_migration::DbErr>(())
            }
        };

        // Order 1: Ayşe buys dairy — PENDING (total 97.00).
        let o1 = insert_order(db, customer_ids[0], 3, OrderStatus::Pending).await?;
        insert_item(db, &product_ids, o1, 0, 2).await?; // 2 x Milk    = 43.00
        insert_item(db, &product_ids, o1, 2, 1).await?; // 1 x Cheddar = 54.00

        // Order 2: Mehmet buys electronics — PAID (total 25258.00).
        let o2 = insert_order(db, customer_ids[1], 10, OrderStatus::Paid).await?;
        insert_item(db, &product_ids, o2, 3, 1).await?; // 1 x Smartphone = 24999.00
        insert_item(db, &product_ids, o2, 5, 2).await?; // 2 x USB-C      = 259.00

        // Order 3: Elif buys fruit & dairy — DELIVERED (total 221.90).
        let o3 = insert_order(db, customer_ids[2], 20, OrderStatus::Delivered).await?;
        insert_item(db, &product_ids, o3, 7, 3).await?; // 3 x Banana = 103.50
        insert_item(db, &product_ids, o3, 8, 2).await?; // 2 x OJ     = 85.50
        insert_item(db, &product_ids, o3, 1, 1).await?; // 1 x Yogurt = 32.90

        // ---------------------------------------------------------- roll up totals
        // The API computes order totals inside its transaction; the seed
        // produces the same result with a typed aggregate query (SUM over
        // quantity * unit_price_minor, grouped by order) and typed updates —
        // again without a single raw SQL string. Integers keep it exact.
        let rollups: Vec<(i32, i64)> = entity::order_item::Entity::find()
            .select_only()
            .column_as(entity::order_item::Column::OrderId, "order_id")
            .column_as(
                // SUM(quantity * unit_price_minor), cast back to BIGINT.
                sea_orm::sea_query::Expr::expr(sea_orm::sea_query::Func::sum(
                    sea_orm::sea_query::Expr::col(entity::order_item::Column::Quantity).mul(
                        sea_orm::sea_query::Expr::col(entity::order_item::Column::UnitPriceMinor),
                    ),
                ))
                .cast_as("BIGINT"),
                "line_total",
            )
            .group_by(entity::order_item::Column::OrderId)
            .into_tuple::<(i32, i64)>()
            .all(db)
            .await?;

        for (order_id, line_total) in rollups {
            entity::order::Entity::update_many()
                .col_expr(
                    entity::order::Column::TotalAmountMinor,
                    sea_orm::sea_query::Expr::value(line_total),
                )
                .filter(entity::order::Column::Id.eq(order_id))
                .exec(db)
                .await?;
        }

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // SQLite has no TRUNCATE statement. Delete in reverse dependency order
        // with the same typed entities; SQLite's AUTOINCREMENT sequence is
        // harmless to leave in place for a down/up cycle.
        if manager.get_database_backend() == DbBackend::Sqlite {
            let db = manager.get_connection();
            entity::order_item::Entity::delete_many().exec(db).await?;
            entity::order::Entity::delete_many().exec(db).await?;
            entity::product::Entity::delete_many().exec(db).await?;
            entity::customer::Entity::delete_many().exec(db).await?;
            entity::supplier::Entity::delete_many().exec(db).await?;
            entity::category::Entity::delete_many().exec(db).await?;
            entity::currency::Entity::delete_many().exec(db).await?;
            return Ok(());
        }

        // PostgreSQL truncate (sea-query builder, not raw SQL); sequences
        // restart so re-seeding stays clean. One statement per table because
        // every entity is its own Rust type.
        manager
            .truncate_table(
                Table::truncate()
                    .table(entity::order_item::Entity)
                    .to_owned(),
            )
            .await?;
        manager
            .truncate_table(Table::truncate().table(entity::order::Entity).to_owned())
            .await?;
        manager
            .truncate_table(Table::truncate().table(entity::product::Entity).to_owned())
            .await?;
        manager
            .truncate_table(Table::truncate().table(entity::customer::Entity).to_owned())
            .await?;
        manager
            .truncate_table(Table::truncate().table(entity::supplier::Entity).to_owned())
            .await?;
        manager
            .truncate_table(Table::truncate().table(entity::category::Entity).to_owned())
            .await?;
        manager
            .truncate_table(Table::truncate().table(entity::currency::Entity).to_owned())
            .await?;
        Ok(())
    }
}
