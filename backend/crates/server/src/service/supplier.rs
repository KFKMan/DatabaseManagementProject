use super::*;

pub struct DefaultSupplierService {
    repo: Arc<dyn SupplierRepository>,
}

impl DefaultSupplierService {
    pub fn new(repo: Arc<dyn SupplierRepository>) -> Self {
        Self { repo }
    }
}

#[async_trait::async_trait]
impl SupplierService for DefaultSupplierService {
    async fn list(&self, query: SupplierQuery) -> ApiResult<Page<SupplierDto>> {
        self.repo.list(&query).await
    }

    async fn get(&self, id: i32) -> ApiResult<SupplierDto> {
        self.repo.get(id).await
    }

    /// Validation lives in the repository (one rule, one message).
    async fn create(&self, input: SupplierInput) -> ApiResult<SupplierDto> {
        self.repo.create(input).await
    }

    async fn update(&self, id: i32, input: SupplierInput) -> ApiResult<SupplierDto> {
        self.repo.update(id, input).await
    }

    async fn delete(&self, id: i32) -> ApiResult<()> {
        self.repo.delete(id).await
    }
}
