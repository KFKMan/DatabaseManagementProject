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

    async fn create(&self, input: CustomerInput) -> ApiResult<CustomerDto> {
        if input.first_name.trim().is_empty() {
            return Err(ApiError::field_error(
                "first_name",
                "First name is required",
            ));
        }
        if input.last_name.trim().is_empty() {
            return Err(ApiError::field_error("last_name", "Last name is required"));
        }
        if input.email.trim().is_empty() {
            return Err(ApiError::field_error("email", "Email is required"));
        }
        self.repo.create(input).await
    }

    async fn update(&self, id: i32, patch: CustomerPatch) -> ApiResult<CustomerDto> {
        if let Some(first_name) = &patch.first_name {
            if first_name.trim().is_empty() {
                return Err(ApiError::field_error(
                    "first_name",
                    "First name is required",
                ));
            }
        }
        if let Some(last_name) = &patch.last_name {
            if last_name.trim().is_empty() {
                return Err(ApiError::field_error("last_name", "Last name is required"));
            }
        }
        if let Some(email) = &patch.email {
            if email.trim().is_empty() {
                return Err(ApiError::field_error("email", "Email is required"));
            }
        }
        self.repo.update(id, patch).await
    }

    /// Deletes the customer; their orders are removed by the database
    /// CASCADE, and the repository returns the stock those lines had taken.
    async fn delete(&self, id: i32) -> ApiResult<()> {
        self.repo.delete(id).await
    }

    async fn list_for_order(&self) -> ApiResult<Vec<CustomerDto>> {
        self.repo.list_for_order(100).await
    }
}
