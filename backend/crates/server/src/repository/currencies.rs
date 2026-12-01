use super::*;

/// SeaORM-based currency repository.
pub struct SeaOrmCurrencyRepository {
    db: DatabaseConnection,
}

impl SeaOrmCurrencyRepository {
    pub fn new(db: DatabaseConnection) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl CurrencyRepository for SeaOrmCurrencyRepository {
    async fn list(&self) -> ApiResult<Vec<CurrencyDto>> {
        let items = Currency::find()
            .order_by_asc(entity::currency::Column::Code)
            .into_partial_model::<CurrencyDto>()
            .all(&self.db)
            .await?;
        Ok(items)
    }

    async fn get(&self, code: &str) -> ApiResult<CurrencyDto> {
        Currency::find_by_id(code.to_uppercase())
            .into_partial_model::<CurrencyDto>()
            .one(&self.db)
            .await?
            .ok_or_else(|| ApiError::NotFound("Currency not found".into()))
    }

    async fn get_base(&self) -> ApiResult<CurrencyDto> {
        Currency::find()
            .filter(entity::currency::Column::IsBase.eq(true))
            .into_partial_model::<CurrencyDto>()
            .one(&self.db)
            .await?
            .ok_or_else(|| ApiError::NotFound("Base currency not found".into()))
    }
}
