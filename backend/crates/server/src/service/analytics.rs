use super::*;

pub struct DefaultAnalyticsService {
    repo: Arc<dyn AnalyticsRepository>,
}

impl DefaultAnalyticsService {
    pub fn new(repo: Arc<dyn AnalyticsRepository>) -> Self {
        Self { repo }
    }
}

#[async_trait::async_trait]
impl AnalyticsService for DefaultAnalyticsService {
    async fn get_dashboard(&self) -> ApiResult<DashboardDto> {
        self.repo.get_dashboard().await
    }

    async fn sales_by_category(&self) -> ApiResult<Vec<CategorySalesDto>> {
        self.repo.sales_by_category().await
    }

    async fn top_customers(&self, limit: i64) -> ApiResult<Vec<TopCustomerDto>> {
        self.repo.top_customers(limit).await
    }

    async fn order_search(&self, query: OrderSearchQuery) -> ApiResult<Vec<OrderSearchRowDto>> {
        self.repo.order_search(&query).await
    }

    async fn export_sales_csv(&self, query: OrderSearchQuery) -> ApiResult<String> {
        let rows = self.repo.order_search(&query).await?;
        let mut csv = String::new();
        // The API returns integer minor units everywhere, so the CSV header
        // says so explicitly instead of implying a formatted decimal amount.
        // CRLF is the line ending RFC 4180 specifies and what Excel expects.
        csv.push_str("Order ID,Date,Status,Customer,Customer Email,Product,Category,Supplier,Quantity,Unit Price (minor units),Currency,Line Total (minor units)\r\n");
        for row in rows {
            let fields = [
                row.order_id.to_string(),
                row.order_date.format("%Y-%m-%d %H:%M:%S").to_string(),
                row.status.to_string(),
                format!("{} {}", row.customer_first_name, row.customer_last_name),
                row.customer_email,
                row.product_name,
                row.product_category,
                row.product_supplier,
                row.quantity.to_string(),
                row.unit_price_minor.to_string(),
                row.currency,
                row.line_total_minor.to_string(),
            ];
            csv.push_str(&fields.map(|field| csv_field(&field)).join(","));
            csv.push_str("\r\n");
        }
        Ok(csv)
    }
}
