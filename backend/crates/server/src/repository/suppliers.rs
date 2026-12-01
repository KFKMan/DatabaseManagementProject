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

        match sort.unwrap_or("name") {
            "name_desc" => select.order_by_desc(Name).order_by_desc(Id),
            "products_asc" => select
                .order_by_asc(product_count())
                .order_by_asc(Name)
                .order_by_asc(Id),
            "products_desc" => select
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
            .ok_or_else(|| ApiError::NotFound("Supplier not found".into()))
    }

    async fn create(&self, input: SupplierInput) -> ApiResult<SupplierDto> {
        use crate::validate;
        let name = validate::name(&input.name, "name")?;
        let contact_person = validate::name(&input.contact_person, "contact_person")?;
        let phone = validate::phone(&input.phone, "phone")?;
        let email = validate::email(&input.email, "email")?;
        let address = validate::text(
            &input.address,
            "address",
            crate::validate::text::ADDRESS_MAX_CHARS,
        )?;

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
        use crate::validate;

        let existing = Supplier::find_by_id(id)
            .one(&self.db)
            .await?
            .ok_or_else(|| ApiError::NotFound("Supplier not found".into()))?;

        let name = validate::name(&input.name, "name")?;
        let contact_person = validate::name(&input.contact_person, "contact_person")?;
        let phone = validate::phone(&input.phone, "phone")?;
        let email = validate::email(&input.email, "email")?;
        let address = validate::text(
            &input.address,
            "address",
            crate::validate::text::ADDRESS_MAX_CHARS,
        )?;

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
            return Err(ApiError::NotFound("Supplier not found".into()));
        }
        Ok(())
    }

    async fn exists(&self, id: i32) -> ApiResult<bool> {
        Ok(Supplier::find_by_id(id).one(&self.db).await?.is_some())
    }
}
