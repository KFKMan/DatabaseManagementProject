import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { currency } from './currency.svelte';
import { DEFAULT_CURRENCY } from './format';

const CURRENCIES = [
	{ code: 'TRY', name: 'Turkish Lira', symbol: '₺', minor_unit: 2, is_base: true },
	{ code: 'USD', name: 'US Dollar', symbol: '$', minor_unit: 2, is_base: false },
	{ code: 'JPY', name: 'Japanese Yen', symbol: '¥', minor_unit: 0, is_base: false }
];

function jsonBody(body: unknown, status = 200): Response {
	return new Response(JSON.stringify(body), {
		status,
		headers: { 'content-type': 'application/json' }
	});
}

/** Route-aware fetch stub: the store now asks for the list and the base row. */
function stubApi(options: { rows?: unknown[]; base?: unknown; baseStatus?: number } = {}) {
	const rows = options.rows ?? CURRENCIES;
	const base =
		options.base ?? rows.find((row) => (row as { is_base?: boolean }).is_base) ?? rows[0];
	return vi.fn(async (request: Request) => {
		const path = new URL(request.url).pathname;
		if (path === '/api/currencies/base') {
			return options.baseStatus
				? jsonBody({ detail: 'No base currency' }, options.baseStatus)
				: jsonBody(base);
		}
		return jsonBody(rows);
	});
}

beforeEach(() => {
	currency.list = [];
	currency.base = { ...DEFAULT_CURRENCY };
	currency.loaded = false;
});

afterEach(() => vi.unstubAllGlobals());

describe('currency store', () => {
	it('loads the list once, shares concurrent calls and uses the base endpoint', async () => {
		const fetchMock = stubApi();
		vi.stubGlobal('fetch', fetchMock);

		const first = currency.load();
		const second = currency.load();
		await first;
		await second;

		expect(fetchMock).toHaveBeenCalledTimes(2);
		expect(
			fetchMock.mock.calls.map(([request]) => new URL((request as Request).url).pathname)
		).toEqual(['/api/currencies', '/api/currencies/base']);
		expect(currency.loaded).toBe(true);
		expect(currency.list).toEqual(CURRENCIES);
		expect(currency.base.code).toBe('TRY');
		expect(currency.meta()).toEqual({ currency: 'TRY', minor_unit: 2 });

		// A loaded store makes no further requests.
		await currency.load();
		expect(fetchMock).toHaveBeenCalledTimes(2);
	});

	it('falls back to the list when the base endpoint is unavailable', async () => {
		const noBase = [
			{ code: 'JPY', name: 'Japanese Yen', symbol: '¥', minor_unit: 0, is_base: false },
			{ code: 'USD', name: 'US Dollar', symbol: '$', minor_unit: 2, is_base: false }
		];
		vi.stubGlobal('fetch', stubApi({ rows: noBase, baseStatus: 404 }));

		await currency.load();
		expect(currency.loaded).toBe(true);
		expect(currency.base.code).toBe('JPY');
		expect(currency.meta()).toEqual({ currency: 'JPY', minor_unit: 0 });
	});

	it('keeps the TRY fallback when the whole API fails', async () => {
		vi.stubGlobal(
			'fetch',
			vi.fn(async () => {
				throw new TypeError('Failed to fetch');
			})
		);

		await expect(currency.load()).resolves.toBeUndefined();
		expect(currency.loaded).toBe(false);
		expect(currency.list).toEqual([]);
		expect(currency.base).toEqual(DEFAULT_CURRENCY);
	});

	it('leaves the default in place when the API knows no currencies', async () => {
		vi.stubGlobal('fetch', stubApi({ rows: [], baseStatus: 404 }));

		await currency.load();
		expect(currency.loaded).toBe(true);
		expect(currency.base).toEqual(DEFAULT_CURRENCY);
	});

	it('returns a known currency from the loaded list without a request', async () => {
		const fetchMock = stubApi();
		vi.stubGlobal('fetch', fetchMock);
		await currency.load();
		fetchMock.mockClear();

		const usd = await currency.detail('USD');
		expect(usd?.minor_unit).toBe(2);
		expect(fetchMock).not.toHaveBeenCalled();
	});

	it('fetches and caches one currency that the list does not contain', async () => {
		const fetchMock = vi.fn(async (request: Request) => {
			const path = new URL(request.url).pathname;
			if (path === '/api/currencies/GBP') {
				return jsonBody({
					code: 'GBP',
					name: 'Pound Sterling',
					symbol: '£',
					minor_unit: 2,
					is_base: false
				});
			}
			return jsonBody(CURRENCIES);
		});
		vi.stubGlobal('fetch', fetchMock);
		await currency.load();

		const gbp = await currency.detail('GBP');
		expect(gbp?.code).toBe('GBP');
		expect(currency.list.map((row) => row.code)).toContain('GBP');
	});

	it('returns undefined when an unknown currency cannot be fetched', async () => {
		vi.stubGlobal(
			'fetch',
			vi.fn(async (request: Request) => {
				const path = new URL(request.url).pathname;
				if (path === '/api/currencies/XXX') {
					return jsonBody({ detail: 'Currency not found' }, 404);
				}
				return jsonBody(CURRENCIES);
			})
		);
		await currency.load();

		await expect(currency.detail('XXX')).resolves.toBeUndefined();
		expect(currency.list.map((row) => row.code)).not.toContain('XXX');
	});
});
