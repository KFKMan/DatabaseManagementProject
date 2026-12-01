import { beforeEach, describe, expect, it } from 'vitest';
import { consent, CONSENT_VERSION, readRaw, writeRaw } from './consent.svelte';
import { i18n } from './i18n.svelte';

const STORAGE_KEY = 'techmart.consent';
const LOCALE_KEY = 'techmart.locale';

beforeEach(() => consent.reset());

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
		consent.reset();
		expect(readRaw(STORAGE_KEY)).toBeNull();
		expect(readRaw(LOCALE_KEY)).toBeNull();
		expect(consent.record).toBeNull();
	});
});
