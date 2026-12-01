//! Named constants for values that used to be inline literals.
//!
//! The API's numbers, environment variable names, sort keys, media types and
//! user-facing sentences are all part of a contract: the front-end, the tests,
//! the OpenAPI document and the docs quote them. Keeping them here means a
//! change is made once and every reference follows, instead of a string in a
//! test silently disagreeing with the string the server actually sends.

/// Environment variables read by the binary and the database bootstrap.
pub mod env {
    pub const HOST: &str = "HOST";
    pub const PORT: &str = "PORT";
    pub const DATABASE_URL: &str = "DATABASE_URL";
    pub const DB_AUTO_MIGRATE: &str = "DB_AUTO_MIGRATE";
    pub const LOG_FILE: &str = "LOG_FILE";
    pub const CORS_ORIGINS: &str = "CORS_ORIGINS";
    pub const RUST_LOG: &str = "RUST_LOG";
}

/// Process-level defaults.
pub mod server {
    /// A downloaded executable is a local application, so it listens on the
    /// loopback interface unless `HOST` says otherwise.
    pub const DEFAULT_HOST: [u8; 4] = [127, 0, 0, 1];
    pub const DEFAULT_PORT: u16 = 8080;
    pub const DEFAULT_LOG_FILTER: &str = "info,tower_http=info";
}

/// Database bootstrap defaults.
pub mod db {
    pub const DEFAULT_NAME: &str = "dbm_store";
    pub const MAINTENANCE_DATABASE: &str = "postgres";
    pub const SQLITE_SCHEME: &str = "sqlite:";
    pub const SQLITE_FILE_SCHEME: &str = "sqlite://";
    pub const SQLITE_READ_ONLY_MARKER: &str = "mode=ro";
    /// SQLite allows many readers but one writer; a single connection avoids
    /// `database is locked` surprises in the desktop deployment.
    pub const SQLITE_MAX_CONNECTIONS: u32 = 1;
    pub const POSTGRES_MAX_CONNECTIONS: u32 = 10;
    pub const POSTGRES_MIN_CONNECTIONS: u32 = 2;
    pub const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(8);
    pub const IDLE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(300);
}

/// Row limits for pickers, dashboard widgets and reports.
pub mod limits {
    /// Reference data shown in a picker (customers, products, filters).
    pub const PICKER_ITEMS: i64 = 100;
    /// Rows listed by the dashboard's low-stock widget.
    pub const DASHBOARD_LOW_STOCK: u64 = 5;
    /// Orders listed by the dashboard's "recent orders" widget.
    pub const DASHBOARD_RECENT_ORDERS: u64 = 5;
    /// Rows returned by `/api/reports/top-customers`.
    pub const TOP_CUSTOMERS: i64 = 10;
    /// Upper bound for one report search; the CSV export shares it.
    pub const REPORT_SEARCH_ROWS: u64 = 1000;
}

/// Sort keys accepted by the list endpoints.
///
/// Each `ALL` slice is what the repositories accept and what the tests walk,
/// so a new key cannot be added to the match arms without appearing there.
pub mod sort {
    pub mod product {
        pub const NAME: &str = "name";
        pub const NAME_DESC: &str = "name_desc";
        pub const PRICE_ASC: &str = "price_asc";
        pub const PRICE_DESC: &str = "price_desc";
        pub const STOCK_ASC: &str = "stock_asc";
        pub const STOCK_DESC: &str = "stock_desc";
        pub const DEFAULT: &str = NAME;
        pub const ALL: &[&str] = &[
            NAME, NAME_DESC, PRICE_ASC, PRICE_DESC, STOCK_ASC, STOCK_DESC,
        ];
    }

    pub mod category {
        pub const NAME: &str = "name";
        pub const NAME_DESC: &str = "name_desc";
        pub const PRODUCTS_ASC: &str = "products_asc";
        pub const PRODUCTS_DESC: &str = "products_desc";
        pub const DEFAULT: &str = NAME;
        pub const ALL: &[&str] = &[NAME, NAME_DESC, PRODUCTS_ASC, PRODUCTS_DESC];
    }

    pub mod supplier {
        pub const NAME: &str = "name";
        pub const NAME_DESC: &str = "name_desc";
        pub const PRODUCTS_ASC: &str = "products_asc";
        pub const PRODUCTS_DESC: &str = "products_desc";
        pub const DEFAULT: &str = NAME;
        pub const ALL: &[&str] = &[NAME, NAME_DESC, PRODUCTS_ASC, PRODUCTS_DESC];
    }

    pub mod customer {
        pub const NAME: &str = "name";
        pub const NAME_DESC: &str = "name_desc";
        pub const EMAIL: &str = "email";
        pub const EMAIL_DESC: &str = "email_desc";
        pub const ORDERS_ASC: &str = "orders_asc";
        pub const ORDERS_DESC: &str = "orders_desc";
        pub const DEFAULT: &str = NAME;
        pub const ALL: &[&str] = &[NAME, NAME_DESC, EMAIL, EMAIL_DESC, ORDERS_ASC, ORDERS_DESC];
    }

    pub mod order {
        pub const NEWEST: &str = "newest";
        pub const OLDEST: &str = "oldest";
        pub const TOTAL_ASC: &str = "total_asc";
        pub const TOTAL_DESC: &str = "total_desc";
        pub const CUSTOMER: &str = "customer";
        pub const CUSTOMER_DESC: &str = "customer_desc";
        pub const DEFAULT: &str = NEWEST;
        pub const ALL: &[&str] = &[
            NEWEST,
            OLDEST,
            TOTAL_ASC,
            TOTAL_DESC,
            CUSTOMER,
            CUSTOMER_DESC,
        ];
    }
}

/// RFC 9457 problem type slugs appended to [`crate::error::PROBLEMS_BASE`].
pub mod problem {
    pub const NOT_FOUND: &str = "not-found";
    pub const VALIDATION: &str = "validation";
    pub const CONFLICT: &str = "conflict";
    pub const CONSTRAINT_VIOLATION: &str = "constraint-violation";
    pub const UNSUPPORTED_MEDIA_TYPE: &str = "unsupported-media-type";
    pub const PAYLOAD_TOO_LARGE: &str = "payload-too-large";
    pub const METHOD_NOT_ALLOWED: &str = "method-not-allowed";
    pub const INTERNAL: &str = "internal";
}

/// Media types and static header values.
pub mod media {
    pub const PROBLEM_JSON: &str = "application/problem+json";
    pub const JSON: &str = "application/json";
    pub const CSV: &str = "text/csv; charset=utf-8";
    pub const CSV_DISPOSITION: &str = "attachment; filename=\"techmart-orders.csv\"";
    pub const JAVASCRIPT: &str = "application/javascript; charset=utf-8";
    pub const HTML: &str = "text/html; charset=utf-8";
}

/// `Cache-Control` policies used by the embedded UI and documentation bundles.
pub mod cache {
    /// Vite hashes immutable asset names, so they never change under a URL.
    pub const IMMUTABLE: &str = "public, max-age=31536000, immutable";
    /// The SPA shell must always point at the current hashed asset names.
    pub const NO_CACHE: &str = "no-cache";
    pub const ONE_HOUR: &str = "public, max-age=3600";
}

/// User-facing API sentences that are not validation rules.
pub mod messages {
    pub const PRODUCT_DELETED: &str = "Product deleted";
    pub const CATEGORY_DELETED: &str = "Category deleted";
    pub const SUPPLIER_DELETED: &str = "Supplier deleted";
    pub const CUSTOMER_DELETED: &str =
        "Customer deleted — orders and order items removed in parallel (CASCADE)";
    pub const ORDER_DELETED: &str = "Order deleted — lines removed (CASCADE) and stock returned";
    pub const HEALTHY: &str = "TechMart API is healthy";
    pub const DATABASE_REACHABLE: &str = "Database reachable";
    pub const API_NOT_FOUND: &str = "No API endpoint matches this path";
    pub const BAD_METHOD: &str = "This endpoint does not support the requested HTTP method";
    pub const INTERNAL_SERVER_ERROR: &str = "Internal server error";
    pub const ERROR_BODY_UNREADABLE: &str = "The error body could not be read";

    // Reference checks made by the repositories.
    pub const CATEGORY_MISSING: &str = "Category does not exist";
    pub const SUPPLIER_MISSING: &str = "Supplier does not exist";
    pub const CURRENCY_UNKNOWN: &str = "Unknown currency code";
    pub const PRODUCT_IN_USE: &str = "Product cannot be deleted: it appears on existing orders";
    pub const BASE_CURRENCY_MISSING: &str = "No base currency configured";

    // Order checkout and status transitions.
    pub const ORDER_EMPTY: &str = "An order needs at least one item";
    pub const CUSTOMER_MISSING: &str = "Customer does not exist";
    pub const PRODUCT_MISSING: &str = "A product in this order does not exist";
    pub const PRODUCT_GONE: &str = "A product in this order no longer exists";
    pub const MIXED_CURRENCY: &str = "All products in one order must use the same currency";
    pub const ORDER_TOTAL_TOO_LARGE: &str = "Order total is too large";
    pub const NO_ORDER_LINES: &str = "No order lines";
    pub const QUANTITY_OVERFLOW: &str = "Quantity too large for this order";

    /// `"An order can hold at most {max} items"`.
    pub fn order_line_cap(max: usize) -> String {
        format!("An order can hold at most {max} items")
    }

    /// Detail of a failed checkout because a product has too few units left.
    pub fn insufficient_stock(product: &str, requested: i32, available: i32) -> String {
        format!("Insufficient stock for '{product}': requested {requested}, available {available}")
    }

    /// Detail of a refused reopen because the units were sold meanwhile.
    pub fn reopen_insufficient_stock(product: &str, needed: i32, available: i32) -> String {
        format!(
            "Cannot reopen the order: '{product}' needs {needed} units, {available} left in stock"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::messages;

    /// These sentences are returned to the user and quoted by the report, so
    /// test the exact wording instead of only checking that a message exists.
    #[test]
    fn checkout_messages_name_the_limit_and_the_two_stock_directions() {
        assert_eq!(
            messages::order_line_cap(1000),
            "An order can hold at most 1000 items"
        );
        assert_eq!(
            messages::insufficient_stock("Milk 1L", 3, 1),
            "Insufficient stock for 'Milk 1L': requested 3, available 1"
        );
        assert_eq!(
            messages::reopen_insufficient_stock("Milk 1L", 3, 1),
            "Cannot reopen the order: 'Milk 1L' needs 3 units, 1 left in stock"
        );
    }
}
