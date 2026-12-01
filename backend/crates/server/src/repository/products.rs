use super::*;

/// SeaORM-based product repository.
pub struct SeaOrmProductRepository {
    db: DatabaseConnection,
}

impl SeaOrmProductRepository {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }

    pub(super) fn product_query() -> sea_orm::Select<Product> {
        Product::find()
            .join(
                JoinType::InnerJoin,
                entity::product::Relation::Category.def(),
            )
            .join(
                JoinType::InnerJoin,
                entity::product::Relation::Supplier.def(),
            )
            .join(
                JoinType::InnerJoin,
                entity::product::Relation::Currency.def(),
            )
    }

    fn product_filter(query: &ProductQuery) -> Condition {
        let mut condition = Condition::all();
        if let Some(search) = search_term(query.search.as_deref()) {
            condition = condition.add(
                Condition::any()
                    .add(ci_contains(
                        (entity::product::Entity, product::Column::Name),
                        search,
                    ))
                    .add(ci_contains(
                        (entity::product::Entity, product::Column::Barcode),
                        search,
                    ))
                    .add(ci_contains(
                        (entity::category::Entity, entity::category::Column::Name),
                        search,
                    )),
            );
        }
        if let Some(category_id) = query.category_id {
            condition = condition.add(product::Column::CategoryId.eq(category_id));
        }
        if let Some(supplier_id) = query.supplier_id {
            condition = condition.add(product::Column::SupplierId.eq(supplier_id));
        }
        condition
    }

    /// Apply the requested sort. Every branch ends with `id`: without a
    /// tie-breaker two equally named products can swap places between two
    /// `LIMIT/OFFSET` queries, so a row shows up twice and another never.
    pub(super) fn sorted(
        select: sea_orm::Select<Product>,
        sort: Option<&str>,
    ) -> sea_orm::Select<Product> {
        use product::Column::{Id, Name, PriceMinor, Stock};

        match sort.unwrap_or(sort::product::DEFAULT) {
            sort::product::NAME_DESC => select.order_by_desc(Name).order_by_desc(Id),
            sort::product::PRICE_ASC => select
                .order_by_asc(PriceMinor)
                .order_by_asc(Name)
                .order_by_asc(Id),
            sort::product::PRICE_DESC => select
                .order_by_desc(PriceMinor)
                .order_by_asc(Name)
                .order_by_asc(Id),
            sort::product::STOCK_ASC => select
                .order_by_asc(Stock)
                .order_by_asc(Name)
                .order_by_asc(Id),
            sort::product::STOCK_DESC => select
                .order_by_desc(Stock)
                .order_by_asc(Name)
                .order_by_asc(Id),
            _ => select.order_by_asc(Name).order_by_asc(Id),
        }
    }
}

#[async_trait::async_trait]
impl ProductRepository for SeaOrmProductRepository {
    async fn list(&self, query: &ProductQuery) -> ApiResult<Page<ProductDto>> {
        list_page!(
            self,
            query,
            Self::product_filter(query),
            Product::find().join(
                JoinType::InnerJoin,
                entity::product::Relation::Category.def(),
            ),
            Self::sorted(Self::product_query(), query.sort.as_deref()),
            ProductDto
        )
    }

    async fn get(&self, id: i32) -> ApiResult<ProductDto> {
        Self::product_query()
            .filter(product::Column::Id.eq(id))
            .into_partial_model::<ProductDto>()
            .one(&self.db)
            .await?
            .ok_or_else(|| ApiError::not_found("Product"))
    }

    async fn create(&self, input: ProductInput) -> ApiResult<ProductDto> {
        use crate::validate;

        let name = validate::name(&input.name, field::NAME)?;
        let barcode = validate::barcode(&input.barcode, field::BARCODE)?;
        let price_minor = validate::price_minor(input.price_minor, field::PRICE_MINOR)?;
        let currency = validate::currency(&input.currency, field::CURRENCY)?;
        let stock = validate::stock(input.stock, field::STOCK)?;

        if !self.exists_category(input.category_id).await? {
            return Err(ApiError::field_error(
                field::CATEGORY_ID,
                messages::CATEGORY_MISSING,
            ));
        }
        if !self.exists_supplier(input.supplier_id).await? {
            return Err(ApiError::field_error(
                field::SUPPLIER_ID,
                messages::SUPPLIER_MISSING,
            ));
        }
        if !self.exists_currency(&currency).await? {
            return Err(ApiError::field_error(
                field::CURRENCY,
                messages::CURRENCY_UNKNOWN,
            ));
        }

        let am = entity::product::ActiveModel {
            id: NotSet,
            name: Set(name),
            barcode: Set(barcode),
            price_minor: Set(price_minor),
            currency_code: Set(currency),
            stock: Set(stock),
            category_id: Set(input.category_id),
            supplier_id: Set(input.supplier_id),
        };
        let model = am
            .insert(&self.db)
            .await
            .map_err(|e| crate::error::map_db_error(e, "insert"))?;
        self.get(model.id).await
    }

    async fn update(&self, id: i32, patch: ProductPatch) -> ApiResult<ProductDto> {
        use crate::validate;

        let existing = Product::find_by_id(id)
            .one(&self.db)
            .await?
            .ok_or_else(|| ApiError::not_found("Product"))?;

        let mut am = existing.into_active_model();
        if let Some(name) = &patch.name {
            am.name = Set(validate::name(name, field::NAME)?);
        }
        if let Some(barcode) = &patch.barcode {
            am.barcode = Set(validate::barcode(barcode, field::BARCODE)?);
        }
        if let Some(price_minor) = patch.price_minor {
            am.price_minor = Set(validate::price_minor(price_minor, field::PRICE_MINOR)?);
        }
        if let Some(currency) = &patch.currency {
            let currency = validate::currency(currency, field::CURRENCY)?;
            if !self.exists_currency(&currency).await? {
                return Err(ApiError::field_error(
                    field::CURRENCY,
                    messages::CURRENCY_UNKNOWN,
                ));
            }
            am.currency_code = Set(currency);
        }
        if let Some(stock) = patch.stock {
            am.stock = Set(validate::stock(stock, field::STOCK)?);
        }
        if let Some(category_id) = patch.category_id {
            if !self.exists_category(category_id).await? {
                return Err(ApiError::field_error(
                    field::CATEGORY_ID,
                    messages::CATEGORY_MISSING,
                ));
            }
            am.category_id = Set(category_id);
        }
        if let Some(supplier_id) = patch.supplier_id {
            if !self.exists_supplier(supplier_id).await? {
                return Err(ApiError::field_error(
                    field::SUPPLIER_ID,
                    messages::SUPPLIER_MISSING,
                ));
            }
            am.supplier_id = Set(supplier_id);
        }

        am.update(&self.db)
            .await
            .map_err(|e| crate::error::map_db_error(e, "update"))?;
        self.get(id).await
    }

    async fn delete(&self, id: i32) -> ApiResult<()> {
        // Order lines are historical records: deleting a product must not
        // remove them, because the order header total would then no longer
        // match the lines it contains. The API refuses the delete and the
        // migration-level foreign key is RESTRICT as the same guard.
        let referenced = OrderItem::find()
            .filter(order_item::Column::ProductId.eq(id))
            .one(&self.db)
            .await?;
        if referenced.is_some() {
            return Err(ApiError::Conflict(messages::PRODUCT_IN_USE.into()));
        }

        let result = Product::delete_by_id(id)
            .exec(&self.db)
            .await
            .map_err(|e| crate::error::map_db_error(e, "delete"))?;
        if result.rows_affected == 0 {
            return Err(ApiError::not_found("Product"));
        }
        Ok(())
    }

    async fn exists_category(&self, id: i32) -> ApiResult<bool> {
        exists_by_pk::<Category>(&self.db, id).await
    }

    async fn exists_supplier(&self, id: i32) -> ApiResult<bool> {
        exists_by_pk::<Supplier>(&self.db, id).await
    }

    async fn exists_currency(&self, code: &str) -> ApiResult<bool> {
        exists_by_pk::<Currency>(&self.db, code.to_uppercase()).await
    }

    async fn list_categories(&self, limit: i64) -> ApiResult<Vec<CategoryDto>> {
        // Pickers show this order, so it is alphabetical (and capped).
        let items = Category::find()
            .join_rev(
                JoinType::LeftJoin,
                entity::product::Relation::Category.def(),
            )
            .group_by(category::Column::Id)
            .order_by_asc(category::Column::Name)
            .limit(limit as u64)
            .into_partial_model::<CategoryDto>()
            .all(&self.db)
            .await?;
        Ok(items)
    }

    async fn list_suppliers(&self, limit: i64) -> ApiResult<Vec<SupplierDto>> {
        let items = Supplier::find()
            .join_rev(
                JoinType::LeftJoin,
                entity::product::Relation::Supplier.def(),
            )
            .group_by(supplier::Column::Id)
            .order_by_asc(supplier::Column::Name)
            .limit(limit as u64)
            .into_partial_model::<SupplierDto>()
            .all(&self.db)
            .await?;
        Ok(items)
    }
}
