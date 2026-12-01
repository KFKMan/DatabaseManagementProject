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

    async fn create(&self, input: ProductInput) -> ApiResult<ProductDto> {
        // Business rule: price must be positive
        if input.price_minor <= 0 {
            return Err(ApiError::field_error(
                "price_minor",
                "Price must be positive",
            ));
        }
        // Business rule: stock cannot be negative
        if input.stock < 0 {
            return Err(ApiError::field_error("stock", "Stock cannot be negative"));
        }
        self.repo.create(input).await
    }

    async fn update(&self, id: i32, patch: ProductPatch) -> ApiResult<ProductDto> {
        // Business rule: if price is being updated, it must be positive
        if let Some(price) = patch.price_minor {
            if price <= 0 {
                return Err(ApiError::field_error(
                    "price_minor",
                    "Price must be positive",
                ));
            }
        }
        // Business rule: stock cannot be negative
        if let Some(stock) = patch.stock {
            if stock < 0 {
                return Err(ApiError::field_error("stock", "Stock cannot be negative"));
            }
        }
        self.repo.update(id, patch).await
    }

    async fn delete(&self, id: i32) -> ApiResult<()> {
        // The repository refuses this with a 409 while order lines reference
        // the product, and the RESTRICT foreign key is the database backstop.
        self.repo.delete(id).await
    }

    async fn get_filter_options(&self) -> ApiResult<FilterOptions> {
        let categories = self.repo.list_categories(100).await?;
        let suppliers = self.repo.list_suppliers(100).await?;
        Ok(FilterOptions {
            categories,
            suppliers,
        })
    }
}
