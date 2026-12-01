use super::*;

/// SeaORM-based category repository.
pub struct SeaOrmCategoryRepository {
    db: DatabaseConnection,
}

impl SeaOrmCategoryRepository {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }

    fn category_query() -> sea_orm::Select<Category> {
        Category::find()
            .join_rev(
                JoinType::LeftJoin,
                entity::product::Relation::Category.def(),
            )
            .group_by(category::Column::Id)
    }

    /// Validate the whole payload once; create and update use the same rules.
    fn validated(input: &CategoryInput) -> ApiResult<(String, String)> {
        use crate::validate;
        Ok((
            validate::name(&input.name, field::NAME)?,
            validate::text(
                &input.description,
                field::DESCRIPTION,
                crate::validate::text::DESCRIPTION_MAX_CHARS,
            )?,
        ))
    }

    fn category_filter(query: &CategoryQuery) -> Condition {
        let mut condition = Condition::all();
        if let Some(search) = search_term(query.search.as_deref()) {
            condition = condition.add(
                Condition::any()
                    .add(ci_contains(
                        (entity::category::Entity, category::Column::Name),
                        search,
                    ))
                    .add(ci_contains(
                        (entity::category::Entity, category::Column::Description),
                        search,
                    )),
            );
        }
        condition
    }

    /// Apply the requested sort, ending every branch with a tie-breaker so
    /// pagination stays stable (see `SeaOrmProductRepository::sorted`).
    ///
    /// `products_asc`/`products_desc` order by the same `COUNT(product.id)`
    /// the DTO reports — ordering by `category.id` here would look plausible
    /// and sort by nothing the user asked for.
    pub(super) fn sorted(
        select: sea_orm::Select<Category>,
        sort: Option<&str>,
    ) -> sea_orm::Select<Category> {
        use category::Column::{Id, Name};

        match sort.unwrap_or(sort::category::DEFAULT) {
            sort::category::NAME_DESC => select.order_by_desc(Name).order_by_desc(Id),
            sort::category::PRODUCTS_ASC => select
                .order_by_asc(product_count())
                .order_by_asc(Name)
                .order_by_asc(Id),
            sort::category::PRODUCTS_DESC => select
                .order_by_desc(product_count())
                .order_by_asc(Name)
                .order_by_asc(Id),
            _ => select.order_by_asc(Name).order_by_asc(Id),
        }
    }
}

#[async_trait::async_trait]
impl CategoryRepository for SeaOrmCategoryRepository {
    async fn list(&self, query: &CategoryQuery) -> ApiResult<Page<CategoryDto>> {
        list_page!(
            self,
            query,
            Self::category_filter(query),
            Category::find(),
            Self::sorted(Self::category_query(), query.sort.as_deref()),
            CategoryDto
        )
    }

    async fn get(&self, id: i32) -> ApiResult<CategoryDto> {
        Self::category_query()
            .filter(category::Column::Id.eq(id))
            .into_partial_model::<CategoryDto>()
            .one(&self.db)
            .await?
            .ok_or_else(|| ApiError::not_found("Category"))
    }

    async fn create(&self, input: CategoryInput) -> ApiResult<CategoryDto> {
        let (name, description) = Self::validated(&input)?;

        let am = entity::category::ActiveModel {
            id: NotSet,
            name: Set(name),
            description: Set(description),
        };
        let model = am
            .insert(&self.db)
            .await
            .map_err(|e| crate::error::map_db_error(e, "insert"))?;
        self.get(model.id).await
    }

    async fn update(&self, id: i32, input: CategoryInput) -> ApiResult<CategoryDto> {
        let existing = Category::find_by_id(id)
            .one(&self.db)
            .await?
            .ok_or_else(|| ApiError::not_found("Category"))?;

        let (name, description) = Self::validated(&input)?;

        let mut am = existing.into_active_model();
        am.name = Set(name);
        am.description = Set(description);

        am.update(&self.db)
            .await
            .map_err(|e| crate::error::map_db_error(e, "update"))?;
        self.get(id).await
    }

    async fn delete(&self, id: i32) -> ApiResult<()> {
        let result = Category::delete_by_id(id)
            .exec(&self.db)
            .await
            .map_err(|e| crate::error::map_db_error(e, "delete"))?;
        if result.rows_affected == 0 {
            return Err(ApiError::not_found("Category"));
        }
        Ok(())
    }

    async fn exists(&self, id: i32) -> ApiResult<bool> {
        exists_by_pk::<Category>(&self.db, id).await
    }
}
