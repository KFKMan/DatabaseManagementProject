use super::*;

/// SeaORM-based customer repository.
pub struct SeaOrmCustomerRepository {
    db: DatabaseConnection,
}

impl SeaOrmCustomerRepository {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }

    pub(super) fn customer_query() -> sea_orm::Select<Customer> {
        Customer::find()
            .join_rev(JoinType::LeftJoin, entity::order::Relation::Customer.def())
            // `total_spent_minor` below counts base-currency orders only, so
            // the aggregate needs the joined currency row. LEFT JOIN keeps
            // customers who have not ordered anything yet in the result.
            .join(JoinType::LeftJoin, entity::order::Relation::Currency.def())
            .group_by(customer::Column::Id)
    }

    fn customer_filter(query: &CustomerQuery) -> Condition {
        let mut condition = Condition::all();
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
        condition
    }

    /// `orders_asc`/`orders_desc` order by the real order count (the same
    /// `COUNT(order.id)` the DTO reports), then by name and id.
    pub(super) fn sorted(
        select: sea_orm::Select<Customer>,
        sort: Option<&str>,
    ) -> sea_orm::Select<Customer> {
        use customer::Column::{Email, FirstName, Id, LastName};

        match sort.unwrap_or(sort::customer::DEFAULT) {
            sort::customer::NAME_DESC => select.order_by_desc(LastName).order_by_desc(Id),
            sort::customer::EMAIL => select.order_by_asc(Email).order_by_asc(Id),
            sort::customer::EMAIL_DESC => select.order_by_desc(Email).order_by_asc(Id),
            sort::customer::ORDERS_DESC => select
                .order_by_desc(order_count())
                .order_by_asc(LastName)
                .order_by_asc(FirstName)
                .order_by_asc(Id),
            sort::customer::ORDERS_ASC => select
                .order_by_asc(order_count())
                .order_by_asc(LastName)
                .order_by_asc(FirstName)
                .order_by_asc(Id),
            _ => select
                .order_by_asc(LastName)
                .order_by_asc(FirstName)
                .order_by_asc(Id),
        }
    }
}

#[async_trait::async_trait]
impl CustomerRepository for SeaOrmCustomerRepository {
    async fn list(&self, query: &CustomerQuery) -> ApiResult<Page<CustomerDto>> {
        list_page!(
            self,
            query,
            Self::customer_filter(query),
            Customer::find(),
            Self::sorted(Self::customer_query(), query.sort.as_deref()),
            CustomerDto
        )
    }

    async fn get(&self, id: i32) -> ApiResult<CustomerDto> {
        Self::customer_query()
            .filter(customer::Column::Id.eq(id))
            .into_partial_model::<CustomerDto>()
            .one(&self.db)
            .await?
            .ok_or_else(|| ApiError::not_found("Customer"))
    }

    async fn create(&self, input: CustomerInput) -> ApiResult<CustomerDto> {
        use crate::validate;
        let first_name = validate::name(&input.first_name, field::FIRST_NAME)?;
        let last_name = validate::name(&input.last_name, field::LAST_NAME)?;
        let email = validate::email(&input.email, field::EMAIL)?;
        let phone = validate::phone(&input.phone, field::PHONE)?;
        let address = validate::text(
            &input.address,
            field::ADDRESS,
            crate::validate::text::ADDRESS_MAX_CHARS,
        )?;

        let am = entity::customer::ActiveModel {
            id: NotSet,
            first_name: Set(first_name),
            last_name: Set(last_name),
            email: Set(email),
            phone: Set(phone),
            address: Set(address),
        };
        let model = am
            .insert(&self.db)
            .await
            .map_err(|e| crate::error::map_db_error(e, "insert"))?;
        self.get(model.id).await
    }

    async fn update(&self, id: i32, patch: CustomerPatch) -> ApiResult<CustomerDto> {
        use crate::validate;

        let existing = Customer::find_by_id(id)
            .one(&self.db)
            .await?
            .ok_or_else(|| ApiError::not_found("Customer"))?;

        let mut am = existing.into_active_model();
        if let Some(first_name) = &patch.first_name {
            am.first_name = Set(validate::name(first_name, field::FIRST_NAME)?);
        }
        if let Some(last_name) = &patch.last_name {
            am.last_name = Set(validate::name(last_name, field::LAST_NAME)?);
        }
        if let Some(email) = &patch.email {
            am.email = Set(validate::email(email, field::EMAIL)?);
        }
        if let Some(phone) = &patch.phone {
            am.phone = Set(validate::phone(phone, field::PHONE)?);
        }
        if let Some(address) = &patch.address {
            am.address = Set(validate::text(
                address,
                field::ADDRESS,
                crate::validate::text::ADDRESS_MAX_CHARS,
            )?);
        }

        am.update(&self.db)
            .await
            .map_err(|e| crate::error::map_db_error(e, "update"))?;
        self.get(id).await
    }

    /// Delete a customer *and* put the stock of their orders back.
    ///
    /// `orders.customer_id` is `ON DELETE CASCADE`, so the database removes
    /// the orders (and their lines) for us. Each line of a *live* order had
    /// decremented a product's stock at checkout, so those units have to
    /// return here — otherwise the CASCADE silently loses stock nobody sold.
    /// Lines of cancelled orders are skipped: cancelling already returned
    /// them, and adding them again would invent units.
    async fn delete(&self, id: i32) -> ApiResult<()> {
        let txn = self
            .db
            .begin()
            .await
            .map_err(|e| crate::error::map_db_error(e, "begin transaction"))?;

        let lines = OrderItem::find()
            .join(
                JoinType::InnerJoin,
                entity::order_item::Relation::Order.def(),
            )
            .filter(order::Column::CustomerId.eq(id))
            .filter(order::Column::Status.ne(OrderStatus::Cancelled))
            .all(&txn)
            .await?;

        let result = Customer::delete_by_id(id)
            .exec(&txn)
            .await
            .map_err(|e| crate::error::map_db_error(e, "delete"))?;
        if result.rows_affected == 0 {
            return Err(ApiError::not_found("Customer"));
        }

        restore_stock(&txn, &lines).await?;
        txn.commit()
            .await
            .map_err(|e| crate::error::map_db_error(e, "commit"))?;
        Ok(())
    }

    async fn exists(&self, id: i32) -> ApiResult<bool> {
        exists_by_pk::<Customer>(&self.db, id).await
    }

    async fn list_for_order(&self, limit: i64) -> ApiResult<Vec<CustomerDto>> {
        // The order wizard lists these in its customer picker.
        let items = Self::customer_query()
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
