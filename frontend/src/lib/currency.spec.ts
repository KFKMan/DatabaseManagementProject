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

beforeEach(() => {
	currency.list = [];
	currency.base = { ...DEFAULT_CURRENCY };
	currency.loaded = false;
});

afterEach(() => vi.unstubAllGlobals());

describe('currency store', () => {
	it('loads currencies once and picks the base row', async () => {
		const fetchMock = vi.fn(async () => jsonBody(CURRENCIES));
		vi.stubGlobal('fetch', fetchMock);

		const first = currency.load();
		const second = currency.load();
		await first;
		await second;

		expect(fetchMock).toHaveBeenCalledTimes(1);
		expect(currency.loaded).toBe(true);
		expect(currency.list).toEqual(CURRENCIES);
		expect(currency.base.code).toBe('TRY');
		expect(currency.meta()).toEqual({ currency: 'TRY', minor_unit: 2 });
	});

	it('falls back to the first row when nothing is marked base', async () => {
		const noBase = [
			{ code: 'JPY', name: 'Japanese Yen', symbol: '¥', minor_unit: 0, is_base: false },
			{ code: 'TRY', name: 'Turkish Lira', symbol: '₺', minor_unit: 2, is_base: false },
			{ code: 'USD', name: 'US Dollar', symbol: '$', minor_unit: 2, is_base: false }
		];
		const fetchMock = vi.fn(async () => jsonBody(noBase));
		vi.stubGlobal('fetch', fetchMock);

		await currency.load();
		expect(fetchMock).toHaveBeenCalledTimes(1);
		expect(currency.base.code).toBe('JPY');
		expect(currency.meta()).toEqual({ currency: 'JPY', minor_unit: 0 });
	});

	it('keeps the TRY fallback when the API fails and does not blank the page', async () => {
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
		expect(currency.meta()).toEqual({ currency: 'TRY', minor_unit: 2 });
	});
});
