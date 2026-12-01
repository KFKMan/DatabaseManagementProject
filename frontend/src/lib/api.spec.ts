import { afterEach, describe, expect, it, vi } from 'vitest';
import { api, ApiProblem, problemMessage, toQuery } from './api';

function jsonResponse(body: unknown, status = 200): Response {
	return new Response(JSON.stringify(body), {
		status,
		headers: { 'content-type': 'application/json' }
	});
}

afterEach(() => vi.unstubAllGlobals());

describe('toQuery', () => {
	it('skips empty filters and keeps defined values', () => {
		expect(
			toQuery({ search: 'milk', category_id: 2, page: 1, status: '', skipped: undefined })
		).toBe('?search=milk&category_id=2&page=1');
	});

	it('returns an empty string when nothing is set', () => {
		expect(toQuery({ search: '', page: undefined })).toBe('');
	});
});

describe('api client', () => {
	it('sends every product filter and pagination parameter', async () => {
		const fetchMock = vi.fn(async (_input: Request) =>
			jsonResponse({ items: [], total: 0, page: 2, per_page: 5 })
		);
		vi.stubGlobal('fetch', fetchMock);

		const result = await api.products({
			search: 'milk',
			category_id: 2,
			page: 2,
			per_page: 5
		});

		expect(result.total).toBe(0);
		// `openapi-fetch` hands `fetch` a `Request`, so read its absolute URL.
		expect(fetchMock.mock.calls[0][0].url).toMatch(
			/\/api\/products\?search=milk&category_id=2&page=2&per_page=5$/
		);
	});

	it('turns an RFC 9457 response into a typed ApiProblem', async () => {
		vi.stubGlobal(
			'fetch',
			vi.fn(async () =>
				jsonResponse(
					{
						type: 'https://techmart.example/problems/validation',
						title: 'Unprocessable Entity',
						status: 422,
						detail: 'A name cannot consist only of digits',
						instance: '/api/products',
						field: 'name'
					},
					422
				)
			)
		);

		const error = await api
			.createProduct({
				name: '12345',
				barcode: '8690000000018',
				price_minor: 1000,
				currency: 'TRY',
				stock: 1,
				category_id: 1,
				supplier_id: 1
			})
			.catch((caught: unknown) => caught);

		expect(error).toBeInstanceOf(ApiProblem);
		const problem = error as ApiProblem;
		expect(problem.status).toBe(422);
		expect(problem.field).toBe('name');
		expect(problem.instance).toBe('/api/products');
		expect(problem.isValidation).toBe(true);
		expect(problemMessage(problem)).toBe('A name cannot consist only of digits');
	});

	it('keeps a plain-text error body (proxy 413/502) as the detail', async () => {
		vi.stubGlobal(
			'fetch',
			vi.fn(
				async () =>
					new Response('Request Entity Too Large', {
						status: 413,
						headers: { 'content-type': 'text/plain' }
					})
			)
		);

		const error = await api
			.createProduct({
				name: 'Milk 1L',
				barcode: '8690000000018',
				price_minor: 1000,
				currency: 'TRY',
				stock: 1,
				category_id: 1,
				supplier_id: 1
			})
			.catch((caught: unknown) => caught);

		expect(error).toBeInstanceOf(ApiProblem);
		expect((error as ApiProblem).status).toBe(413);
		expect((error as ApiProblem).message).toBe('Request Entity Too Large');
	});

	it('reports an unreachable backend as status 0', async () => {
		vi.stubGlobal(
			'fetch',
			vi.fn(async () => {
				throw new TypeError('Failed to fetch');
			})
		);

		await expect(api.health()).rejects.toMatchObject({ status: 0 });
	});
});
