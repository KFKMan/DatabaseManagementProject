use super::*;

pub struct DefaultCurrencyService {
    repo: Arc<dyn CurrencyRepository>,
}

impl DefaultCurrencyService {
    pub fn new(repo: Arc<dyn CurrencyRepository>) -> Self {
        Self { repo }
    }
}

#[async_trait::async_trait]
impl CurrencyService for DefaultCurrencyService {
    async fn list(&self) -> ApiResult<Vec<CurrencyDto>> {
        self.repo.list().await
    }

    async fn get(&self, code: &str) -> ApiResult<CurrencyDto> {
        self.repo.get(code).await
    }

    async fn get_base(&self) -> ApiResult<CurrencyDto> {
        self.repo.get_base().await
    }
}
