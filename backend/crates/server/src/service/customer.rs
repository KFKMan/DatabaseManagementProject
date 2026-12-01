use super::*;

pub struct DefaultCustomerService {
    repo: Arc<dyn CustomerRepository>,
}

impl DefaultCustomerService {
    pub fn new(repo: Arc<dyn CustomerRepository>) -> Self {
        Self { repo }
    }
}

#[async_trait::async_trait]
impl CustomerService for DefaultCustomerService {
    async fn list(&self, query: CustomerQuery) -> ApiResult<Page<CustomerDto>> {
        self.repo.list(&query).await
    }

    async fn get(&self, id: i32) -> ApiResult<CustomerDto> {
        self.repo.get(id).await
    }

    /// The repository's validators are the single source of truth for the
    /// required/length/format rules, so the service does not re-spell them.
    async fn create(&self, input: CustomerInput) -> ApiResult<CustomerDto> {
        self.repo.create(input).await
    }

    async fn update(&self, id: i32, patch: CustomerPatch) -> ApiResult<CustomerDto> {
        self.repo.update(id, patch).await
    }

    /// Deletes the customer; their orders are removed by the database
    /// CASCADE, and the repository returns the stock those lines had taken.
    async fn delete(&self, id: i32) -> ApiResult<()> {
        self.repo.delete(id).await
    }

    async fn list_for_order(&self) -> ApiResult<Vec<CustomerDto>> {
        self.repo.list_for_order(limits::PICKER_ITEMS).await
    }
}
