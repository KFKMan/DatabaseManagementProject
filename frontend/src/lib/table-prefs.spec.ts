import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const STORAGE_KEY = 'techmart.table';

/** Deno's localStorage is process-wide; a private fake keeps test files apart. */
function memoryStorage(): Storage {
	const data = new Map<string, string>();
	return {
		get length() {
			return data.size;
		},
		clear: () => data.clear(),
		getItem: (key: string) => data.get(key) ?? null,
		key: (index: number) => [...data.keys()][index] ?? null,
		removeItem: (key: string) => data.delete(key),
		setItem: (key: string, value: string) => data.set(key, String(value))
	} as Storage;
}

async function freshPrefs() {
	vi.resetModules();
	const [{ tablePrefs, DEFAULT_PAGE_SIZE }, { consent }] = await Promise.all([
		import('./table-prefs.svelte'),
		import('./consent.svelte')
	]);
	return { tablePrefs, consent, DEFAULT_PAGE_SIZE };
}

beforeEach(() => {
	vi.stubGlobal('localStorage', memoryStorage());
	localStorage.clear();
});

afterEach(() => vi.unstubAllGlobals());

describe('table prefs', () => {
	it('starts from the defaults', async () => {
		const { tablePrefs, DEFAULT_PAGE_SIZE } = await freshPrefs();
		expect(tablePrefs.pageSize).toBe(DEFAULT_PAGE_SIZE);
		expect(tablePrefs.density).toBe('comfortable');
	});

	it('keeps the defaults when nothing is stored', async () => {
		const { tablePrefs, DEFAULT_PAGE_SIZE } = await freshPrefs();
		tablePrefs.init();
		expect(tablePrefs.pageSize).toBe(DEFAULT_PAGE_SIZE);
		expect(tablePrefs.density).toBe('comfortable');
	});

	it('only accepts listed page sizes', async () => {
		const { tablePrefs } = await freshPrefs();
		tablePrefs.setPageSize(25);
		expect(tablePrefs.pageSize).toBe(25);
		tablePrefs.setPageSize(999);
		expect(tablePrefs.pageSize).toBe(25);
	});

	it('accepts every listed page size', async () => {
		const { tablePrefs } = await freshPrefs();
		const { PAGE_SIZES } = await import('./table-prefs.svelte');
		for (const size of PAGE_SIZES) {
			tablePrefs.setPageSize(size);
			expect(tablePrefs.pageSize).toBe(size);
		}
	});

	it('switches density', async () => {
		const { tablePrefs } = await freshPrefs();
		tablePrefs.setDensity('compact');
		expect(tablePrefs.density).toBe('compact');
		tablePrefs.setDensity('comfortable');
		expect(tablePrefs.density).toBe('comfortable');
	});

	it('persists preferences only when consent allows', async () => {
		const { tablePrefs, consent } = await freshPrefs();
		expect(consent.allows('preferences')).toBe(false);

		tablePrefs.setPageSize(50);
		expect(localStorage.getItem(STORAGE_KEY)).toBeNull();

		consent.acceptAll();
		tablePrefs.setPageSize(50);
		tablePrefs.setDensity('compact');
		expect(JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}')).toEqual({
			pageSize: 50,
			density: 'compact'
		});
	});

	it('restores saved preferences on init', async () => {
		const { tablePrefs } = await freshPrefs();
		// Set and read in one synchronous block: the module's init is one-shot.
		localStorage.setItem(STORAGE_KEY, JSON.stringify({ pageSize: 25, density: 'compact' }));
		tablePrefs.init();

		expect(tablePrefs.pageSize).toBe(25);
		expect(tablePrefs.density).toBe('compact');
	});

	it('reads storage only once per session', async () => {
		const { tablePrefs } = await freshPrefs();
		localStorage.setItem(STORAGE_KEY, JSON.stringify({ pageSize: 25, density: 'compact' }));
		tablePrefs.init();
		localStorage.setItem(STORAGE_KEY, JSON.stringify({ pageSize: 50, density: 'comfortable' }));
		tablePrefs.init();

		expect(tablePrefs.pageSize).toBe(25);
		expect(tablePrefs.density).toBe('compact');
	});

	it('ignores corrupted and out-of-range stored values', async () => {
		const { tablePrefs, DEFAULT_PAGE_SIZE } = await freshPrefs();
		localStorage.setItem(STORAGE_KEY, '{not json');
		tablePrefs.init();
		expect(tablePrefs.pageSize).toBe(DEFAULT_PAGE_SIZE);
		expect(tablePrefs.density).toBe('comfortable');
	});

	it('ignores an unknown page size and density but keeps valid fields', async () => {
		const { tablePrefs, DEFAULT_PAGE_SIZE } = await freshPrefs();
		localStorage.setItem(STORAGE_KEY, JSON.stringify({ pageSize: 999, density: 'weird' }));
		tablePrefs.init();
		expect(tablePrefs.pageSize).toBe(DEFAULT_PAGE_SIZE);
		expect(tablePrefs.density).toBe('comfortable');

		localStorage.setItem(STORAGE_KEY, JSON.stringify({ pageSize: 50, density: 'weird' }));

		const second = await freshPrefs();
		second.tablePrefs.init();
		expect(second.tablePrefs.pageSize).toBe(50);
		expect(second.tablePrefs.density).toBe('comfortable');
	});

	it('keeps the defaults until init is called', async () => {
		const { tablePrefs } = await freshPrefs();
		localStorage.setItem(STORAGE_KEY, JSON.stringify({ pageSize: 25, density: 'compact' }));
		expect(tablePrefs.pageSize).toBe(10);
		expect(tablePrefs.density).toBe('comfortable');
	});
});
