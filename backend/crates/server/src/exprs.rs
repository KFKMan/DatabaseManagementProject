//! ============================================================================
//! Typed query expressions — the "LINQ layer".
//! ----------------------------------------------------------------------------
//! Everything the reports and joins need is expressed with SeaORM's
//! expression system (which is built on sea-query). These tiny helpers give
//! the `from_expr` attributes in `dto.rs` short, readable names and keep the
//! code 100 % database-agnostic: no SQL string is ever written by hand, the
//! same query builders work on PostgreSQL, MySQL, MariaDB and SQLite.
//! ============================================================================

use sea_orm::sea_query::{Alias, CaseStatement, ExprTrait, Func, IntoColumnRef, SimpleExpr};

/// A plain column reference, usable in any expression.
pub fn col<E: IntoColumnRef>(column: E) -> SimpleExpr {
    sea_orm::sea_query::Expr::col(column)
}

/// CAST(expr AS BIGINT) — PostgreSQL returns NUMERIC from `SUM(bigint)`, so
/// every integer aggregate is cast back to an exact 64-bit integer.
/// Money and counts then decode into `i64` instead of a decimal wrapper.
pub fn cast_bigint<V: Into<SimpleExpr>>(value: V) -> SimpleExpr {
    value.into().cast_as(Alias::new("BIGINT"))
}

/// COUNT(column) — the number of joined rows.
pub fn count<E: IntoColumnRef>(column: E) -> SimpleExpr {
    Func::count(col(column)).into()
}

/// SUM(value) — accepts a column reference or any expression.
pub fn sum<V: Into<SimpleExpr>>(value: V) -> SimpleExpr {
    Func::sum(value).into()
}

/// A * B — used for the computed `line_total` column.
pub fn product(a: SimpleExpr, b: SimpleExpr) -> SimpleExpr {
    a.mul(b)
}

/// COALESCE(a, b) — replaces SQL NULL with a default value.
pub fn coalesce(value: SimpleExpr, fallback: impl Into<SimpleExpr>) -> SimpleExpr {
    Func::coalesce([value, fallback.into()]).into()
}

/// SUM(column) over a CASE expression: adds up `column` for every joined row
/// whose `exclude` column is NOT equal to `not_status`. Used for "revenue
/// without cancelled orders" aggregates.
///
/// The comparison must be `<>` (`ne`), not `IS NOT`: PostgreSQL only accepts
/// `IS NOT` for NULL/TRUE/FALSE/DISTINCT FROM, so `status IS NOT $1` is a
/// syntax error. The CASE keeps the SUM over an integer column, so the cast to
/// BIGINT later is exact.
pub fn sum_where_not<E: IntoColumnRef, S: Into<SimpleExpr>>(
    value_column: E,
    exclude_column: E,
    not_status: S,
) -> SimpleExpr {
    let case: CaseStatement = sea_orm::sea_query::Expr::case(
        col(exclude_column).ne(not_status.into()),
        col(value_column),
    )
    .finally(0);
    // CASE ... END is itself a SimpleExpr; wrap it in SUM().
    Func::sum(SimpleExpr::Case(Box::new(case))).into()
}

/// Case-insensitive, diacritic-tolerant "contains" search.
///
/// The haystack is folded with `translate(LOWER(col), 'şğüöçı', 'sguoci')`
/// and the needle is folded the same way in `util::like_pattern`, so a user
/// typing "ayse" still finds "Ayşe" and vice versa — no accent-aware
/// collation required. `translate()` is a standard built-in on PostgreSQL
/// (and MySQL/MariaDB); it is called through the query builder's function
/// mechanism, so there is still no SQL string in the codebase.
pub fn ci_contains<E: IntoColumnRef>(column: E, needle: &str) -> SimpleExpr {
    let pattern = crate::util::like_pattern(needle);
    let lowered: SimpleExpr = Func::lower(col(column)).into();
    let folded = Func::cust(Alias::new("translate"))
        .arg(lowered)
        .arg(sea_orm::sea_query::Expr::val(
            crate::util::FOLD_FROM.to_string(),
        ))
        .arg(sea_orm::sea_query::Expr::val(
            crate::util::FOLD_TO.to_string(),
        ));
    SimpleExpr::from(folded).like(pattern)
}
