//! ============================================================================
//! Field validation — regex-powered, single source of truth per rule.
//! ----------------------------------------------------------------------------
//! Assignment point 3: "when inserting data ... I enter the name as 12345 and
//! press submit, the form does not allow submission". Three layers make that
//! happen:
//!
//!   1. The browser (HTML5 + Zod, in the front-end) stops obviously-wrong
//!      input before it even leaves the page.
//!   2. The REST API re-validates *everything* here — never trust the client.
//!   3. The database holds the same rules as CHECK constraints as a final
//!      line of defence.
//!
//! Every rule is a compiled regex (`std::sync::LazyLock` — compiled once,
//! reused for every request) and every validator returns
//! `Result<_, ApiError>` with the form field name so the UI can highlight
//! exactly which box is wrong.
//!
//! Money and counts are **typed integers** (`i64` / `i32`), so there is no
//! string parsing and no `unwrap()` anywhere: the only thing left to check is
//! the business range.
//! ============================================================================

use std::sync::LazyLock;

use entity::order::OrderStatus;
use regex::Regex;
use sea_orm::ActiveEnum;

use crate::error::ApiError;

// ---------------------------------------------------------------------------
// The rules — one regex per business rule
// ---------------------------------------------------------------------------

/// Names (products, categories, people): must START with a letter (Unicode),
/// then letters/marks, digits, spaces, dots, apostrophes, hyphens, parentheses
/// and slashes. Starting with a letter means "12345" is rejected while real
/// product names such as "Milk 1L" or "USB-C Cable 2m" are accepted.
static NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\p{L}][\p{L}\p{M}0-9 .()'/-]*$").unwrap());

/// Descriptions / addresses: letters (Unicode), digits, and the punctuation
/// a human address or sentence needs. First char cannot be punctuation.
/// The length cap is enforced in `text()` (and by the column itself); keeping
/// the pattern unbounded also keeps the compiled regex small.
static TEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\p{L}\p{M}0-9][\p{L}\p{M}0-9 .,()'/:@#&+-]*$").unwrap());

/// E-mail: the exact pattern the WHATWG HTML5 specification uses for
/// `<input type="email">` — the de-facto industry standard.
/// (Case-insensitive; we lowercase the value before matching.)
static EMAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[a-z0-9.!#$%&'*+/=?^_`{|}~-]+@[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)+$")
        .unwrap()
});

/// Phone charset: optional leading '+', then 7-20 characters of digits,
/// spaces, parentheses and dashes.
static PHONE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\+?[0-9 ()-]{7,20}$").unwrap());

/// Barcode: only digits, 6-32 of them (EAN-8 up to custom long codes).
static BARCODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9]{6,32}$").unwrap());

/// ISO-4217 alphabetic code, e.g. "TRY".
static CURRENCY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Z]{3}$").unwrap());

/// Longest accepted name, in characters (the column is VARCHAR(150)).
pub const NAME_MAX_CHARS: usize = 150;

/// Largest accepted price in minor units: 99 999 999.99 in a 2-decimal
/// currency (the same ceiling the old NUMERIC(10,2) column had, which is
/// 9 999 999 999 minor units — not 9 999 999 900).
pub const PRICE_MINOR_MAX: i64 = 9_999_999_999;

/// Largest accepted stock count.
pub const STOCK_MAX: i32 = 9_999_999;

/// Largest accepted quantity per order line.
pub const QUANTITY_MAX: i32 = 10_000;

/// Bounds for create-order payloads.
pub mod order {
    /// Maximum distinct order lines accepted in one checkout request.
    pub const MAX_LINES: usize = 50;
}

/// Length bounds enforced by the database columns and mirrored by the API.
pub mod text {
    /// Category description column bound.
    pub const DESCRIPTION_MAX_CHARS: usize = 500;
    /// Customer/supplier address column bound.
    pub const ADDRESS_MAX_CHARS: usize = 255;
    /// Customer/supplier/product name column bound.
    pub const ENTITY_NAME_MAX_CHARS: usize = 150;
}

// ---------------------------------------------------------------------------
// The validators — typed input in, trimmed value out, ApiError on failure
// ---------------------------------------------------------------------------

/// Shared failure helper so every validator speaks RFC 9457 with a field.
fn fail(field: &'static str, message: &str) -> ApiError {
    ApiError::field_error(field, message)
}

/// A *name* field (product, category, person, company, ...).
/// The assignment explicitly says typing "12345" into a name field and
/// pressing submit must be refused — the NAME regex does exactly that.
///
/// The length limit is checked **before** the pattern: a 10 000-character
/// value must be reported as "too long", not as "invalid characters", and the
/// regex never has to scan it.
pub fn name(value: &str, field: &'static str) -> Result<String, ApiError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(fail(field, "This field is required"));
    }
    if trimmed.chars().count() > NAME_MAX_CHARS {
        return Err(fail(
            field,
            &format!("Must be at most {NAME_MAX_CHARS} characters"),
        ));
    }
    if trimmed.chars().all(|c| c.is_numeric() || c.is_whitespace()) {
        return Err(fail(field, "A name cannot consist only of digits"));
    }
    if NAME.is_match(trimmed) {
        Ok(trimmed.to_string())
    } else {
        Err(fail(field, "Invalid characters for a name"))
    }
}

/// Free text: descriptions, addresses. The caller passes the column's real
/// cap; the TEXT pattern is the single character rule (no second, hand-written
/// fallback that could drift away from it).
pub fn text(value: &str, field: &'static str, max: usize) -> Result<String, ApiError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(fail(field, "This field is required"));
    }
    if trimmed.chars().count() > max {
        return Err(fail(field, &format!("Must be at most {max} characters")));
    }
    if TEXT.is_match(trimmed) {
        Ok(trimmed.to_string())
    } else {
        Err(fail(field, "Contains invalid characters"))
    }
}

/// E-mail: WHATWG standard pattern, value is normalised to lowercase
/// (e-mail domains are case-insensitive; this also deduplicates nicely).
pub fn email(value: &str, field: &'static str) -> Result<String, ApiError> {
    let trimmed = value.trim().to_lowercase();
    if trimmed.is_empty() {
        return Err(fail(field, "This field is required"));
    }
    if EMAIL.is_match(&trimmed) {
        Ok(trimmed)
    } else {
        Err(fail(field, "Must be a valid e-mail like name@domain.tld"))
    }
}

/// Phone: regex for the charset + shape, plus a minimum digit count
/// (the regex crate has no look-ahead, and a char-count loop is clearer).
pub fn phone(value: &str, field: &'static str) -> Result<String, ApiError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(fail(field, "This field is required"));
    }
    let digits = trimmed.chars().filter(char::is_ascii_digit).count();
    if PHONE.is_match(trimmed) && digits >= 5 {
        Ok(trimmed.to_string())
    } else {
        Err(fail(field, "Must be a phone like +90 555 010 20 30"))
    }
}

/// Barcode: 6-32 digits.
pub fn barcode(value: &str, field: &'static str) -> Result<String, ApiError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(fail(field, "This field is required"));
    }
    if BARCODE.is_match(trimmed) {
        Ok(trimmed.to_string())
    } else {
        Err(fail(field, "Barcode must be 6-32 digits"))
    }
}

/// Money: an integer count of minor units (kuruş). No parsing, no rounding,
/// no float — only the business range is left to check.
pub fn price_minor(amount: i64, field: &'static str) -> Result<i64, ApiError> {
    if amount <= 0 {
        return Err(fail(field, "Must be greater than 0"));
    }
    if amount > PRICE_MINOR_MAX {
        return Err(fail(field, "Too large (maximum price exceeded)"));
    }
    Ok(amount)
}

/// ISO-4217 code, normalised to uppercase. Existence in the `currencies`
/// table is checked by the route (it needs the database).
pub fn currency(value: &str, field: &'static str) -> Result<String, ApiError> {
    let trimmed = value.trim().to_uppercase();
    if trimmed.is_empty() {
        return Err(fail(field, "This field is required"));
    }
    if CURRENCY.is_match(&trimmed) {
        Ok(trimmed)
    } else {
        Err(fail(field, "Must be a 3-letter ISO currency code like TRY"))
    }
}

/// Stock count: 0..=9 999 999.
pub fn stock(value: i32, field: &'static str) -> Result<i32, ApiError> {
    if value < 0 {
        return Err(fail(field, "Stock cannot be negative"));
    }
    if value > STOCK_MAX {
        return Err(fail(
            field,
            "Must be a whole number (maximum stock exceeded)",
        ));
    }
    Ok(value)
}

/// Parse an order status from request text.
///
/// Statuses arrive as strings (JSON body, `?status=` filter), so every entry
/// point shares this one parser: case and surrounding spaces are ignored and
/// the error lists the accepted values. Before this existed, four copies of
/// the same `try_from_value(...).map_err(...)` block had drifted apart.
pub fn order_status(value: &str) -> Result<OrderStatus, ApiError> {
    let normalised = value.trim().to_uppercase();
    OrderStatus::try_from_value(&normalised).map_err(|_| {
        ApiError::field_error(
            "status",
            "status must be one of: PENDING, PAID, SHIPPED, DELIVERED, CANCELLED",
        )
    })
}

/// Order quantity: 1..=10 000.
pub fn quantity(value: i32, field: &'static str) -> Result<i32, ApiError> {
    if value < 1 {
        return Err(fail(field, "Quantity must be at least 1"));
    }
    if value > QUANTITY_MAX {
        return Err(fail(
            field,
            "Quantity too large (maximum quantity exceeded)",
        ));
    }
    Ok(value)
}

// ---------------------------------------------------------------------------
// Unit tests — no database required.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// Every validator reports the HTML form field it belongs to.
    fn error_field(error: ApiError) -> Option<String> {
        match error {
            ApiError::Validation { field, .. } => field,
            _ => None,
        }
    }

    /// The human-readable detail is part of the API contract, so tests that
    /// care which rule fired assert it rather than only "some error".
    fn error_message(error: ApiError) -> Option<String> {
        match error {
            ApiError::Validation { message, .. } => Some(message),
            _ => None,
        }
    }

    #[test]
    fn order_status_ignores_case_and_padding() {
        assert_eq!(order_status(" paid ").unwrap(), OrderStatus::Paid);
        assert_eq!(order_status("DELIVERED").unwrap(), OrderStatus::Delivered);
        let error = order_status("teleported").unwrap_err();
        assert_eq!(error_field(error).as_deref(), Some("status"));
    }

    #[test]
    fn name_rejects_digits_only() {
        let error = name("12345", "name").unwrap_err();
        assert_eq!(error_field(error).as_deref(), Some("name"));
        let error = name("12345", "name").unwrap_err();
        assert_eq!(
            error_message(error).as_deref(),
            Some("A name cannot consist only of digits")
        );
    }

    #[test]
    fn name_accepts_real_product_names_with_digits() {
        for value in ["Milk 1L", "USB-C Cable 2m", "Cheddar 200g", "Ayşe Yılmaz"] {
            assert!(
                name(value, "name").is_ok(),
                "{value} should be a valid name"
            );
        }
    }

    #[test]
    fn name_trims_surrounding_whitespace() {
        assert_eq!(name("  Milk 1L  ", "name").unwrap(), "Milk 1L");
    }

    #[test]
    fn name_rejects_empty_and_leading_digit() {
        assert!(name("   ", "name").is_err());
        assert!(name("1st Choice", "name").is_err());
    }

    /// Regression: the length limit used to be checked *after* the regex, so
    /// a 151-character name that matched the pattern was accepted.
    #[test]
    fn name_rejects_values_longer_than_the_column() {
        let long = format!("A{}", "b".repeat(NAME_MAX_CHARS));
        let error = name(&long, "name").unwrap_err();
        assert_eq!(error_field(error).as_deref(), Some("name"));
        assert!(name(&"A".repeat(NAME_MAX_CHARS), "name").is_ok());
    }

    #[test]
    fn price_minor_requires_a_positive_amount() {
        assert_eq!(price_minor(2_499, "price").unwrap(), 2_499);
        assert!(price_minor(0, "price").is_err());
        assert!(price_minor(-5, "price").is_err());
        assert!(price_minor(PRICE_MINOR_MAX + 1, "price").is_err());
        assert!(price_minor(PRICE_MINOR_MAX, "price").is_ok());
    }

    #[test]
    fn currency_is_three_uppercase_letters() {
        assert_eq!(currency(" try ", "currency").unwrap(), "TRY");
        assert!(currency("TL", "currency").is_err());
        assert!(currency("TRYY", "currency").is_err());
        assert!(currency("", "currency").is_err());
    }

    #[test]
    fn barcode_is_six_to_thirty_two_digits() {
        assert!(barcode("8690000000018", "barcode").is_ok());
        assert!(barcode("12345", "barcode").is_err());
        assert!(barcode("86900ABC", "barcode").is_err());
    }

    #[test]
    fn email_is_lowercased_and_validated() {
        assert_eq!(
            email("  Ayse.Yilmaz@Example.COM ", "email").unwrap(),
            "ayse.yilmaz@example.com"
        );
        assert!(email("not-an-email", "email").is_err());
    }

    #[test]
    fn phone_needs_at_least_five_digits() {
        assert!(phone("+90 505 111 22 33", "phone").is_ok());
        assert!(phone("123", "phone").is_err());
        assert!(phone("abc 12345", "phone").is_err());
    }

    #[test]
    fn stock_is_a_non_negative_integer() {
        assert_eq!(stock(0, "stock").unwrap(), 0);
        assert_eq!(stock(120, "stock").unwrap(), 120);
        assert_eq!(stock(STOCK_MAX, "stock").unwrap(), STOCK_MAX);
        assert!(stock(-1, "stock").is_err());
        assert!(stock(STOCK_MAX + 1, "stock").is_err());
    }

    #[test]
    fn order_quantity_is_between_one_and_ten_thousand() {
        assert_eq!(quantity(1, "items").unwrap(), 1);
        assert_eq!(quantity(QUANTITY_MAX, "items").unwrap(), QUANTITY_MAX);
        assert!(quantity(0, "items").is_err());
        assert!(quantity(10_001, "items").is_err());
    }

    #[test]
    fn text_respects_the_column_limit() {
        assert!(text("Kadıköy, İstanbul", "address", 255).is_ok());
        assert!(text(&"a".repeat(255), "address", 255).is_ok());
        assert!(text("", "address", 255).is_err());
        let error = text(&"a".repeat(256), "address", 255).unwrap_err();
        assert_eq!(
            error_message(error).as_deref(),
            Some("Must be at most 255 characters")
        );
        // The regex is the only character rule: emoji are rejected.
        assert!(text("Milk 🥛", "address", 255).is_err());
    }

    // =========================================================================
    // Property-based tests using proptest
    // =========================================================================

    use proptest::prelude::*;

    proptest! {
        #[test]
        fn prop_name_length_never_exceeds_max(s in "[a-zA-Z][a-zA-Z0-9 .()'/-]{0,149}") {
            let result = name(&s, "name");
            if s.chars().count() <= NAME_MAX_CHARS {
                prop_assert!(result.is_ok(), "Name of valid length should pass: {}", s);
            } else {
                prop_assert!(result.is_err(), "Name too long should fail: {}", s);
            }
        }

        #[test]
        fn prop_name_never_starts_with_digit(s in "[0-9][a-zA-Z]*") {
            prop_assert!(name(&s, "name").is_err(), "Name starting with digit should fail: {}", s);
        }

        #[test]
        fn prop_price_minor_positive_range(n in 1i64..=PRICE_MINOR_MAX) {
            prop_assert!(price_minor(n, "price").is_ok(), "Valid price should pass: {}", n);
        }

        #[test]
        fn prop_price_minor_zero_or_negative_fails(n in i64::MIN..=0i64) {
            prop_assert!(price_minor(n, "price").is_err(), "Non-positive price should fail: {}", n);
        }

        #[test]
        fn prop_stock_non_negative_range(n in 0i32..=STOCK_MAX) {
            prop_assert!(stock(n, "stock").is_ok(), "Valid stock should pass: {}", n);
        }

        #[test]
        fn prop_stock_negative_fails(n in i32::MIN..0i32) {
            prop_assert!(stock(n, "stock").is_err(), "Negative stock should fail: {}", n);
        }

        #[test]
        fn prop_quantity_valid_range(n in 1i32..=QUANTITY_MAX) {
            prop_assert!(quantity(n, "items").is_ok(), "Valid quantity should pass: {}", n);
        }

        #[test]
        fn prop_quantity_zero_or_negative_fails(n in i32::MIN..=0i32) {
            prop_assert!(quantity(n, "items").is_err(), "Non-positive quantity should fail: {}", n);
        }

        #[test]
        fn prop_barcode_six_to_thirty_two_digits(s in "[0-9]{6,32}") {
            prop_assert!(barcode(&s, "barcode").is_ok(), "Valid barcode should pass: {}", s);
        }

        #[test]
        fn prop_barcode_too_short_or_long_fails(s in "[0-9]{1,5}|[0-9]{33,50}") {
            prop_assert!(barcode(&s, "barcode").is_err(), "Invalid barcode length should fail: {}", s);
        }

        #[test]
        fn prop_email_valid_format(s in "[a-z]{1,20}@[a-z]{1,10}\\.[a-z]{2,5}") {
            prop_assert!(email(&s, "email").is_ok(), "Valid email should pass: {}", s);
        }

        /// An address needs exactly the shape `local@domain.tld`. The WHATWG
        /// pattern this crate follows accepts short TLDs (`a@b.c`), so the
        /// property only claims what is actually invalid: a missing `@`.
        #[test]
        fn prop_email_without_at_sign_fails(s in "[a-zA-Z0-9._%+-]{1,40}") {
            prop_assert!(email(&s, "email").is_err(), "Email without '@' should fail: {}", s);
        }

        /// The pattern requires at least one dot after the host label.
        #[test]
        fn prop_email_domain_without_dot_fails(s in "[a-zA-Z]{1,20}@[a-zA-Z]{1,20}") {
            prop_assert!(
                email(&s, "email").is_err(),
                "Email whose domain has no dot should fail: {}",
                s
            );
        }
    }
}
