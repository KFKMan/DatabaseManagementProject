//! ============================================================================
//! Property-based tests for the rules the API must never violate.
//! ----------------------------------------------------------------------------
//! `proptest` generates hundreds of inputs per property, so these tests cover
//! far more than hand-picked examples: they pin down the invariants of the
//! helpers the routes actually call — `util::like_pattern`,
//! `util::page_params` and the boundary checks in `validate`.
//! ============================================================================

use proptest::prelude::*;
use server::util::{like_pattern, page_params, pagination};
use server::validate::{price_minor, quantity, stock, PRICE_MINOR_MAX, QUANTITY_MAX, STOCK_MAX};

/// The part of a LIKE pattern between the surrounding `%` wildcards.
fn pattern_body(pattern: &str) -> &str {
    &pattern[1..pattern.len() - 1]
}

proptest! {
    /// A user's `%`, `_` and `\` must reach PostgreSQL escaped, otherwise a
    /// search for "50%" would quietly match every row.
    #[test]
    fn prop_like_pattern_escapes_user_wildcards(input in "[\\x20-\\x7e]{0,40}") {
        let pattern = like_pattern(&input);
        prop_assert!(pattern.starts_with('%') && pattern.ends_with('%'));

        let mut escaped = false;
        for ch in pattern_body(&pattern).chars() {
            if escaped {
                prop_assert!(
                    matches!(ch, '%' | '_' | '\\'),
                    "only wildcards may be escaped, saw {:?} in {:?}",
                    ch,
                    pattern
                );
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else {
                prop_assert!(
                    !matches!(ch, '%' | '_'),
                    "unescaped wildcard {:?} in {:?}",
                    ch,
                    pattern
                );
            }
        }
        prop_assert!(!escaped, "dangling escape in {:?}", pattern);
    }

    /// The needle is lowercased and trimmed, so `MILK` and `  milk  ` produce
    /// the exact same pattern.
    #[test]
    fn prop_like_pattern_is_case_and_space_insensitive(input in "[A-Za-z0-9 %_\\\\]{0,20}") {
        let pattern = like_pattern(&input);
        prop_assert_eq!(pattern.clone(), like_pattern(&input.to_uppercase()));
        prop_assert_eq!(pattern.clone(), like_pattern(&format!("  {input}  ")));
        prop_assert!(
            pattern_body(&pattern).chars().all(|ch| !ch.is_ascii_uppercase()),
            "pattern {:?} was not lowercased",
            pattern
        );
    }

    /// Pagination never trusts the client: page >= 1, page size stays inside
    /// 1..=MAX_PAGE_SIZE, and the offset is exactly (page - 1) * page size.
    #[test]
    fn prop_page_params_are_clamped(
        page in proptest::option::of(0i64..=1_000_000i64),
        per_page in proptest::option::of(0i64..=10_000i64),
    ) {
        let (page, per_page, offset) = page_params(page, per_page);
        prop_assert!(page >= pagination::DEFAULT_PAGE);
        prop_assert!((1..=pagination::MAX_PAGE_SIZE).contains(&per_page));
        prop_assert_eq!(offset, (page - 1) * per_page);
        prop_assert!(offset >= 0);
    }

    /// Even `i64::MIN`/`i64::MAX` must not panic: the offset saturates and the
    /// page size is clamped instead of overflowing.
    #[test]
    fn prop_page_params_survive_arbitrary_integers(page in any::<i64>(), per_page in any::<i64>()) {
        let (page, per_page, offset) = page_params(Some(page), Some(per_page));
        prop_assert!(page >= pagination::DEFAULT_PAGE);
        prop_assert!((1..=pagination::MAX_PAGE_SIZE).contains(&per_page));
        prop_assert_eq!(
            offset,
            page.saturating_sub(1).saturating_mul(per_page),
            "page={} per_page={}",
            page,
            per_page
        );
        prop_assert!(offset >= 0);
    }

    /// Prices are exact minor units: anything in (0, MAX] is accepted
    /// unchanged, everything else is rejected.
    #[test]
    fn prop_price_minor_accepts_exactly_the_business_range(amount in any::<i64>()) {
        let expected = (1..=PRICE_MINOR_MAX).contains(&amount);
        match price_minor(amount, "price_minor") {
            Ok(value) => {
                prop_assert!(expected, "{} should have been rejected", amount);
                prop_assert_eq!(value, amount);
            }
            Err(_) => prop_assert!(!expected, "{} should have been accepted", amount),
        }
    }

    /// Stock is a count: zero is valid, negative and oversized values are not.
    #[test]
    fn prop_stock_accepts_zero_to_max(amount in any::<i32>()) {
        let expected = (0..=STOCK_MAX).contains(&amount);
        match stock(amount, "stock") {
            Ok(value) => {
                prop_assert!(expected, "{} should have been rejected", amount);
                prop_assert_eq!(value, amount);
            }
            Err(_) => prop_assert!(!expected, "{} should have been accepted", amount),
        }
    }

    /// An order line always needs at least one unit.
    #[test]
    fn prop_quantity_accepts_one_to_max(amount in any::<i32>()) {
        let expected = (1..=QUANTITY_MAX).contains(&amount);
        match quantity(amount, "quantity") {
            Ok(value) => {
                prop_assert!(expected, "{} should have been rejected", amount);
                prop_assert_eq!(value, amount);
            }
            Err(_) => prop_assert!(!expected, "{} should have been accepted", amount),
        }
    }
}
