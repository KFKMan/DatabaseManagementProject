/**
 * UI constants that used to be repeated as bare numbers in several routes.
 *
 * The limits mirror `backend/crates/server/src/validate.rs`; the API is the
 * authority (it re-validates everything), so the browser copy only exists to
 * give immediate feedback. Change both together.
 */

/**
 * `LOW_STOCK_THRESHOLD` mirrors `LOW_STOCK_THRESHOLD` in
 * `backend/crates/server/src/util.rs`: the dashboard returns the products at
 * or below it, and the catalogue uses it for the amber stock badge.
 */
export const LOW_STOCK_THRESHOLD = 10;

/** Debounce for the live-search boxes, in milliseconds. */
export const SEARCH_DEBOUNCE_MS = 300;

/** How long a toast stays on screen, in milliseconds. */
export const TOAST_DURATION_MS = 5000;

/** Rows requested for a picker (categories, suppliers, customers, products). */
export const REFERENCE_PICKER_LIMIT = 100;

/** Maximum input lengths, matching the database columns and API validators. */
export const FIELD_LIMITS = {
	name: 150,
	address: 255,
	description: 500
} as const;
