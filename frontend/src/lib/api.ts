/**
 * API client generated from the backend's OpenAPI 3.1 document.
 *
 * `openapi-fetch` understands the generated `paths` type, so every method,
 * query parameter, path parameter, request body and response body is checked
 * against the Rust handlers. The small `call` helper adds one consistent
 * RFC 9457 `ApiProblem` for every failure (HTTP error or network outage).
 */
import createClient from 'openapi-fetch';
import type { paths } from './api-schema';
import type {
	CategoryInput,
	CustomerInput,
	OrderInput,
	OrderQuery,
	OrderSearchQuery,
	OrderStatus,
	ProductInput,
	ProductPatch,
	ProductQuery,
	SupplierInput
} from './types';

export interface ProblemBody {
	type?: string;
	title?: string;
	status?: number;
	detail?: string;
	instance?: string;
	field?: string;
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null;
}

function problemBodyFrom(value: unknown): ProblemBody {
	if (!isRecord(value)) return {};
	return {
		...(typeof value.type === 'string' ? { type: value.type } : {}),
		...(typeof value.title === 'string' ? { title: value.title } : {}),
		...(typeof value.status === 'number' && Number.isInteger(value.status)
			? { status: value.status }
			: {}),
		...(typeof value.detail === 'string' ? { detail: value.detail } : {}),
		...(typeof value.instance === 'string' ? { instance: value.instance } : {}),
		...(typeof value.field === 'string' ? { field: value.field } : {})
	};
}

/** A failed request, modelled after the server's RFC 9457 document. */
export class ApiProblem extends Error {
	readonly status: number;
	readonly field?: string;
	readonly instance?: string;
	readonly type?: string;

	constructor(status: number, body: ProblemBody) {
		super(body.detail ?? body.title ?? `Request failed with status ${status}`);
		this.name = 'ApiProblem';
		this.status = status;
		this.field = body.field;
		this.instance = body.instance;
		this.type = body.type;
	}

	/** True when the failure is about the submitted values. */
	get isValidation(): boolean {
		return this.status === 409 || this.status === 422 || this.status === 400;
	}
}

type QueryValue = string | number | boolean | null | undefined;

/** Build a query string, skipping empty values so optional filters stay clean. */
export function toQuery(params: Record<string, QueryValue>): string {
	const search = new URLSearchParams();
	for (const [key, value] of Object.entries(params)) {
		if (value === null || value === undefined || value === '') continue;
		search.set(key, String(value));
	}
	const query = search.toString();
	return query ? `?${query}` : '';
}

// `openapi-fetch` builds a real `Request`, so the base URL must be absolute.
// Browser calls stay same-origin; SSR uses API_PROXY to reach the backend on
// the container network (falling back to localhost for local tests/dev).
// Resolving `fetch` lazily keeps tests able to stub `globalThis.fetch`.
const serverApiBaseUrl = typeof process === 'undefined' ? undefined : process.env.API_PROXY;
const client = createClient<paths>({
	baseUrl:
		typeof location === 'undefined'
			? (serverApiBaseUrl ?? 'http://localhost:8080')
			: location.origin,
	fetch: (request: Request, init?: RequestInit) => globalThis.fetch(request, init)
});

interface FetchResult<T> {
	data?: T;
	error?: unknown;
	response: Response;
}

/** Unwrap an openapi-fetch result, converting every failure to ApiProblem. */
async function call<T>(operation: () => Promise<FetchResult<T>>): Promise<T> {
	let result: FetchResult<T>;
	try {
		result = await operation();
	} catch {
		throw new ApiProblem(0, {
			title: 'Network error',
			detail: 'The API is unreachable. Is the backend running on port 8080?'
		});
	}

	const { data, error, response } = result;
	if (error !== undefined) {
		// A proxy in front of the API can answer with plain text (413/502).
		// Treat that text as the detail instead of showing a bare status code.
		const body = typeof error === 'string' ? { detail: error } : problemBodyFrom(error);
		throw new ApiProblem(response.status, body);
	}
	if (data === undefined) {
		throw new ApiProblem(response.status, {
			detail: response.statusText || 'The API returned an empty response'
		});
	}
	return data;
}

/** Every endpoint the Svelte UI uses, grouped by resource. */
/** Normalises the shared search/sort/page/per_page filters so the category,
 * supplier and customer list builders don't repeat the same optional-param
 * coercion. The `client.GET` call stays path-typed by openapi-fetch. */
function listParams(
	query: {
		search?: string;
		sort?: string;
		page?: number;
		per_page?: number;
	} = {}
) {
	return {
		query: {
			search: query.search || undefined,
			sort: query.sort || undefined,
			page: query.page ?? undefined,
			per_page: query.per_page ?? undefined
		}
	};
}

export const api = {
	health: () => call(() => client.GET('/api/health', {})),

	dashboard: () => call(() => client.GET('/api/dashboard', {})),

	currencies: () => call(() => client.GET('/api/currencies', {})),
	currency: (code: string) =>
		call(() => client.GET('/api/currencies/{code}', { params: { path: { code } } })),
	baseCurrency: () => call(() => client.GET('/api/currencies/base', {})),

	// ---------------------------------------------------------------- catalogue
	categories: (
		query: {
			search?: string;
			sort?: string;
			page?: number;
			per_page?: number;
		} = {}
	) => call(() => client.GET('/api/categories', { params: listParams(query) })),
	category: (id: number) =>
		call(() => client.GET('/api/categories/{id}', { params: { path: { id } } })),
	createCategory: (input: CategoryInput) =>
		call(() => client.POST('/api/categories', { body: input })),
	updateCategory: (id: number, input: CategoryInput) =>
		call(() => client.PUT('/api/categories/{id}', { params: { path: { id } }, body: input })),
	deleteCategory: (id: number) =>
		call(() => client.DELETE('/api/categories/{id}', { params: { path: { id } } })),

	suppliers: (
		query: {
			search?: string;
			sort?: string;
			page?: number;
			per_page?: number;
		} = {}
	) => call(() => client.GET('/api/suppliers', { params: listParams(query) })),
	supplier: (id: number) =>
		call(() => client.GET('/api/suppliers/{id}', { params: { path: { id } } })),
	createSupplier: (input: SupplierInput) =>
		call(() => client.POST('/api/suppliers', { body: input })),
	updateSupplier: (id: number, input: SupplierInput) =>
		call(() => client.PUT('/api/suppliers/{id}', { params: { path: { id } }, body: input })),
	deleteSupplier: (id: number) =>
		call(() => client.DELETE('/api/suppliers/{id}', { params: { path: { id } } })),

	products: (query: ProductQuery = {}) =>
		call(() =>
			client.GET('/api/products', {
				params: {
					query: {
						search: query.search ?? undefined,
						category_id: query.category_id ?? undefined,
						supplier_id: query.supplier_id ?? undefined,
						sort: query.sort ?? undefined,
						page: query.page ?? undefined,
						per_page: query.per_page ?? undefined
					}
				}
			})
		),
	product: (id: number) =>
		call(() => client.GET('/api/products/{id}', { params: { path: { id } } })),
	createProduct: (input: ProductInput) => call(() => client.POST('/api/products', { body: input })),
	updateProduct: (id: number, patch: ProductPatch) =>
		call(() => client.PATCH('/api/products/{id}', { params: { path: { id } }, body: patch })),
	deleteProduct: (id: number) =>
		call(() => client.DELETE('/api/products/{id}', { params: { path: { id } } })),

	// ---------------------------------------------------------------- customers
	customers: (query: { search?: string; sort?: string; page?: number; per_page?: number } = {}) =>
		call(() => client.GET('/api/customers', { params: listParams(query) })),
	customer: (id: number) =>
		call(() => client.GET('/api/customers/{id}', { params: { path: { id } } })),
	customersForOrder: () => call(() => client.GET('/api/customers/for-order', {})),
	createCustomer: (input: CustomerInput) =>
		call(() => client.POST('/api/customers', { body: input })),
	updateCustomer: (id: number, patch: Partial<CustomerInput>) =>
		call(() => client.PATCH('/api/customers/{id}', { params: { path: { id } }, body: patch })),
	deleteCustomer: (id: number) =>
		call(() => client.DELETE('/api/customers/{id}', { params: { path: { id } } })),

	// ------------------------------------------------------------------- orders
	orders: (query: OrderQuery = {}) =>
		call(() =>
			client.GET('/api/orders', {
				params: {
					query: {
						status: query.status || undefined,
						customer_id: query.customer_id ?? undefined,
						search: query.search ?? undefined,
						sort: query.sort ?? undefined,
						page: query.page ?? undefined,
						per_page: query.per_page ?? undefined
					}
				}
			})
		),
	order: (id: number) => call(() => client.GET('/api/orders/{id}', { params: { path: { id } } })),
	createOrder: (input: OrderInput) => call(() => client.POST('/api/orders', { body: input })),
	setOrderStatus: (id: number, status: OrderStatus) =>
		call(() =>
			client.POST('/api/orders/{id}/status', {
				params: { path: { id } },
				body: { status }
			})
		),
	deleteOrder: (id: number) =>
		call(() => client.DELETE('/api/orders/{id}', { params: { path: { id } } })),

	// ------------------------------------------------------------------ reports
	salesByCategory: () => call(() => client.GET('/api/reports/sales-by-category', {})),
	topCustomers: () => call(() => client.GET('/api/reports/top-customers', {})),
	searchOrders: (query: OrderSearchQuery) =>
		call(() =>
			client.GET('/api/reports/search-orders', {
				params: {
					query: {
						search: query.search || undefined,
						customer: query.customer || undefined,
						product: query.product || undefined,
						status: query.status || undefined,
						// The date pickers are whole days; the server turns `to` into
						// an exclusive next-midnight bound, so local dates need no
						// timezone conversion here.
						from: query.from || undefined,
						to: query.to || undefined
					}
				}
			})
		)
};

/** Turn any thrown value into a message a human can read. */
export function problemMessage(error: unknown): string {
	if (error instanceof ApiProblem) return error.message;
	if (error instanceof Error) return error.message;
	return String(error);
}
