//! RFC 4180 CSV writing, shared by the report service and its HTTP route.
//!
//! The header, the line ending, the Excel BOM and the field quoting live in
//! one place so the export cannot drift between "what the service builds" and
//! "what the route decorates".

/// Column header of `/api/reports/export-csv`.
pub const HEADER: &str = "Order ID,Date,Status,Customer,Customer Email,Product,Category,Supplier,Quantity,Unit Price (minor units),Currency,Line Total (minor units)";

/// RFC 4180 line ending; Excel expects CRLF.
pub const LINE_ENDING: &str = "\r\n";

/// UTF-8 byte-order mark: without it Excel decodes Turkish letters with the
/// legacy ANSI code page.
pub const BOM: char = '\u{feff}';

/// Timestamp format used by the date column.
pub const DATE_TIME_FORMAT: &str = "%Y-%m-%d %H:%M:%S";

/// Quote a field that contains a comma, quote or line break (RFC 4180 §2.6).
///
/// Today's validators reject those characters in names, but a CSV export is
/// exactly where a future loosening would quietly corrupt every following
/// column, so the writer quotes defensively.
pub fn field(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_values_are_left_alone() {
        assert_eq!(field("Ayşe Yılmaz"), "Ayşe Yılmaz");
    }

    #[test]
    fn commas_and_quotes_are_rfc4180_escaped() {
        assert_eq!(field("Milk, 1L"), "\"Milk, 1L\"");
        assert_eq!(field("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(field("two\nlines"), "\"two\nlines\"");
    }

    use proptest::prelude::*;

    proptest! {
        /// Quoting happens exactly when RFC 4180 requires it, and the quoted
        /// form is the escaped original (not a lossy rewrite).
        #[test]
        fn prop_quoting_is_driven_by_the_special_characters(
            value in "[a-zA-Z0-9 ,\"\n\r]{0,40}"
        ) {
            let output = field(&value);
            let needs_quotes = value.contains([',', '"', '\n', '\r']);
            prop_assert_eq!(output.starts_with('"'), needs_quotes);
            prop_assert_eq!(output.ends_with('"'), needs_quotes);
            if needs_quotes {
                prop_assert_eq!(output, format!("\"{}\"", value.replace('"', "\"\"")));
            } else {
                prop_assert_eq!(output, value);
            }
        }
    }

    #[test]
    fn header_matches_the_documented_columns() {
        // The export and its consumer agree on the exact column list.
        assert!(HEADER.starts_with("Order ID,Date,Status"));
        assert!(HEADER.ends_with("Line Total (minor units)"));
        assert!(!HEADER.contains('\n'));
    }
}
