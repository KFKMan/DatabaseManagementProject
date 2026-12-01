import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('$app/env', () => ({ browser: true }));

const STORAGE_KEY = 'techmart.locale';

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

async function freshI18n() {
	vi.resetModules();
	return import('./i18n.svelte');
}

beforeEach(() => {
	vi.stubGlobal('localStorage', memoryStorage());
	localStorage.clear();
	document.documentElement.lang = '';
});

afterEach(() => vi.unstubAllGlobals());

describe('i18n init', () => {
	it('restores a saved supported locale', async () => {
		localStorage.setItem(STORAGE_KEY, 'tr');
		const { i18n } = await freshI18n();

		i18n.init();

		expect(i18n.locale).toBe('tr');
		expect(i18n.t('nav.dashboard')).toBe('Panel');
	});

	it('keeps English for an unsupported saved value', async () => {
		localStorage.setItem(STORAGE_KEY, 'de');
		const { i18n } = await freshI18n();

		i18n.init();

		expect(i18n.locale).toBe('en');
	});

	it('does not write a locale merely by initialising', async () => {
		const { i18n } = await freshI18n();
		i18n.init();
		expect(localStorage.getItem(STORAGE_KEY)).toBeNull();
	});

	it('updates the document language when the visitor switches', async () => {
		const { i18n } = await freshI18n();
		i18n.setLocale('tr');
		expect(document.documentElement.lang).toBe('tr');
	});
});
