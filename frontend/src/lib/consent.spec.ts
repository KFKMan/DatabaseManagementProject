import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { consent, CONSENT_VERSION, readRaw, removeRaw, writeRaw } from './consent.svelte';
import { i18n } from './i18n.svelte';

const STORAGE_KEY = 'techmart.consent';
const LOCALE_KEY = 'techmart.locale';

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

beforeEach(() => {
	vi.stubGlobal('localStorage', memoryStorage());
	consent.reset();
});
afterEach(() => vi.unstubAllGlobals());

describe('consent store', () => {
	it('opens the banner while no decision is stored', () => {
		consent.reset();
		expect(consent.open).toBe(true);
		expect(consent.record).toBeNull();
	});

	it('keeps necessary storage always available', () => {
		consent.rejectOptional();
		expect(consent.allows('necessary')).toBe(true);
		expect(consent.allows('preferences')).toBe(false);
	});

	it('accepts everything and closes the banner', () => {
		consent.acceptAll();
		expect(consent.allows('preferences')).toBe(true);
		expect(consent.open).toBe(false);
		expect(JSON.parse(readRaw(STORAGE_KEY) ?? '{}')).toMatchObject({
			version: CONSENT_VERSION,
			preferences: true
		});
	});

	it('stores only the categories the visitor switched on', () => {
		consent.save({ preferences: false });
		expect(consent.allows('preferences')).toBe(false);
		expect(consent.record?.preferences).toBe(false);
	});

	it('restores a saved decision after a reload', () => {
		consent.acceptAll();
		consent.record = null;
		consent.init();
		expect(consent.allows('preferences')).toBe(true);
		expect(consent.open).toBe(false);
	});

	it('re-asks when the stored version is outdated', () => {
		writeRaw(STORAGE_KEY, JSON.stringify({ version: CONSENT_VERSION + 1, preferences: true }));
		consent.init();
		expect(consent.record).toBeNull();
		expect(consent.open).toBe(true);
	});

	it('survives a corrupted value instead of staying hidden', () => {
		writeRaw(STORAGE_KEY, '{not json');
		consent.init();
		expect(consent.open).toBe(true);
	});

	it('revokes the stored language when preferences are withdrawn', () => {
		consent.acceptAll();
		i18n.setLocale('tr');
		expect(readRaw(LOCALE_KEY)).toBe('tr');

		consent.rejectOptional();
		expect(readRaw(LOCALE_KEY)).toBeNull();
	});

	it('reopens the settings panel from the footer', () => {
		consent.acceptAll();
		expect(consent.open).toBe(false);
		consent.reopen();
		expect(consent.open).toBe(true);
		expect(consent.detailed).toBe(true);
	});

	it('forgets everything on reset', () => {
		consent.acceptAll();
		i18n.setLocale('tr');
		writeRaw('techmart.table', '{"pageSize":25}');
		consent.reset();
		expect(readRaw(STORAGE_KEY)).toBeNull();
		expect(readRaw(LOCALE_KEY)).toBeNull();
		expect(readRaw('techmart.table')).toBeNull();
		expect(consent.record).toBeNull();
	});

	it('repairs a missing decision timestamp and a missing preference flag', () => {
		writeRaw(STORAGE_KEY, JSON.stringify({ version: CONSENT_VERSION }));
		consent.init();

		expect(consent.record?.preferences).toBe(false);
		expect(Number.isNaN(Date.parse(consent.record?.decidedAt ?? ''))).toBe(false);
	});

	it('keeps a stored timestamp instead of replacing it', () => {
		const decidedAt = '2026-05-01T10:00:00.000Z';
		writeRaw(
			STORAGE_KEY,
			JSON.stringify({ version: CONSENT_VERSION, preferences: true, decidedAt })
		);
		consent.init();
		expect(consent.record?.decidedAt).toBe(decidedAt);
	});

	it('does not close a banner that has no decision yet', () => {
		consent.reset();
		consent.close();
		expect(consent.open).toBe(true);
	});

	it('closes the panel without forgetting the decision', () => {
		consent.acceptAll();
		consent.reopen();
		expect(consent.open).toBe(true);
		consent.close();
		expect(consent.open).toBe(false);
		expect(consent.detailed).toBe(false);
		expect(consent.allows('preferences')).toBe(true);
	});

	it('reopens the short prompt when nothing has been decided', () => {
		consent.reset();
		consent.reopen();
		expect(consent.open).toBe(true);
		expect(consent.detailed).toBe(false);
	});
});

describe('storage fallback', () => {
	it('keeps working when localStorage throws', () => {
		removeRaw('techmart.test.throwing');
		vi.stubGlobal('localStorage', {
			getItem: () => {
				throw new Error('blocked');
			},
			setItem: () => {
				throw new Error('blocked');
			},
			removeItem: () => {
				throw new Error('blocked');
			}
		});

		expect(() => writeRaw('techmart.test.throwing', 'kept')).not.toThrow();
		expect(readRaw('techmart.test.throwing')).toBe('kept');
		removeRaw('techmart.test.throwing');
		expect(readRaw('techmart.test.throwing')).toBeNull();
	});

	it('falls back to memory when localStorage does not exist', () => {
		removeRaw('techmart.test.memory');
		vi.stubGlobal('localStorage', undefined);

		writeRaw('techmart.test.memory', 'value');
		expect(readRaw('techmart.test.memory')).toBe('value');
		removeRaw('techmart.test.memory');
		expect(readRaw('techmart.test.memory')).toBeNull();
	});
});
