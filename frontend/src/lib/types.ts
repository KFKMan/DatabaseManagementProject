/**
 * Types generated from the live OpenAPI document (`openapi.json`), with a
 * few ergonomic aliases for the UI.
 *
 * Regenerate after changing a Rust DTO:
 *   deno task api:generate
 *
 * No hand-written response DTOs live here — the backend stays the single
 * source of truth, and `svelte-check` catches breaking schema changes.
 */
import type { components } from './api-schema';

type Schema = components['schemas'];

/**
 * Money travels as an integer count of *minor* units (kuruş) plus the ISO
 * code and scale, e.g. `{ amount_minor: 2150, currency: 'TRY', minor_unit: 2 }`
 * is 21.50 ₺. There is no decimal string and no float anywhere in the stack.
 */
export type MoneyMeta = { currency: string; minor_unit: number };

export type Currency = Schema['CurrencyDto'];
export type OrderStatus = Schema['OrderStatus'];

export const ORDER_STATUSES: OrderStatus[] = [
	'PENDING',
	'PAID',
	'SHIPPED',
	'DELIVERED',
	'CANCELLED'
];

/** Generic pagination envelope (the generated `Page_*` types are equivalent). */
export interface Page<T> {
	items: T[];
	total: number;
	page: number;
	per_page: number;
}

export type OkMessage = Schema['OkMessage'];

export type Category = Schema['CategoryDto'];
export type CategoryInput = Schema['CategoryInput'];

export type Supplier = Schema['SupplierDto'];
export type SupplierInput = Schema['SupplierInput'];

export type Product = Schema['ProductDto'];
export type ProductInput = Schema['ProductInput'];
export type ProductPatch = Schema['ProductPatch'];
export type ProductQuery = Schema['ProductQuery'];

export type Customer = Schema['CustomerDto'];
export type CustomerInput = Schema['CustomerInput'];
export type CustomerSort =
	'name' | 'name_desc' | 'email' | 'email_desc' | 'orders_desc' | 'orders_asc';

export type OrderItemInput = Schema['OrderItemInput'];
export type OrderInput = Schema['OrderInput'];
export type Order = Schema['OrderDto'];
export type OrderItem = Schema['OrderItemDto'];
export type OrderDetail = Schema['OrderDetailDto'];

/**
 * `status` is a closed enum in the generated schema; Omit only widens it to
 * allow the empty-string sentinel the filter `<select>` uses for "any status".
 */
export type OrderQuery = Omit<Schema['OrderQuery'], 'status'> & {
	status?: OrderStatus | '';
	sort?: 'newest' | 'oldest' | 'total_desc' | 'total_asc' | 'customer' | 'customer_desc';
};

export type LowStockProduct = Schema['LowStockProduct'];
export type CurrencyDto = Schema['CurrencyDto'];
export type Dashboard = Schema['DashboardDto'];
export type CategorySales = Schema['CategorySalesDto'];
export type TopCustomer = Schema['TopCustomerDto'];
export type OrderSearchRow = Schema['OrderSearchRowDto'];
export type OrderSearchQuery = Omit<Schema['OrderSearchQuery'], 'status'> & {
	status?: OrderStatus | '';
};
