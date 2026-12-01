use super::*;

pub struct DefaultCategoryService {
    repo: Arc<dyn CategoryRepository>,
}

impl DefaultCategoryService {
    pub fn new(repo: Arc<dyn CategoryRepository>) -> Self {
        Self { repo }
    }
}

#[async_trait::async_trait]
impl CategoryService for DefaultCategoryService {
    async fn list(&self, query: CategoryQuery) -> ApiResult<Page<CategoryDto>> {
        self.repo.list(&query).await
    }

    async fn get(&self, id: i32) -> ApiResult<CategoryDto> {
        self.repo.get(id).await
    }

    async fn create(&self, input: CategoryInput) -> ApiResult<CategoryDto> {
        if input.name.trim().is_empty() {
            return Err(ApiError::field_error("name", "Name is required"));
        }
        self.repo.create(input).await
    }

    async fn update(&self, id: i32, input: CategoryInput) -> ApiResult<CategoryDto> {
        if input.name.trim().is_empty() {
            return Err(ApiError::field_error("name", "Name is required"));
        }
        self.repo.update(id, input).await
    }

    async fn delete(&self, id: i32) -> ApiResult<()> {
        // Business rule: cannot delete if products reference it
        // (DB RESTRICT will enforce, but we give a friendly error)
        self.repo.delete(id).await
    }
}
