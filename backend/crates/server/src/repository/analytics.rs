use super::*;

/// SeaORM-based analytics repository.
pub struct SeaOrmAnalyticsRepository {
    db: DatabaseConnection,
}

impl SeaOrmAnalyticsRepository {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl AnalyticsRepository for SeaOrmAnalyticsRepository {
    async fn get_dashboard(&self) -> ApiResult<DashboardDto> {
        use crate::exprs::{cast_bigint, col, sum};

        let base_currency = Currency::find()
            .filter(entity::currency::Column::IsBase.eq(true))
            .one(&self.db)
            .await?
            .ok_or_else(|| ApiError::general(messages::BASE_CURRENCY_MISSING))?;

        // The revenue figure below counts base-currency orders only, so the
        // average's denominator has to count exactly the same rows — otherwise
        // a USD order would deflate a TRY average.
        let billable_orders = crate::util::count_rows(
            Order::find()
                .filter(order::Column::Status.ne(OrderStatus::Cancelled))
                .filter(order::Column::CurrencyCode.eq(base_currency.code.clone())),
            &self.db,
        )
        .await?;

        let (categories, suppliers, products, customers, orders, low_stock_count) = tokio::try_join!(
            crate::util::count_rows(Category::find(), &self.db),
            crate::util::count_rows(Supplier::find(), &self.db),
            crate::util::count_rows(Product::find(), &self.db),
            crate::util::count_rows(Customer::find(), &self.db),
            crate::util::count_rows(Order::find(), &self.db),
            // The list below is capped at five, so the KPI needs its own
            // count of every product at or below the threshold.
            crate::util::count_rows(
                Product::find()
                    .filter(product::Column::Stock.lte(crate::util::LOW_STOCK_THRESHOLD)),
                &self.db,
            ),
        )?;

        let total_revenue_minor = Order::find()
            .join(JoinType::InnerJoin, entity::order::Relation::Currency.def())
            .filter(entity::order::Column::Status.ne(OrderStatus::Cancelled))
            .filter(entity::order::Column::CurrencyCode.eq(base_currency.code.clone()))
            .select_only()
            // `SUM(bigint)` comes back as NUMERIC; the cast keeps the i64 decode.
            .column_as(
                cast_bigint(sum(col(order::Column::TotalAmountMinor))),
                "total",
            )
            .into_tuple::<Option<i64>>()
            .one(&self.db)
            .await?
            .flatten()
            .unwrap_or(0);

        let low_stock = Product::find()
            .join(
                JoinType::InnerJoin,
                entity::product::Relation::Category.def(),
            )
            .filter(product::Column::Stock.lte(crate::util::LOW_STOCK_THRESHOLD))
            .order_by_asc(product::Column::Stock)
            .limit(limits::DASHBOARD_LOW_STOCK)
            .into_partial_model::<LowStockProduct>()
            .all(&self.db)
            .await?;

        let recent_orders = crate::queries::order_summary()
            .order_by_desc(order::Column::OrderDate)
            .order_by_desc(order::Column::Id)
            .limit(limits::DASHBOARD_RECENT_ORDERS)
            .into_partial_model::<OrderDto>()
            .all(&self.db)
            .await?;

        // Revenue already skips cancelled orders, so the denominator must too.
        let average_order_minor = match billable_orders {
            0 => 0,
            count => total_revenue_minor / count as i64,
        };

        Ok(DashboardDto {
            categories: categories as i64,
            suppliers: suppliers as i64,
            products: products as i64,
            customers: customers as i64,
            orders: orders as i64,
            total_revenue_minor,
            average_order_minor,
            low_stock_count: low_stock_count as i64,
            low_stock,
            recent_orders,
        })
    }

    async fn sales_by_category(&self) -> ApiResult<Vec<CategorySalesDto>> {
        use crate::exprs::{col, product, sum};

        let line_revenue = product(
            col(order_item::Column::Quantity),
            col(order_item::Column::UnitPriceMinor),
        );
        // Biggest revenue first: the report reads as a ranking, and a
        // database is free to return grouped rows in any other order.
        let items = Category::find()
            .join(
                JoinType::InnerJoin,
                entity::category::Relation::Product.def(),
            )
            .join(
                JoinType::InnerJoin,
                entity::product::Relation::OrderItem.def(),
            )
            .join(
                JoinType::InnerJoin,
                entity::order_item::Relation::Order.def(),
            )
            .join(JoinType::InnerJoin, entity::order::Relation::Currency.def())
            .filter(order::Column::Status.ne(OrderStatus::Cancelled))
            // The UI formats every aggregate with the base currency's scale,
            // so only base-currency sales may be summed here.
            .filter(entity::currency::Column::IsBase.eq(true))
            .group_by(category::Column::Id)
            .group_by(category::Column::Name)
            .order_by_desc(sum(line_revenue))
            .order_by_asc(category::Column::Id)
            .into_partial_model::<CategorySalesDto>()
            .all(&self.db)
            .await?;
        Ok(items)
    }

    /// "Top customers" means *biggest spenders*, so the ranking is the same
    /// revenue the DTO reports — not the customer id.
    async fn top_customers(&self, limit: i64) -> ApiResult<Vec<TopCustomerDto>> {
        use crate::exprs::{col, sum};

        let spent = sum(col(order::Column::TotalAmountMinor));
        let items = Customer::find()
            .join(JoinType::InnerJoin, entity::customer::Relation::Order.def())
            .join(JoinType::InnerJoin, entity::order::Relation::Currency.def())
            .filter(entity::order::Column::Status.ne(OrderStatus::Cancelled))
            // Same rule as the category report: adding minor units from
            // different currencies would display a meaningless base amount.
            .filter(entity::currency::Column::IsBase.eq(true))
            .group_by(customer::Column::Id)
            .group_by(customer::Column::FirstName)
            .group_by(customer::Column::LastName)
            .order_by_desc(spent)
            .order_by_asc(customer::Column::Id)
            .limit(limit as u64)
            .into_partial_model::<TopCustomerDto>()
            .all(&self.db)
            .await?;
        Ok(items)
    }

    async fn order_search(&self, query: &OrderSearchQuery) -> ApiResult<Vec<OrderSearchRowDto>> {
        use crate::exprs::ci_contains;

        let mut q = OrderItem::find()
            .join(
                JoinType::InnerJoin,
                entity::order_item::Relation::Order.def(),
            )
            .join(JoinType::InnerJoin, entity::order::Relation::Customer.def())
            .join(
                JoinType::InnerJoin,
                entity::order_item::Relation::Product.def(),
            )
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
                entity::order_item::Relation::Currency.def(),
            );

        if let Some(search) = search_term(query.search.as_deref()) {
            q = q.filter(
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
                    ))
                    .add(ci_contains(
                        (entity::product::Entity, product::Column::Name),
                        search,
                    ))
                    .add(ci_contains(
                        (entity::category::Entity, category::Column::Name),
                        search,
                    ))
                    .add(ci_contains(
                        (entity::supplier::Entity, supplier::Column::Name),
                        search,
                    ))
                    .add(ci_contains(
                        (entity::product::Entity, product::Column::Barcode),
                        search,
                    )),
            );
        }
        if let Some(customer) = search_term(query.customer.as_deref()) {
            q = q.filter(
                Condition::any()
                    .add(ci_contains(
                        (entity::customer::Entity, customer::Column::FirstName),
                        customer,
                    ))
                    .add(ci_contains(
                        (entity::customer::Entity, customer::Column::LastName),
                        customer,
                    ))
                    .add(ci_contains(
                        (entity::customer::Entity, customer::Column::Email),
                        customer,
                    )),
            );
        }
        if let Some(product) = search_term(query.product.as_deref()) {
            q = q.filter(ci_contains(
                (entity::product::Entity, product::Column::Name),
                product,
            ));
        }
        if let Some(status) = &query.status {
            q = q.filter(order::Column::Status.eq(crate::validate::order_status(status)?));
        }
        // Whole-day bounds: `from` starts at midnight and `to` is exclusive at
        // the next midnight, so an order stored at 23:59:59.500 still belongs
        // to the selected day instead of falling outside the range.
        if let Some(from) = query.from {
            q = q.filter(order::Column::OrderDate.gte(from.and_time(chrono::NaiveTime::MIN)));
        }
        if let Some(to) = query.to {
            let end = to
                .and_time(chrono::NaiveTime::MIN)
                .checked_add_signed(chrono::TimeDelta::days(1))
                .unwrap_or(chrono::NaiveDateTime::MAX);
            q = q.filter(order::Column::OrderDate.lt(end));
        }

        let items = q
            .order_by_desc(order::Column::OrderDate)
            .order_by_desc(order_item::Column::Id)
            .limit(limits::REPORT_SEARCH_ROWS)
            .into_partial_model::<OrderSearchRowDto>()
            .all(&self.db)
            .await?;
        Ok(items)
    }
}
