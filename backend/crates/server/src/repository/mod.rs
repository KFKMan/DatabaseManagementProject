//! ============================================================================
//! Repository Pattern — Data Access Layer
//! ----------------------------------------------------------------------------
//! Traits define the data access contract; implementations use SeaORM.
//! This separates business logic from database concerns, enabling:
//!   - Unit testing with mock repositories
//!   - Swapping implementations (e.g., for read replicas)
//!   - Clear separation of "how to query" vs "what to do with data"
//!
//! ============================================================================

// Every repository submodule opens with `use super::*;`, so the common
// imports live here once. They stay module-private on purpose: a descendant
// module can still name them through `super::*`, while sibling modules
// (service, routes) keep their own imports instead of inheriting ours.
use crate::constants::{limits, messages, sort};
use crate::dto::*;
use crate::error::{ApiError, ApiResult};
use crate::exprs::ci_contains;
use crate::validate::field;
use entity::order::OrderStatus;
use entity::prelude::*;
use entity::{category, customer, order, order_item, product, supplier};
use sea_orm::sea_query::SimpleExpr;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, DatabaseConnection, DatabaseTransaction, EntityTrait,
    ExprTrait, IntoActiveModel, JoinType, NotSet, PrimaryKeyTrait, QueryFilter, QueryOrder,
    QuerySelect, RelationTrait, Set, TransactionTrait,
};

mod analytics;
mod categories;
mod currencies;
mod customers;
mod orders;
mod products;
mod suppliers;
#[cfg(test)]
mod tests;

pub use analytics::SeaOrmAnalyticsRepository;
pub use categories::SeaOrmCategoryRepository;
pub use currencies::SeaOrmCurrencyRepository;
pub use customers::SeaOrmCustomerRepository;
pub use orders::SeaOrmOrderRepository;
pub use products::SeaOrmProductRepository;
pub use suppliers::SeaOrmSupplierRepository;

// ============================================================================
// Shared query pieces
// ============================================================================

/// `SELECT EXISTS` for one primary key, shared by every repository.
///
/// Each `exists` method used to repeat the same `find_by_id(...).one(...)
/// .is_some()` query; one helper keeps the read consistent and lets a future
/// change (a soft-delete flag, a read replica) happen once.
async fn exists_by_pk<E>(
    db: &DatabaseConnection,
    id: <E::PrimaryKey as PrimaryKeyTrait>::ValueType,
) -> ApiResult<bool>
where
    E: EntityTrait,
    E::Model: Sync,
{
    Ok(E::find_by_id(id).one(db).await?.is_some())
}

/// Trim a free-text filter and treat an empty box as "no filter at all".
///
/// Every `?search=` filter uses this, so `?search=%20%20` means the same as
/// no parameter instead of matching nothing.
fn search_term(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|term| !term.is_empty())
}

/// `COUNT(product.id)` over the LEFT JOIN — the aggregate `CategoryDto` and
/// `SupplierDto` read into `product_count`.
///
/// Sorting by this instead of by `id` is what makes "most products first"
/// actually mean it. PostgreSQL accepts an aggregate in `ORDER BY` next to
/// `GROUP BY`.
fn product_count() -> SimpleExpr {
    crate::exprs::count((entity::product::Entity, entity::product::Column::Id))
}

/// `COUNT(order.id)` over the LEFT JOIN — the aggregate `CustomerDto` reads
/// into `order_count`.
fn order_count() -> SimpleExpr {
    crate::exprs::count((entity::order::Entity, entity::order::Column::Id))
}

/// Shared pagination body for the entity repositories whose `list` methods
/// differ only in the filter, count query, sorter and DTO type. Collapses
/// the repeated page_params / count_rows / sorted / limit-offset boilerplate
/// into one place so a future paging change is made once, not four times.
macro_rules! list_page {
    ($repo:expr, $query:expr, $filter:expr, $count_query:expr, $sorted:expr, $dto:ty) => {{
        let (page, per_page, offset) = crate::util::page_params($query.page, $query.per_page);
        let filter = $filter;
        let total =
            crate::util::count_rows($count_query.filter(filter.clone()), &$repo.db).await? as i64;
        let items = $sorted
            .filter(filter)
            .limit(per_page as u64)
            .offset(offset as u64)
            .into_partial_model::<$dto>()
            .all(&$repo.db)
            .await?;
        Ok(Page {
            items,
            total,
            page,
            per_page,
        })
    }};
}

pub(crate) use list_page;

// ============================================================================
// Repository Traits
// ============================================================================

/// Product data access operations.
#[async_trait::async_trait]
pub trait ProductRepository: Send + Sync {
    async fn list(&self, query: &ProductQuery) -> ApiResult<Page<ProductDto>>;
    async fn get(&self, id: i32) -> ApiResult<ProductDto>;
    async fn create(&self, input: ProductInput) -> ApiResult<ProductDto>;
    async fn update(&self, id: i32, patch: ProductPatch) -> ApiResult<ProductDto>;
    async fn delete(&self, id: i32) -> ApiResult<()>;
    async fn exists_category(&self, id: i32) -> ApiResult<bool>;
    async fn exists_supplier(&self, id: i32) -> ApiResult<bool>;
    async fn exists_currency(&self, code: &str) -> ApiResult<bool>;
    async fn list_categories(&self, limit: i64) -> ApiResult<Vec<CategoryDto>>;
    async fn list_suppliers(&self, limit: i64) -> ApiResult<Vec<SupplierDto>>;
}

/// Category data access operations.
#[async_trait::async_trait]
pub trait CategoryRepository: Send + Sync {
    async fn list(&self, query: &CategoryQuery) -> ApiResult<Page<CategoryDto>>;
    async fn get(&self, id: i32) -> ApiResult<CategoryDto>;
    async fn create(&self, input: CategoryInput) -> ApiResult<CategoryDto>;
    async fn update(&self, id: i32, input: CategoryInput) -> ApiResult<CategoryDto>;
    async fn delete(&self, id: i32) -> ApiResult<()>;
    async fn exists(&self, id: i32) -> ApiResult<bool>;
}

/// Supplier data access operations.
#[async_trait::async_trait]
pub trait SupplierRepository: Send + Sync {
    async fn list(&self, query: &SupplierQuery) -> ApiResult<Page<SupplierDto>>;
    async fn get(&self, id: i32) -> ApiResult<SupplierDto>;
    async fn create(&self, input: SupplierInput) -> ApiResult<SupplierDto>;
    async fn update(&self, id: i32, input: SupplierInput) -> ApiResult<SupplierDto>;
    async fn delete(&self, id: i32) -> ApiResult<()>;
    async fn exists(&self, id: i32) -> ApiResult<bool>;
}

/// Customer data access operations.
#[async_trait::async_trait]
pub trait CustomerRepository: Send + Sync {
    async fn list(&self, query: &CustomerQuery) -> ApiResult<Page<CustomerDto>>;
    async fn get(&self, id: i32) -> ApiResult<CustomerDto>;
    async fn create(&self, input: CustomerInput) -> ApiResult<CustomerDto>;
    async fn update(&self, id: i32, patch: CustomerPatch) -> ApiResult<CustomerDto>;
    async fn delete(&self, id: i32) -> ApiResult<()>;
    async fn exists(&self, id: i32) -> ApiResult<bool>;
    async fn list_for_order(&self, limit: i64) -> ApiResult<Vec<CustomerDto>>;
}

/// Order data access operations.
#[async_trait::async_trait]
pub trait OrderRepository: Send + Sync {
    async fn list(&self, query: &OrderQuery) -> ApiResult<Page<OrderDto>>;
    async fn get_detail(&self, id: i32) -> ApiResult<OrderDetailDto>;
    async fn create(&self, input: OrderInput) -> ApiResult<OrderDetailDto>;
    async fn update_status(&self, id: i32, status: OrderStatus) -> ApiResult<OrderDetailDto>;
    async fn delete(&self, id: i32) -> ApiResult<()>;
    async fn exists_customer(&self, id: i32) -> ApiResult<bool>;
    async fn list_products_for_picker(&self, limit: i64) -> ApiResult<Vec<ProductDto>>;
    async fn list_customers_for_order(&self, limit: i64) -> ApiResult<Vec<CustomerDto>>;
}

/// Dashboard/Analytics data access operations.
#[async_trait::async_trait]
pub trait AnalyticsRepository: Send + Sync {
    async fn get_dashboard(&self) -> ApiResult<DashboardDto>;
    async fn sales_by_category(&self) -> ApiResult<Vec<CategorySalesDto>>;
    async fn top_customers(&self, limit: i64) -> ApiResult<Vec<TopCustomerDto>>;
    async fn order_search(&self, query: &OrderSearchQuery) -> ApiResult<Vec<OrderSearchRowDto>>;
}

/// Currency data access operations.
#[async_trait::async_trait]
pub trait CurrencyRepository: Send + Sync {
    async fn list(&self) -> ApiResult<Vec<CurrencyDto>>;
    async fn get(&self, code: &str) -> ApiResult<CurrencyDto>;
    async fn get_base(&self) -> ApiResult<CurrencyDto>;
}

/// Add each line's quantity back to its product's stock.
///
/// Checkout decrements stock, so removing an order must put it back. Three
/// callers need this: deleting an order, deleting a customer whose orders the
/// database cascades away, and cancelling an order. Keeping it in one place
/// means no path can forget the stock.
async fn restore_stock(
    txn: &DatabaseTransaction,
    lines: &[entity::order_item::Model],
) -> ApiResult<()> {
    for line in lines {
        Product::update_many()
            .col_expr(
                product::Column::Stock,
                sea_orm::sea_query::Expr::col(product::Column::Stock).add(line.quantity),
            )
            .filter(product::Column::Id.eq(line.product_id))
            .exec(txn)
            .await?;
    }
    Ok(())
}
