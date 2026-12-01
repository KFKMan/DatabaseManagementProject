/**
 * UI constants that used to be repeated as bare numbers in several routes.
 *
 * `LOW_STOCK_THRESHOLD` mirrors `LOW_STOCK_THRESHOLD` in
 * `backend/crates/server/src/util.rs`: the dashboard returns the products at
 * or below it, and the catalogue uses it for the amber stock badge. Change
 * both together (or expose the value through the API) if the rule moves.
 */
export const LOW_STOCK_THRESHOLD = 10;
