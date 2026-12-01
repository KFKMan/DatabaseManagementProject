import { beforeEach, describe, expect, it } from 'vitest';
import { tablePrefs, DEFAULT_PAGE_SIZE, PAGE_SIZES } from './table-prefs.svelte';
import { consent } from './consent.svelte';

const STORAGE_KEY = 'techmart.table';

beforeEach(() => {
	consent.reset();
	tablePrefs.pageSize = DEFAULT_PAGE_SIZE;
	tablePrefs.density = 'comfortable';
});

describe('table prefs', () => {
	it('starts from the defaults', () => {
		expect(tablePrefs.pageSize).toBe(DEFAULT_PAGE_SIZE);
		expect(tablePrefs.density).toBe('comfortable');
	});

	it('only accepts listed page sizes', () => {
		tablePrefs.setPageSize(25);
		expect(tablePrefs.pageSize).toBe(25);
		tablePrefs.setPageSize(999);
		expect(tablePrefs.pageSize).toBe(25);
	});

	it('switches density', () => {
		tablePrefs.setDensity('compact');
		expect(tablePrefs.density).toBe('compact');
		tablePrefs.setDensity('comfortable');
		expect(tablePrefs.density).toBe('comfortable');
	});

	it('persists preferences only when consent allows', () => {
		expect(consent.allows('preferences')).toBe(false);
		tablePrefs.setPageSize(50);
		expect(localStorage.getItem(STORAGE_KEY)).toBeNull();

		consent.acceptAll();
		tablePrefs.setPageSize(50);
		expect(JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}').pageSize).toBe(50);
	});

	it('restores saved preferences on init', () => {
		consent.acceptAll();
		localStorage.setItem(STORAGE_KEY, JSON.stringify({ pageSize: 25, density: 'compact' }));
		tablePrefs.init();
		expect(tablePrefs.pageSize).toBe(25);
		expect(tablePrefs.density).toBe('compact');
	});

	it('ignores a corrupted or invalid stored value', () => {
		consent.acceptAll();
		localStorage.setItem(STORAGE_KEY, '{not json');
		tablePrefs.init();
		expect(tablePrefs.pageSize).toBe(DEFAULT_PAGE_SIZE);
		expect(tablePrefs.density).toBe('comfortable');

		localStorage.setItem(STORAGE_KEY, JSON.stringify({ pageSize: 999, density: 'weird' }));
		tablePrefs.init();
		expect(tablePrefs.pageSize).toBe(DEFAULT_PAGE_SIZE);
		expect(tablePrefs.density).toBe('comfortable');
	});

	it('covers every allowed page size', () => {
		for (const size of PAGE_SIZES) {
			tablePrefs.setPageSize(size);
			expect(tablePrefs.pageSize).toBe(size);
		}
	});
});
