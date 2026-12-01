//! ============================================================================
//! Shared query builders
//! ----------------------------------------------------------------------------
//! A query that several routes need lives here exactly once, so the list, the
//! dashboard widget and the detail page can never drift apart.
//!
//! ## Why this module exists
//!
//! `/api/orders` and `/api/dashboard` both show an order header joined with
//! its customer and its line count. Copying that builder into both routes let
//! the two copies diverge, and a divergent `GROUP BY` is invisible until it
//! reaches PostgreSQL: the column list of `OrderDto` and the grouping keys must
//! stay in lockstep, so there is exactly one place to keep them so.
// ============================================================================

use entity::order::{self, Entity as Order};
use sea_orm::{EntityTrait, JoinType, QuerySelect, RelationTrait, Select};

/// Order header + customer + currency + line count.
///
/// `GROUP BY orders.id` makes every `orders.*` column legal (PostgreSQL infers
/// them from the primary key), but it does **not** extend that inference to
/// joined tables — not even through a chain of foreign keys. So the customer
/// and the currency are grouped by their own keys as well:
///
/// * `customers.id` → all `customers.*` columns in `OrderDto`;
/// * `currencies.code` → `currencies.minor_unit` (the money scale).
///
/// `LEFT JOIN order_items` + `COUNT(order_items.id)` yields the line count in
/// the same round trip, so a page of orders costs one query instead of N + 1.
pub fn order_summary() -> Select<Order> {
    Order::find()
        .join(JoinType::InnerJoin, entity::order::Relation::Customer.def())
        .join(JoinType::InnerJoin, entity::order::Relation::Currency.def())
        .join_rev(
            JoinType::LeftJoin,
            entity::order_item::Relation::Order.def(),
        )
        .group_by(order::Column::Id)
        .group_by(entity::customer::Column::Id)
        .group_by(entity::currency::Column::Code)
}
