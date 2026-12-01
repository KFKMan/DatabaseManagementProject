use super::*;

pub struct DefaultOrderService {
    repo: Arc<dyn OrderRepository>,
}

impl DefaultOrderService {
    pub fn new(repo: Arc<dyn OrderRepository>) -> Self {
        Self { repo }
    }

    /// Runs one fallible operation per id and aggregates the outcome into a
    /// `BulkResult`. Keeps `bulk_update_status` and `bulk_delete` from
    /// duplicating the same succeed/fail/error bookkeeping.
    async fn bulk_run<F, Fut, T>(&self, ids: Vec<i32>, mut op: F) -> ApiResult<BulkResult>
    where
        F: FnMut(i32) -> Fut,
        Fut: std::future::Future<Output = ApiResult<T>> + Send,
    {
        let mut succeeded = 0;
        let mut failed = 0;
        let mut errors = Vec::new();

        for id in ids {
            match op(id).await {
                Ok(_) => succeeded += 1,
                Err(e) => {
                    failed += 1;
                    errors.push(format!("Order #{id}: {e}"));
                }
            }
        }

        Ok(BulkResult {
            succeeded,
            failed,
            errors,
        })
    }
}

#[async_trait::async_trait]
impl OrderService for DefaultOrderService {
    async fn list(&self, query: OrderQuery) -> ApiResult<Page<OrderDto>> {
        self.repo.list(&query).await
    }

    async fn get_detail(&self, id: i32) -> ApiResult<OrderDetailDto> {
        self.repo.get_detail(id).await
    }

    /// The repository validates and writes the order in one transaction
    /// (empty lines, line cap, quantities, stock); repeating those checks here
    /// only gave them a second place to drift out of sync.
    async fn create(&self, input: OrderInput) -> ApiResult<OrderDetailDto> {
        self.repo.create(input).await
    }

    async fn update_status(&self, id: i32, status: OrderStatus) -> ApiResult<OrderDetailDto> {
        self.repo.update_status(id, status).await
    }

    async fn delete(&self, id: i32) -> ApiResult<()> {
        self.repo.delete(id).await
    }

    async fn bulk_update_status(
        &self,
        ids: Vec<i32>,
        status: OrderStatus,
    ) -> ApiResult<BulkResult> {
        self.bulk_run(ids, |id| self.repo.update_status(id, status))
            .await
    }

    async fn bulk_delete(&self, ids: Vec<i32>) -> ApiResult<BulkResult> {
        self.bulk_run(ids, |id| self.repo.delete(id)).await
    }

    async fn get_create_data(&self) -> ApiResult<OrderCreateData> {
        let customers = self
            .repo
            .list_customers_for_order(limits::PICKER_ITEMS)
            .await?;
        let products = self
            .repo
            .list_products_for_picker(limits::PICKER_ITEMS)
            .await?;
        Ok(OrderCreateData {
            customers,
            products,
        })
    }
}
