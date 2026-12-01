//! ============================================================================
//! Service Layer — Business Logic
//! ----------------------------------------------------------------------------
//! Services orchestrate repositories, enforce business rules, manage
//! transactions, and provide a clean API for route handlers. They contain NO
//! HTTP concerns.
//!
//! The traits (the contract) and the dependency-injection registry live here;
//! each concrete `Default*Service` implementation lives in its own submodule,
//! mirroring the `repository/` layout so neither layer grows into one big file.
//! ============================================================================

// Every service submodule opens with `use super::*;`, so the common imports
// live here once and stay module-private (siblings keep their own imports).
use crate::dto::*;
use crate::error::{ApiError, ApiResult};
use crate::repository::*;
use entity::order::OrderStatus;
use serde::Serialize;
use std::sync::Arc;
use utoipa::ToSchema;

mod analytics;
mod category;
mod currency;
mod customer;
mod order;
mod product;
mod supplier;

pub use analytics::DefaultAnalyticsService;
pub use category::DefaultCategoryService;
pub use currency::DefaultCurrencyService;
pub use customer::DefaultCustomerService;
pub use order::DefaultOrderService;
pub use product::DefaultProductService;
pub use supplier::DefaultSupplierService;

// ============================================================================
// Service Traits (for testability)
// ============================================================================

#[async_trait::async_trait]
pub trait ProductService: Send + Sync {
    async fn list(&self, query: ProductQuery) -> ApiResult<Page<ProductDto>>;
    async fn get(&self, id: i32) -> ApiResult<ProductDto>;
    async fn create(&self, input: ProductInput) -> ApiResult<ProductDto>;
    async fn update(&self, id: i32, patch: ProductPatch) -> ApiResult<ProductDto>;
    async fn delete(&self, id: i32) -> ApiResult<()>;
    async fn get_filter_options(&self) -> ApiResult<FilterOptions>;
}

#[async_trait::async_trait]
pub trait CategoryService: Send + Sync {
    async fn list(&self, query: CategoryQuery) -> ApiResult<Page<CategoryDto>>;
    async fn get(&self, id: i32) -> ApiResult<CategoryDto>;
    async fn create(&self, input: CategoryInput) -> ApiResult<CategoryDto>;
    async fn update(&self, id: i32, input: CategoryInput) -> ApiResult<CategoryDto>;
    async fn delete(&self, id: i32) -> ApiResult<()>;
}

#[async_trait::async_trait]
pub trait SupplierService: Send + Sync {
    async fn list(&self, query: SupplierQuery) -> ApiResult<Page<SupplierDto>>;
    async fn get(&self, id: i32) -> ApiResult<SupplierDto>;
    async fn create(&self, input: SupplierInput) -> ApiResult<SupplierDto>;
    async fn update(&self, id: i32, input: SupplierInput) -> ApiResult<SupplierDto>;
    async fn delete(&self, id: i32) -> ApiResult<()>;
}

#[async_trait::async_trait]
pub trait CustomerService: Send + Sync {
    async fn list(&self, query: CustomerQuery) -> ApiResult<Page<CustomerDto>>;
    async fn get(&self, id: i32) -> ApiResult<CustomerDto>;
    async fn create(&self, input: CustomerInput) -> ApiResult<CustomerDto>;
    async fn update(&self, id: i32, patch: CustomerPatch) -> ApiResult<CustomerDto>;
    async fn delete(&self, id: i32) -> ApiResult<()>;
    async fn list_for_order(&self) -> ApiResult<Vec<CustomerDto>>;
}

#[async_trait::async_trait]
pub trait OrderService: Send + Sync {
    async fn list(&self, query: OrderQuery) -> ApiResult<Page<OrderDto>>;
    async fn get_detail(&self, id: i32) -> ApiResult<OrderDetailDto>;
    async fn create(&self, input: OrderInput) -> ApiResult<OrderDetailDto>;
    async fn update_status(&self, id: i32, status: OrderStatus) -> ApiResult<OrderDetailDto>;
    async fn delete(&self, id: i32) -> ApiResult<()>;
    async fn bulk_update_status(&self, ids: Vec<i32>, status: OrderStatus)
        -> ApiResult<BulkResult>;
    async fn bulk_delete(&self, ids: Vec<i32>) -> ApiResult<BulkResult>;
    async fn get_create_data(&self) -> ApiResult<OrderCreateData>;
}

#[async_trait::async_trait]
pub trait AnalyticsService: Send + Sync {
    async fn get_dashboard(&self) -> ApiResult<DashboardDto>;
    async fn sales_by_category(&self) -> ApiResult<Vec<CategorySalesDto>>;
    async fn top_customers(&self, limit: i64) -> ApiResult<Vec<TopCustomerDto>>;
    async fn order_search(&self, query: OrderSearchQuery) -> ApiResult<Vec<OrderSearchRowDto>>;
    async fn export_sales_csv(&self, query: OrderSearchQuery) -> ApiResult<String>;
}

#[async_trait::async_trait]
pub trait CurrencyService: Send + Sync {
    async fn list(&self) -> ApiResult<Vec<CurrencyDto>>;
    async fn get_base(&self) -> ApiResult<CurrencyDto>;
}

// ============================================================================
// Additional DTOs for services
// ============================================================================

#[derive(Debug, Serialize, ToSchema)]
pub struct FilterOptions {
    pub categories: Vec<CategoryDto>,
    pub suppliers: Vec<SupplierDto>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BulkResult {
    pub succeeded: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OrderCreateData {
    pub customers: Vec<CustomerDto>,
    pub products: Vec<ProductDto>,
}

/// Quote a CSV field that contains a comma, quote or line break (RFC 4180).
///
/// Today's validators reject those characters in names, but a CSV export is
/// exactly where a future loosening would quietly corrupt every following
/// column, so the writer quotes defensively.
fn csv_field(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

#[cfg(test)]
mod csv_tests {
    use super::csv_field;

    #[test]
    fn plain_values_are_left_alone() {
        assert_eq!(csv_field("Ayşe Yılmaz"), "Ayşe Yılmaz");
    }

    #[test]
    fn commas_and_quotes_are_rfc4180_escaped() {
        assert_eq!(csv_field("Milk, 1L"), "\"Milk, 1L\"");
        assert_eq!(csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(csv_field("two\nlines"), "\"two\nlines\"");
    }
}

// ============================================================================
// Service Registry (Dependency Injection Container)
// ============================================================================

/// Holds all services for easy injection into route handlers.
#[derive(Clone)]
pub struct Services {
    pub products: Arc<dyn ProductService>,
    pub categories: Arc<dyn CategoryService>,
    pub suppliers: Arc<dyn SupplierService>,
    pub customers: Arc<dyn CustomerService>,
    pub orders: Arc<dyn OrderService>,
    pub analytics: Arc<dyn AnalyticsService>,
    pub currencies: Arc<dyn CurrencyService>,
}

impl Services {
    /// Create all services with SeaORM repositories.
    pub fn new(db: sea_orm::DatabaseConnection) -> Self {
        let product_repo: Arc<dyn ProductRepository> =
            Arc::new(crate::repository::SeaOrmProductRepository::new(db.clone()));
        let category_repo: Arc<dyn CategoryRepository> =
            Arc::new(crate::repository::SeaOrmCategoryRepository::new(db.clone()));
        let supplier_repo: Arc<dyn SupplierRepository> =
            Arc::new(crate::repository::SeaOrmSupplierRepository::new(db.clone()));
        let customer_repo: Arc<dyn CustomerRepository> =
            Arc::new(crate::repository::SeaOrmCustomerRepository::new(db.clone()));
        let order_repo: Arc<dyn OrderRepository> =
            Arc::new(crate::repository::SeaOrmOrderRepository::new(db.clone()));
        let analytics_repo: Arc<dyn AnalyticsRepository> = Arc::new(
            crate::repository::SeaOrmAnalyticsRepository::new(db.clone()),
        );
        let currency_repo: Arc<dyn CurrencyRepository> =
            Arc::new(crate::repository::SeaOrmCurrencyRepository::new(db.clone()));

        let analytics = Arc::new(DefaultAnalyticsService::new(analytics_repo.clone()));

        Self {
            products: Arc::new(DefaultProductService::new(product_repo)),
            categories: Arc::new(DefaultCategoryService::new(category_repo)),
            suppliers: Arc::new(DefaultSupplierService::new(supplier_repo)),
            customers: Arc::new(DefaultCustomerService::new(customer_repo)),
            orders: Arc::new(DefaultOrderService::new(order_repo)),
            analytics,
            currencies: Arc::new(DefaultCurrencyService::new(currency_repo)),
        }
    }
}

// ============================================================================
// Extension trait for easy access in extractors
// ============================================================================

impl crate::state::AppState {
    /// Get the services from the app state.
    pub fn services(&self) -> &Services {
        &self.services
    }
}
