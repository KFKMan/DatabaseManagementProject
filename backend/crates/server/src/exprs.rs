//! ============================================================================
//! Typed query expressions — the "LINQ layer".
//! ----------------------------------------------------------------------------
//! Everything the reports and joins need is expressed with SeaORM's
//! expression system (which is built on sea-query). These tiny helpers give
//! the `from_expr` attributes in `dto.rs` short, readable names and keep the
//! code 100 % database-agnostic: no SQL string is ever written by hand, the
//! same query builders work on PostgreSQL, MySQL, MariaDB and SQLite.
//! ============================================================================

use sea_orm::sea_query::{
    Alias, CaseStatement, ExprTrait, Func, IntoColumnRef, LikeExpr, SimpleExpr,
};

/// SQL type every integer aggregate is cast back to.
const BIGINT: &str = "BIGINT";

/// A plain column reference, usable in any expression.
pub fn col<E: IntoColumnRef>(column: E) -> SimpleExpr {
    sea_orm::sea_query::Expr::col(column)
}

/// CAST(expr AS BIGINT) — PostgreSQL returns NUMERIC from `SUM(bigint)`, so
/// every integer aggregate is cast back to an exact 64-bit integer.
/// Money and counts then decode into `i64` instead of a decimal wrapper.
pub fn cast_bigint<V: Into<SimpleExpr>>(value: V) -> SimpleExpr {
    value.into().cast_as(Alias::new(BIGINT))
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

/// SUM(value) over the joined rows where `exclude` is not `not_status` **and**
/// the currency row is the store's base currency.
///
/// The customer list renders its "spent" figure with the base currency's
/// scale, so adding another currency's minor units would produce a
/// meaningless total. A LEFT JOIN keeps customers without orders at 0.
pub fn sum_where_not_in_base<V: IntoColumnRef, S: Into<SimpleExpr>, B: IntoColumnRef>(
    value_column: V,
    exclude_column: V,
    not_status: S,
    is_base_column: B,
) -> SimpleExpr {
    let when = sea_orm::sea_query::Condition::all()
        .add(col(exclude_column).ne(not_status.into()))
        .add(col(is_base_column).eq(true));
    let case = sea_orm::sea_query::Expr::case(when, col(value_column)).finally(0);
    Func::sum(SimpleExpr::Case(Box::new(case))).into()
}

/// Case-insensitive, diacritic-tolerant "contains" search.
///
/// The haystack and needle are folded to ASCII so "ayse" finds "Ayşe" and
/// vice versa, without an accent-aware collation. The fold is a chain of the
/// portable `REPLACE()` function rather than PostgreSQL's `translate()`:
/// SQLite has no `translate`, and both databases support nested `REPLACE`.
/// Uppercase letters are included because SQLite's `LOWER()` only folds ASCII.
pub fn ci_contains<E: IntoColumnRef>(column: E, needle: &str) -> SimpleExpr {
    let pattern = crate::util::like_pattern(needle);
    let lowered: SimpleExpr = Func::lower(col(column)).into();
    // PostgreSQL treats backslash as the default LIKE escape, SQLite does
    // not. Spell out ESCAPE so a literal `%` or `_` behaves identically on
    // both backends instead of silently becoming a wildcard on SQLite.
    fold_sql(lowered).like(LikeExpr::new(pattern).escape('\\'))
}

/// Wrap `expr` in `REPLACE(REPLACE(...))` for every Turkish letter. The
/// combining dot is removed last: PostgreSQL's `LOWER('İ')` produces
/// `i` + U+0307, while SQLite leaves the capital dotted I untouched.
fn fold_sql(mut expr: SimpleExpr) -> SimpleExpr {
    for (from, to) in [
        ("ş", "s"),
        ("Ş", "s"),
        ("ğ", "g"),
        ("Ğ", "g"),
        ("ü", "u"),
        ("Ü", "u"),
        ("ö", "o"),
        ("Ö", "o"),
        ("ç", "c"),
        ("Ç", "c"),
        ("ı", "i"),
        ("İ", "i"),
        ("\u{0307}", ""),
    ] {
        expr = Func::cust(Alias::new("replace"))
            .arg(expr)
            .arg(sea_orm::sea_query::Expr::val(from))
            .arg(sea_orm::sea_query::Expr::val(to))
            .into();
    }
    expr
}
