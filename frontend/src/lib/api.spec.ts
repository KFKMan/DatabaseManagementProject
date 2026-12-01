import { afterEach, describe, expect, it, vi } from 'vitest';
import { api, ApiProblem, problemMessage, toQuery } from './api';

/**
 * These are contract tests: every method is called against a stubbed fetch and
 * the outgoing Request is inspected. They fail if a path, verb, path parameter
 * or body drifts from the OpenAPI document, which is exactly the class of bug
 * the generated client is supposed to prevent.
 */

function jsonResponse(body: unknown, status = 200): Response {
	return new Response(JSON.stringify(body), {
		status,
		headers: { 'content-type': 'application/json' }
	});
}

function stubFetch(body: unknown = { id: 1 }) {
	const calls: Request[] = [];
	const fetchMock = vi.fn(async (request: Request) => {
		calls.push(request.clone());
		return jsonResponse(body);
	});
	vi.stubGlobal('fetch', fetchMock);
	return calls;
}

async function outgoing(
	call: () => Promise<unknown>
): Promise<{ method: string; url: URL; body?: unknown }> {
	const calls = stubFetch();
	await call();
	expect(calls).toHaveLength(1);
	const request = calls[0];
	const text = await request.text();
	return {
		method: request.method,
		url: new URL(request.url),
		body: text ? JSON.parse(text) : undefined
	};
}

afterEach(() => vi.unstubAllGlobals());

describe('toQuery', () => {
	it('serialises values and skips empty filters', () => {
		expect(toQuery({ search: 'milk', page: 2, per_page: 25 })).toBe(
			'?search=milk&page=2&per_page=25'
		);
		expect(toQuery({})).toBe('');
		expect(toQuery({ search: '', sort: undefined, page: 0, flag: false, empty: null })).toBe(
			'?page=0&flag=false'
		);
	});
});

describe('api client contract', () => {
	it('calls the collection endpoints with no accidental filters', async () => {
		const requests = [
			[() => api.health(), 'GET', '/api/health'],
			[() => api.dashboard(), 'GET', '/api/dashboard'],
			[() => api.currencies(), 'GET', '/api/currencies'],
			[() => api.baseCurrency(), 'GET', '/api/currencies/base'],
			[() => api.categories(), 'GET', '/api/categories'],
			[() => api.suppliers(), 'GET', '/api/suppliers'],
			[() => api.customers(), 'GET', '/api/customers'],
			[() => api.customersForOrder(), 'GET', '/api/customers/for-order'],
			[() => api.products(), 'GET', '/api/products'],
			[() => api.orders(), 'GET', '/api/orders'],
			[() => api.salesByCategory(), 'GET', '/api/reports/sales-by-category'],
			[() => api.topCustomers(), 'GET', '/api/reports/top-customers']
		] as const;

		const calls = stubFetch();
		for (const [call] of requests) await call();

		expect(calls).toHaveLength(requests.length);
		requests.forEach(([, method, path], index) => {
			expect(calls[index].method, path).toBe(method);
			expect(new URL(calls[index].url).pathname, path).toBe(path);
			expect(new URL(calls[index].url).search, path).toBe('');
		});
	});

	it('sends search, sort and paging filters as query parameters', async () => {
		const categories = await outgoing(() =>
			api.categories({ search: 'gar', sort: 'name', page: 2, per_page: 5 })
		);
		expect(categories.url.pathname).toBe('/api/categories');
		expect(categories.url.searchParams.get('search')).toBe('gar');
		expect(categories.url.searchParams.get('sort')).toBe('name');
		expect(categories.url.searchParams.get('page')).toBe('2');
		expect(categories.url.searchParams.get('per_page')).toBe('5');

		const products = await outgoing(() =>
			api.products({
				search: 'milk',
				category_id: 3,
				supplier_id: 4,
				sort: 'price_asc',
				page: 2,
				per_page: 50
			})
		);
		expect(products.url.searchParams.get('category_id')).toBe('3');
		expect(products.url.searchParams.get('supplier_id')).toBe('4');
		expect(products.url.searchParams.get('sort')).toBe('price_asc');

		const orders = await outgoing(() =>
			api.orders({
				status: 'PAID',
				customer_id: 7,
				search: 'ayse',
				sort: 'total_desc',
				page: 3,
				per_page: 25
			})
		);
		expect(orders.url.searchParams.get('status')).toBe('PAID');
		expect(orders.url.searchParams.get('customer_id')).toBe('7');
		expect(orders.url.searchParams.get('search')).toBe('ayse');
		expect(orders.url.searchParams.get('sort')).toBe('total_desc');
		expect(orders.url.searchParams.get('page')).toBe('3');
	});

	it('passes all report filters and omits the empty ones', async () => {
		const search = await outgoing(() =>
			api.searchOrders({
				search: 'milk',
				customer: 'Ayşe',
				product: 'Milk',
				status: 'PAID',
				from: '2026-01-01',
				to: '2026-12-31'
			})
		);
		expect(search.url.pathname).toBe('/api/reports/search-orders');
		expect(search.url.searchParams.get('from')).toBe('2026-01-01');
		expect(search.url.searchParams.get('to')).toBe('2026-12-31');
		expect(search.url.searchParams.get('customer')).toBe('Ayşe');

		const clear = await outgoing(() =>
			api.searchOrders({ search: '', customer: '', product: '', status: '', from: '', to: '' })
		);
		expect(clear.url.search).toBe('');
	});

	it('uses the right verbs, ids and bodies for every mutation', async () => {
		const currency = await outgoing(() => api.currency('try'));
		expect(currency.method).toBe('GET');
		expect(currency.url.pathname).toBe('/api/currencies/try');

		for (const [call, path] of [
			[() => api.category(4), '/api/categories/4'],
			[() => api.supplier(9), '/api/suppliers/9'],
			[() => api.customer(8), '/api/customers/8']
		] as const) {
			const detail = await outgoing(call);
			expect(detail.method).toBe('GET');
			expect(detail.url.pathname).toBe(path);
		}

		const category = await outgoing(() =>
			api.createCategory({ name: 'Garden', description: 'Outdoor' })
		);
		expect(category.method).toBe('POST');
		expect(category.url.pathname).toBe('/api/categories');
		expect(category.body).toEqual({ name: 'Garden', description: 'Outdoor' });

		const updatedCategory = await outgoing(() =>
			api.updateCategory(4, { name: 'Patio', description: 'Outdoor' })
		);
		expect(updatedCategory.method).toBe('PUT');
		expect(updatedCategory.url.pathname).toBe('/api/categories/4');
		expect(updatedCategory.body).toEqual({ name: 'Patio', description: 'Outdoor' });

		const supplier = await outgoing(() =>
			api.createSupplier({
				name: 'Green',
				contact_person: 'Zeynep',
				phone: '+90 212 555 01 01',
				email: 'z@green.example',
				address: 'İstanbul'
			})
		);
		expect(supplier.method).toBe('POST');
		expect(supplier.url.pathname).toBe('/api/suppliers');

		const updatedSupplier = await outgoing(() =>
			api.updateSupplier(9, {
				name: 'Green Ltd',
				contact_person: 'Zeynep',
				phone: '+90 212 555 01 01',
				email: 'z@green.example',
				address: 'İstanbul'
			})
		);
		expect(updatedSupplier.method).toBe('PUT');
		expect(updatedSupplier.url.pathname).toBe('/api/suppliers/9');

		const deletedSupplier = await outgoing(() => api.deleteSupplier(9));
		expect(deletedSupplier.method).toBe('DELETE');
		expect(deletedSupplier.url.pathname).toBe('/api/suppliers/9');

		const customer = await outgoing(() =>
			api.createCustomer({
				first_name: 'Ayşe',
				last_name: 'Yılmaz',
				email: 'ayse@example.com',
				phone: '+90 505 111 22 33',
				address: 'Kadıköy'
			})
		);
		expect(customer.method).toBe('POST');
		expect(customer.url.pathname).toBe('/api/customers');

		const patchedCustomer = await outgoing(() => api.updateCustomer(8, { address: 'Beşiktaş' }));
		expect(patchedCustomer.method).toBe('PATCH');
		expect(patchedCustomer.url.pathname).toBe('/api/customers/8');
		expect(patchedCustomer.body).toEqual({ address: 'Beşiktaş' });

		const deletedCustomer = await outgoing(() => api.deleteCustomer(8));
		expect(deletedCustomer.method).toBe('DELETE');
		expect(deletedCustomer.url.pathname).toBe('/api/customers/8');

		const product = await outgoing(() => api.product(12));
		expect(product.url.pathname).toBe('/api/products/12');

		const createdProduct = await outgoing(() =>
			api.createProduct({
				name: 'Milk 1L',
				barcode: '8690000000018',
				price_minor: 2150,
				currency: 'TRY',
				stock: 10,
				category_id: 1,
				supplier_id: 1
			})
		);
		expect(createdProduct.method).toBe('POST');
		expect(createdProduct.url.pathname).toBe('/api/products');
		expect(createdProduct.body).toMatchObject({ price_minor: 2150, currency: 'TRY' });

		const patchedProduct = await outgoing(() => api.updateProduct(12, { stock: 8 }));
		expect(patchedProduct.method).toBe('PATCH');
		expect(patchedProduct.url.pathname).toBe('/api/products/12');
		expect(patchedProduct.body).toEqual({ stock: 8 });

		const deletedProduct = await outgoing(() => api.deleteProduct(12));
		expect(deletedProduct.method).toBe('DELETE');
		expect(deletedProduct.url.pathname).toBe('/api/products/12');

		const deletedCategory = await outgoing(() => api.deleteCategory(4));
		expect(deletedCategory.method).toBe('DELETE');
		expect(deletedCategory.url.pathname).toBe('/api/categories/4');

		const order = await outgoing(() => api.order(5));
		expect(order.url.pathname).toBe('/api/orders/5');

		const createdOrder = await outgoing(() =>
			api.createOrder({ customer_id: 2, items: [{ product_id: 3, quantity: 2 }] })
		);
		expect(createdOrder.method).toBe('POST');
		expect(createdOrder.url.pathname).toBe('/api/orders');
		expect(createdOrder.body).toEqual({
			customer_id: 2,
			items: [{ product_id: 3, quantity: 2 }]
		});

		const status = await outgoing(() => api.setOrderStatus(5, 'SHIPPED'));
		expect(status.method).toBe('POST');
		expect(status.url.pathname).toBe('/api/orders/5/status');
		expect(status.body).toEqual({ status: 'SHIPPED' });

		const deletedOrder = await outgoing(() => api.deleteOrder(5));
		expect(deletedOrder.method).toBe('DELETE');
		expect(deletedOrder.url.pathname).toBe('/api/orders/5');
	});
});

describe('ApiProblem', () => {
	it('falls back from detail to title to the status code', () => {
		expect(new ApiProblem(422, { detail: 'E-mail is invalid' }).message).toBe('E-mail is invalid');
		expect(new ApiProblem(409, { title: 'Conflict' }).message).toBe('Conflict');
		expect(new ApiProblem(500, {}).message).toBe('Request failed with status 500');
	});

	it('keeps the RFC 9457 members and classifies validation failures', () => {
		const problem = new ApiProblem(422, {
			type: 'https://techmart.example/problems/validation',
			status: 422,
			detail: 'Name is invalid',
			instance: '/api/products',
			field: 'name'
		});
		expect(problem.name).toBe('ApiProblem');
		expect(problem.status).toBe(422);
		expect(problem.field).toBe('name');
		expect(problem.instance).toBe('/api/products');
		expect(problem.type).toContain('/validation');
		expect(problem.isValidation).toBe(true);
		expect(new ApiProblem(409, {}).isValidation).toBe(true);
		expect(new ApiProblem(400, {}).isValidation).toBe(true);
		expect(new ApiProblem(404, {}).isValidation).toBe(false);
		expect(new ApiProblem(500, {}).isValidation).toBe(false);
	});

	it('turns a network failure into a readable problem', async () => {
		vi.stubGlobal(
			'fetch',
			vi.fn(async () => {
				throw new TypeError('Failed to fetch');
			})
		);

		await expect(api.health()).rejects.toMatchObject({
			status: 0,
			message: 'The API is unreachable. Is the backend running on port 8080?'
		});
	});

	it('preserves the problem document from an HTTP error', async () => {
		vi.stubGlobal(
			'fetch',
			vi.fn(async () =>
				jsonResponse(
					{
						type: 'https://techmart.example/problems/validation',
						title: 'Validation failed',
						status: 422,
						detail: 'Name is invalid',
						instance: '/api/products',
						field: 'name'
					},
					422
				)
			)
		);

		const failure = await api
			.createCategory({ name: 'Garden', description: 'Outdoor' })
			.catch((error: unknown) => error);
		expect(failure).toBeInstanceOf(ApiProblem);
		expect(failure).toMatchObject({
			status: 422,
			field: 'name',
			instance: '/api/products',
			message: 'Name is invalid'
		});
	});

	it('uses a proxy plain-text body as the detail', async () => {
		vi.stubGlobal(
			'fetch',
			vi.fn(
				async () =>
					new Response('Upstream request body too large', {
						status: 413,
						headers: { 'content-type': 'text/plain' }
					})
			)
		);

		await expect(api.health()).rejects.toMatchObject({
			status: 413,
			message: 'Upstream request body too large'
		});
	});

	it('ignores non-string members in a malformed problem body', async () => {
		vi.stubGlobal(
			'fetch',
			vi.fn(async () => jsonResponse({ title: 7, status: '422', detail: null, field: [] }, 502))
		);

		await expect(api.health()).rejects.toMatchObject({
			status: 502,
			message: 'Request failed with status 502'
		});
	});

	it('reports an empty success body instead of returning undefined', async () => {
		vi.stubGlobal(
			'fetch',
			vi.fn(async () => new Response(null, { status: 204 }))
		);

		await expect(api.health()).rejects.toMatchObject({
			status: 204,
			message: expect.stringMatching(/No Content|empty response/)
		});
	});
});

describe('problemMessage', () => {
	it('reads ApiProblem, Error and raw values', () => {
		expect(problemMessage(new ApiProblem(422, { detail: 'Bad email' }))).toBe('Bad email');
		expect(problemMessage(new Error('down'))).toBe('down');
		expect(problemMessage('boom')).toBe('boom');
		expect(problemMessage(42)).toBe('42');
	});
});
