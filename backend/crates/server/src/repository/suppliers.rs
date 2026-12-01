use super::*;

/// SeaORM-based supplier repository.
pub struct SeaOrmSupplierRepository {
    db: DatabaseConnection,
}

impl SeaOrmSupplierRepository {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }

    fn supplier_query() -> sea_orm::Select<Supplier> {
        Supplier::find()
            .join_rev(
                JoinType::LeftJoin,
                entity::product::Relation::Supplier.def(),
            )
            .group_by(supplier::Column::Id)
    }

    /// Validate the whole payload once; create and update share these rules.
    fn validated(input: &SupplierInput) -> ApiResult<(String, String, String, String, String)> {
        use crate::validate;
        Ok((
            validate::name(&input.name, field::NAME)?,
            validate::name(&input.contact_person, field::CONTACT_PERSON)?,
            validate::phone(&input.phone, field::PHONE)?,
            validate::email(&input.email, field::EMAIL)?,
            validate::text(
                &input.address,
                field::ADDRESS,
                crate::validate::text::ADDRESS_MAX_CHARS,
            )?,
        ))
    }

    fn supplier_filter(query: &SupplierQuery) -> Condition {
        let mut condition = Condition::all();
        if let Some(search) = search_term(query.search.as_deref()) {
            condition = condition.add(
                Condition::any()
                    .add(ci_contains(
                        (entity::supplier::Entity, supplier::Column::Name),
                        search,
                    ))
                    .add(ci_contains(
                        (entity::supplier::Entity, supplier::Column::ContactPerson),
                        search,
                    ))
                    .add(ci_contains(
                        (entity::supplier::Entity, supplier::Column::Email),
                        search,
                    ))
                    .add(ci_contains(
                        (entity::supplier::Entity, supplier::Column::Phone),
                        search,
                    )),
            );
        }
        condition
    }

    /// Same contract as the category sorter: real product counts, stable
    /// pagination.
    pub(super) fn sorted(
        select: sea_orm::Select<Supplier>,
        sort: Option<&str>,
    ) -> sea_orm::Select<Supplier> {
        use supplier::Column::{Id, Name};

        match sort.unwrap_or(sort::supplier::DEFAULT) {
            sort::supplier::NAME_DESC => select.order_by_desc(Name).order_by_desc(Id),
            sort::supplier::PRODUCTS_ASC => select
                .order_by_asc(product_count())
                .order_by_asc(Name)
                .order_by_asc(Id),
            sort::supplier::PRODUCTS_DESC => select
                .order_by_desc(product_count())
                .order_by_asc(Name)
                .order_by_asc(Id),
            _ => select.order_by_asc(Name).order_by_asc(Id),
        }
    }
}

#[async_trait::async_trait]
impl SupplierRepository for SeaOrmSupplierRepository {
    async fn list(&self, query: &SupplierQuery) -> ApiResult<Page<SupplierDto>> {
        list_page!(
            self,
            query,
            Self::supplier_filter(query),
            Supplier::find(),
            Self::sorted(Self::supplier_query(), query.sort.as_deref()),
            SupplierDto
        )
    }

    async fn get(&self, id: i32) -> ApiResult<SupplierDto> {
        Self::supplier_query()
            .filter(supplier::Column::Id.eq(id))
            .into_partial_model::<SupplierDto>()
            .one(&self.db)
            .await?
            .ok_or_else(|| ApiError::not_found("Supplier"))
    }

    async fn create(&self, input: SupplierInput) -> ApiResult<SupplierDto> {
        let (name, contact_person, phone, email, address) = Self::validated(&input)?;

        let am = entity::supplier::ActiveModel {
            id: NotSet,
            name: Set(name),
            contact_person: Set(contact_person),
            phone: Set(phone),
            email: Set(email),
            address: Set(address),
        };
        let model = am
            .insert(&self.db)
            .await
            .map_err(|e| crate::error::map_db_error(e, "insert"))?;
        self.get(model.id).await
    }

    async fn update(&self, id: i32, input: SupplierInput) -> ApiResult<SupplierDto> {
        let existing = Supplier::find_by_id(id)
            .one(&self.db)
            .await?
            .ok_or_else(|| ApiError::not_found("Supplier"))?;

        let (name, contact_person, phone, email, address) = Self::validated(&input)?;

        let mut am = existing.into_active_model();
        am.name = Set(name);
        am.contact_person = Set(contact_person);
        am.phone = Set(phone);
        am.email = Set(email);
        am.address = Set(address);

        am.update(&self.db)
            .await
            .map_err(|e| crate::error::map_db_error(e, "update"))?;
        self.get(id).await
    }

    async fn delete(&self, id: i32) -> ApiResult<()> {
        let result = Supplier::delete_by_id(id)
            .exec(&self.db)
            .await
            .map_err(|e| crate::error::map_db_error(e, "delete"))?;
        if result.rows_affected == 0 {
            return Err(ApiError::not_found("Supplier"));
        }
        Ok(())
    }

    async fn exists(&self, id: i32) -> ApiResult<bool> {
        exists_by_pk::<Supplier>(&self.db, id).await
    }
}
