use super::*;

/// SeaORM-based order repository.
pub struct SeaOrmOrderRepository {
    db: DatabaseConnection,
}

impl SeaOrmOrderRepository {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }

    /// Apply the sort advertised by `OrderQuery`. Every branch ends with the
    /// id tie-breaker, so two orders on the same date or with the same total
    /// cannot swap between `LIMIT/OFFSET` pages. The customer branches use
    /// the joined names the table actually displays, not the customer id.
    pub(super) fn sorted(
        select: sea_orm::Select<Order>,
        sort: Option<&str>,
    ) -> sea_orm::Select<Order> {
        use customer::Column::{FirstName, LastName};
        use order::Column::{Id, OrderDate, TotalAmountMinor};

        match sort.unwrap_or("newest") {
            "oldest" => select.order_by_asc(OrderDate).order_by_asc(Id),
            "total_desc" => select.order_by_desc(TotalAmountMinor).order_by_desc(Id),
            "total_asc" => select.order_by_asc(TotalAmountMinor).order_by_asc(Id),
            "customer" => select
                .order_by_asc(LastName)
                .order_by_asc(FirstName)
                .order_by_asc(Id),
            "customer_desc" => select
                .order_by_desc(LastName)
                .order_by_desc(FirstName)
                .order_by_desc(Id),
            // Unknown values deliberately fall back to the same order as the
            // default: a typo in a query string must not turn into a 500.
            _ => select.order_by_desc(OrderDate).order_by_desc(Id),
        }
    }

    fn order_filter(query: &OrderQuery) -> ApiResult<Condition> {
        let mut condition = Condition::all();
        if let Some(status) = &query.status {
            condition =
                condition.add(order::Column::Status.eq(crate::validate::order_status(status)?));
        }
        if let Some(customer_id) = query.customer_id {
            condition = condition.add(order::Column::CustomerId.eq(customer_id));
        }
        if let Some(search) = search_term(query.search.as_deref()) {
            condition = condition.add(
                Condition::any()
                    .add(ci_contains(
                        (entity::customer::Entity, customer::Column::FirstName),
                        search,
                    ))
                    .add(ci_contains(
                        (entity::customer::Entity, customer::Column::LastName),
                        search,
                    ))
                    .add(ci_contains(
                        (entity::customer::Entity, customer::Column::Email),
                        search,
                    )),
            );
        }
        Ok(condition)
    }
}

#[async_trait::async_trait]
impl OrderRepository for SeaOrmOrderRepository {
    async fn list(&self, query: &OrderQuery) -> ApiResult<Page<OrderDto>> {
        let (page, per_page, offset) = crate::util::page_params(query.page, query.per_page);
        let filter = Self::order_filter(query)?;

        let total = crate::util::count_rows(
            Order::find()
                .join(JoinType::InnerJoin, entity::order::Relation::Customer.def())
                .filter(filter.clone()),
            &self.db,
        )
        .await? as i64;

        let items = Self::sorted(
            crate::queries::order_summary().filter(filter),
            query.sort.as_deref(),
        )
        .limit(per_page as u64)
        .offset(offset as u64)
        .into_partial_model::<OrderDto>()
        .all(&self.db)
        .await?;

        Ok(Page {
            items,
            total,
            page,
            per_page,
        })
    }

    async fn get_detail(&self, id: i32) -> ApiResult<OrderDetailDto> {
        let header = crate::queries::order_summary()
            .filter(order::Column::Id.eq(id))
            .into_partial_model::<OrderDto>()
            .one(&self.db)
            .await?
            .ok_or_else(|| ApiError::NotFound("Order not found".into()))?;

        let items = OrderItem::find()
            .join(
                JoinType::InnerJoin,
                entity::order_item::Relation::Product.def(),
            )
            .join(
                JoinType::InnerJoin,
                entity::order_item::Relation::Currency.def(),
            )
            .filter(order_item::Column::OrderId.eq(id))
            .order_by_asc(order_item::Column::Id)
            .into_partial_model::<OrderItemDto>()
            .all(&self.db)
            .await?;

        Ok(OrderDetailDto {
            order: header,
            items,
        })
    }

    async fn create(&self, input: OrderInput) -> ApiResult<OrderDetailDto> {
        // Shape first: "this order has no lines" is a better answer than
        // "that customer is missing" when both are wrong.
        if input.items.is_empty() {
            return Err(ApiError::field_error(
                "items",
                "An order needs at least one item",
            ));
        }
        if input.items.len() > crate::validate::order::MAX_LINES {
            return Err(ApiError::field_error(
                "items",
                format!(
                    "An order can hold at most {} items",
                    crate::validate::order::MAX_LINES
                ),
            ));
        }
        if !self.exists_customer(input.customer_id).await? {
            return Err(ApiError::field_error(
                "customer_id",
                "Customer does not exist",
            ));
        }

        // Merge duplicate product ids
        let mut quantities: std::collections::BTreeMap<i32, i32> =
            std::collections::BTreeMap::new();
        for item in &input.items {
            let quantity = crate::validate::quantity(item.quantity, "items")?;
            let entry = quantities.entry(item.product_id).or_insert(0);
            *entry = entry.checked_add(quantity).ok_or_else(|| {
                ApiError::field_error("items", "Quantity too large for this order")
            })?;
        }

        let txn = self
            .db
            .begin()
            .await
            .map_err(|e| crate::error::map_db_error(e, "begin transaction"))?;

        let mut total_minor: i64 = 0;
        let mut currency: Option<String> = None;
        let mut locked: Vec<(entity::prelude::ProductModel, i32)> = Vec::new();

        for (product_id, quantity) in quantities {
            let product = Product::find_by_id(product_id)
                .lock(sea_orm::sea_query::LockType::Update)
                .one(&txn)
                .await?
                .ok_or_else(|| {
                    ApiError::field_error("items", "A product in this order does not exist")
                })?;

            if product.stock < quantity {
                return Err(ApiError::Validation {
                    message: format!(
                        "Insufficient stock for '{}': requested {quantity}, available {}",
                        product.name, product.stock
                    ),
                    field: Some("items".into()),
                });
            }

            match &currency {
                None => currency = Some(product.currency_code.clone()),
                Some(code) if *code != product.currency_code => {
                    return Err(ApiError::field_error(
                        "items",
                        "All products in one order must use the same currency",
                    ))
                }
                Some(_) => {}
            }

            let line_total = product
                .price_minor
                .checked_mul(i64::from(quantity))
                .and_then(|line| total_minor.checked_add(line))
                .ok_or_else(|| ApiError::field_error("items", "Order total is too large"))?;
            total_minor = line_total;

            locked.push((product, quantity));
        }

        let currency = currency.ok_or_else(|| ApiError::field_error("items", "No order lines"))?;

        let order_id = insert_order_header(&txn, input.customer_id, total_minor, &currency).await?;

        for (product, quantity) in &locked {
            insert_order_line(&txn, order_id, product, *quantity).await?;

            let mut am = product.clone().into_active_model();
            am.stock = Set(product.stock - quantity);
            am.update(&txn).await?;
        }

        txn.commit()
            .await
            .map_err(|e| crate::error::map_db_error(e, "commit"))?;

        self.get_detail(order_id).await
    }

    /// Change an order's status and keep the stock ledger in step.
    ///
    /// Checkout takes the units out of stock. Cancelling therefore has to put
    /// them back, and reopening a cancelled order has to take them out again —
    /// otherwise the shelf and the order list drift apart. The header row is
    /// locked for the whole transaction so a double click cannot restore the
    /// same units twice.
    async fn update_status(&self, id: i32, status: OrderStatus) -> ApiResult<OrderDetailDto> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|e| crate::error::map_db_error(e, "begin transaction"))?;

        let existing = Order::find_by_id(id)
            .lock(sea_orm::sea_query::LockType::Update)
            .one(&txn)
            .await?
            .ok_or_else(|| ApiError::NotFound("Order not found".into()))?;

        if existing.status != status {
            let lines = OrderItem::find()
                .filter(order_item::Column::OrderId.eq(id))
                .all(&txn)
                .await?;

            match stock_effect(existing.status, status) {
                Some(StockEffect::Restore) => restore_stock(&txn, &lines).await?,
                Some(StockEffect::Consume) => consume_stock(&txn, &lines).await?,
                None => {}
            }

            let mut am = existing.into_active_model();
            am.status = Set(status);
            am.update(&txn)
                .await
                .map_err(|e| crate::error::map_db_error(e, "update"))?;
        }

        txn.commit()
            .await
            .map_err(|e| crate::error::map_db_error(e, "commit"))?;
        self.get_detail(id).await
    }

    async fn delete(&self, id: i32) -> ApiResult<()> {
        let txn = self.db.begin().await?;

        let existing = Order::find_by_id(id)
            .lock(sea_orm::sea_query::LockType::Update)
            .one(&txn)
            .await?
            .ok_or_else(|| ApiError::NotFound("Order not found".into()))?;

        let lines = OrderItem::find()
            .filter(order_item::Column::OrderId.eq(id))
            .all(&txn)
            .await?;

        Order::delete_by_id(id)
            .exec(&txn)
            .await
            .map_err(|e| crate::error::map_db_error(e, "delete order"))?;

        // A cancelled order already handed its units back; restoring again
        // would invent stock out of nowhere.
        if existing.status != OrderStatus::Cancelled {
            restore_stock(&txn, &lines).await?;
        }
        txn.commit()
            .await
            .map_err(|e| crate::error::map_db_error(e, "commit"))?;
        Ok(())
    }

    async fn exists_customer(&self, id: i32) -> ApiResult<bool> {
        Ok(Customer::find_by_id(id).one(&self.db).await?.is_some())
    }

    async fn list_products_for_picker(&self, limit: i64) -> ApiResult<Vec<ProductDto>> {
        let items = SeaOrmProductRepository::product_query()
            .order_by_asc(product::Column::Name)
            .order_by_asc(product::Column::Id)
            .limit(limit as u64)
            .into_partial_model::<ProductDto>()
            .all(&self.db)
            .await?;
        Ok(items)
    }

    async fn list_customers_for_order(&self, limit: i64) -> ApiResult<Vec<CustomerDto>> {
        let items = Customer::find()
            .order_by_asc(customer::Column::LastName)
            .order_by_asc(customer::Column::FirstName)
            .order_by_asc(customer::Column::Id)
            .limit(limit as u64)
            .into_partial_model::<CustomerDto>()
            .all(&self.db)
            .await?;
        Ok(items)
    }
}

/// What a status change does to the stock ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StockEffect {
    /// The units come back to the shelf (order cancelled).
    Restore,
    /// The units leave the shelf again (cancelled order reopened).
    Consume,
}

/// The stock movement a transition needs, or `None` when the status change
/// does not touch stock (any move that neither enters nor leaves `CANCELLED`).
pub(super) fn stock_effect(from: OrderStatus, to: OrderStatus) -> Option<StockEffect> {
    match (from, to) {
        (OrderStatus::Cancelled, OrderStatus::Cancelled) => None,
        (OrderStatus::Cancelled, _) => Some(StockEffect::Consume),
        (_, OrderStatus::Cancelled) => Some(StockEffect::Restore),
        _ => None,
    }
}

/// Take each line's quantity back out of stock — the reverse of
/// `restore_stock`, used when a cancelled order is reopened.
///
/// The same check as checkout applies: if the units have been sold meanwhile
/// the reopen is refused instead of driving stock negative. Products are
/// locked in id order (the `BTreeMap` key) so two concurrent reopens cannot
/// deadlock by grabbing the same two rows in opposite order.
async fn consume_stock(
    txn: &DatabaseTransaction,
    lines: &[entity::order_item::Model],
) -> ApiResult<()> {
    let mut needed: std::collections::BTreeMap<i32, i32> = std::collections::BTreeMap::new();
    for line in lines {
        let entry = needed.entry(line.product_id).or_insert(0);
        *entry = entry
            .checked_add(line.quantity)
            .ok_or_else(|| ApiError::field_error("status", "Quantity too large for this order"))?;
    }

    for (product_id, quantity) in needed {
        let product = Product::find_by_id(product_id)
            .lock(sea_orm::sea_query::LockType::Update)
            .one(txn)
            .await?
            .ok_or_else(|| {
                ApiError::field_error("status", "A product in this order no longer exists")
            })?;

        if product.stock < quantity {
            return Err(ApiError::Validation {
                message: format!(
                    "Cannot reopen the order: '{}' needs {quantity} units, {} left in stock",
                    product.name, product.stock
                ),
                field: Some("status".into()),
            });
        }

        let remaining = product.stock - quantity;
        let mut am = product.into_active_model();
        am.stock = Set(remaining);
        am.update(txn).await?;
    }
    Ok(())
}

async fn insert_order_header(
    txn: &DatabaseTransaction,
    customer_id: i32,
    total_minor: i64,
    currency: &str,
) -> Result<i32, ApiError> {
    let am = entity::order::ActiveModel {
        id: NotSet,
        customer_id: Set(customer_id),
        order_date: Set(chrono::Utc::now().naive_utc()),
        status: Set(OrderStatus::Pending),
        total_amount_minor: Set(total_minor),
        currency_code: Set(currency.to_owned()),
    };
    let model = am
        .insert(txn)
        .await
        .map_err(|e| crate::error::map_db_error(e, "insert order"))?;
    Ok(model.id)
}

async fn insert_order_line(
    txn: &DatabaseTransaction,
    order_id: i32,
    product: &entity::prelude::ProductModel,
    quantity: i32,
) -> Result<(), ApiError> {
    let am = entity::order_item::ActiveModel {
        id: NotSet,
        order_id: Set(order_id),
        product_id: Set(product.id),
        quantity: Set(quantity),
        unit_price_minor: Set(product.price_minor),
        currency_code: Set(product.currency_code.clone()),
    };
    am.insert(txn)
        .await
        .map_err(|e| crate::error::map_db_error(e, "insert order item"))?;
    Ok(())
}
