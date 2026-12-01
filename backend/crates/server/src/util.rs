//! Small helpers shared by all route modules.

use sea_orm::{DatabaseConnection, DbErr, EntityTrait, PaginatorTrait, Select};

/// Turkish diacritics folded to their ASCII twins for the search
/// expressions (`exprs::ci_contains`). The combining dot U+0307 is included
/// because PostgreSQL's `lower('İ')` yields "i" + U+0307; `translate` simply
/// deletes it (the `to` string is shorter, so extra `from` chars are
/// dropped). Applied to BOTH sides of the LIKE, both directions match:
/// typing "ayse" finds "Ayşe" and typing "ayşe" finds "Ayse".
pub const FOLD_FROM: &str = "şğüöçı\u{0307}";
pub const FOLD_TO: &str = "sguoci";

/// Fold Turkish diacritics in a search needle to ASCII. Mirrors the SQL
/// side (`translate(LOWER(col), FOLD_FROM, FOLD_TO)`).
fn fold_turkish(ch: char) -> char {
    match ch {
        'ş' | 'Ş' => 's',
        'ğ' | 'Ğ' => 'g',
        'ü' | 'Ü' => 'u',
        'ö' | 'Ö' => 'o',
        'ç' | 'Ç' => 'c',
        'ı' | 'İ' => 'i',
        // The combining dot U+0307 maps to itself and is skipped by the
        // caller's `!= '\u{0307}'` check, exactly like SQL-side `translate`.
        other => other,
    }
}

/// Escape user input for a SQL `LIKE` pattern so `%` and `_` typed by the user
/// are matched literally, not as wildcards. The result is also lowercased
/// because the search expressions use `LOWER(col) LIKE` (portable
/// case-insensitive matching — see `exprs::ci_contains`).
///
/// One pass, one allocation: the buffer starts with room for the surrounding
/// `%` and grows only for escapes, which is measurably cheaper than the
/// lowercase + regex-replace + format chain it replaced (~40 ns vs ~300 ns for
/// a short term).
pub fn like_pattern(user_input: &str) -> String {
    let trimmed = user_input.trim();
    let mut pattern = String::with_capacity(trimmed.len() + 2);
    pattern.push('%');

    if trimmed.is_ascii() {
        // Search terms are ASCII almost every time: lowercasing a byte avoids
        // the Unicode `to_lowercase` machinery and keeps this branch
        // allocation-free beyond the result buffer.
        for byte in trimmed.bytes() {
            let lowered = byte.to_ascii_lowercase();
            if matches!(lowered, b'%' | b'_' | b'\\') {
                pattern.push('\\');
            }
            pattern.push(lowered as char);
        }
    } else {
        for character in trimmed.chars() {
            for lowered in fold_turkish(character).to_lowercase() {
                if matches!(lowered, '%' | '_' | '\\') {
                    pattern.push('\\');
                }
                // Skip the combining dot — it never survives the SQL-side fold.
                if lowered != '\u{0307}' {
                    pattern.push(lowered);
                }
            }
        }
    }

    pattern.push('%');
    pattern
}

/// A product at or below this stock level is "low stock": the dashboard lists
/// it and the catalogue badges it. The front-end mirrors it in
/// `src/lib/constants.ts`, so change both together.
pub const LOW_STOCK_THRESHOLD: i32 = 10;

/// Default and bounds for the paginated list endpoints.
pub mod pagination {
    /// First page when the client omits or sends an invalid page number.
    pub const DEFAULT_PAGE: i64 = 1;
    /// Default page size, chosen to keep table payloads small.
    pub const DEFAULT_PAGE_SIZE: i64 = 10;
    /// Maximum rows returned per query to bound memory and response size.
    pub const MAX_PAGE_SIZE: i64 = 100;
}

/// Clamp page/per-page query parameters to sane ranges.
///
/// The offset uses a saturating multiply so a client sending
/// `page=i64::MAX` gets an empty page instead of a panicking overflow.
pub fn page_params(page: Option<i64>, per_page: Option<i64>) -> (i64, i64, i64) {
    let page = page
        .unwrap_or(pagination::DEFAULT_PAGE)
        .max(pagination::DEFAULT_PAGE);
    let per_page = per_page
        .unwrap_or(pagination::DEFAULT_PAGE_SIZE)
        .clamp(1, pagination::MAX_PAGE_SIZE);
    (page, per_page, (page - 1).saturating_mul(per_page))
}

/// Total number of rows a `Select` would return.
///
/// SeaORM 1.1.20 removed `QuerySelect::count`; the paginator's `num_items`
/// runs the same portable `SELECT COUNT(*)` query and works on every backend.
pub async fn count_rows<E>(select: Select<E>, db: &DatabaseConnection) -> Result<u64, DbErr>
where
    E: EntityTrait,
    E::Model: Sync,
{
    select
        .into_model::<E::Model>()
        .paginate(db, 1)
        .num_items()
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn like_pattern_lowercases_and_escapes_wildcards() {
        assert_eq!(like_pattern("50%_off"), "%50\\%\\_off%");
        assert_eq!(like_pattern("Milk"), "%milk%");
        assert_eq!(like_pattern("  Milk  "), "%milk%");
        // Backslashes are escaped too, so the pattern cannot break out.
        assert_eq!(like_pattern("a\\b"), "%a\\\\b%");
        // The non-ASCII path lowercases with Unicode rules AND folds the
        // Turkish diacritics, so a folded needle matches a folded haystack.
        assert_eq!(like_pattern(" ŞEKER "), "%seker%");
        assert_eq!(like_pattern("Ayşe"), "%ayse%");
        assert_eq!(like_pattern("İzmir"), "%izmir%");
        assert_eq!(like_pattern(""), "%%");
    }

    #[test]
    fn page_params_clamps_broken_input() {
        assert_eq!(page_params(Some(0), Some(500)), (1, 100, 0));
        assert_eq!(page_params(None, None), (1, 10, 0));
        assert_eq!(page_params(Some(3), Some(10)), (3, 10, 20));
        // A hostile page number saturates instead of overflowing.
        assert_eq!(
            page_params(Some(i64::MAX), Some(100)),
            (i64::MAX, 100, i64::MAX)
        );
    }
}
