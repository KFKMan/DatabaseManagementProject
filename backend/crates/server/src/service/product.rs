use super::*;

pub struct DefaultProductService {
    repo: Arc<dyn ProductRepository>,
}

impl DefaultProductService {
    pub fn new(repo: Arc<dyn ProductRepository>) -> Self {
        Self { repo }
    }
}

#[async_trait::async_trait]
impl ProductService for DefaultProductService {
    async fn list(&self, query: ProductQuery) -> ApiResult<Page<ProductDto>> {
        self.repo.list(&query).await
    }

    async fn get(&self, id: i32) -> ApiResult<ProductDto> {
        self.repo.get(id).await
    }

    /// Range checks live in `validate` (called by the repository) so the API
    /// and the database agree on what "positive price" means.
    async fn create(&self, input: ProductInput) -> ApiResult<ProductDto> {
        self.repo.create(input).await
    }

    async fn update(&self, id: i32, patch: ProductPatch) -> ApiResult<ProductDto> {
        self.repo.update(id, patch).await
    }

    async fn delete(&self, id: i32) -> ApiResult<()> {
        // The repository refuses this with a 409 while order lines reference
        // the product, and the RESTRICT foreign key is the database backstop.
        self.repo.delete(id).await
    }

    async fn get_filter_options(&self) -> ApiResult<FilterOptions> {
        let categories = self.repo.list_categories(limits::PICKER_ITEMS).await?;
        let suppliers = self.repo.list_suppliers(limits::PICKER_ITEMS).await?;
        Ok(FilterOptions {
            categories,
            suppliers,
        })
    }
}
