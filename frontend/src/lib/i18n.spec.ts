import { afterEach, describe, expect, it } from 'vitest';
import { en, i18n } from './i18n.svelte';

afterEach(() => i18n.setLocale('en'));

describe('i18n', () => {
	it('translates and interpolates placeholders', () => {
		expect(i18n.t('common.showing', { from: 1, to: 10, total: 25 })).toBe('Showing 1–10 of 25');
	});

	it('supports double-brace placeholders used in longer sentences', () => {
		const message = i18n.t('products.deleteMessage', { name: 'Milk 1L' });
		expect(message).toContain('"Milk 1L"');
		expect(message).not.toContain('{{');
	});

	it('switches the entire UI to Turkish', () => {
		expect(i18n.t('nav.dashboard')).toBe('Dashboard');
		i18n.setLocale('tr');
		expect(i18n.t('nav.dashboard')).toBe('Panel');
		expect(i18n.t('common.showing', { from: 1, to: 10, total: 25 })).toBe('25 kayıttan 1–10 arası');
	});

	it('returns raw server messages that are not translation keys', () => {
		expect(i18n.message('Category does not exist')).toBe('Category does not exist');
	});

	it('translates a key passed through the message helper', () => {
		expect(i18n.message('common.showing', { from: 1, to: 2, total: 3 })).toBe('Showing 1–2 of 3');
	});

	it('init is a no-op during SSR', () => {
		// Node has no browser flag, so the store must not touch storage.
		i18n.init();
		expect(i18n.locale).toBe('en');
	});

	it('leaves an untranslated server sentence untouched', () => {
		expect(i18n.message('Something unexpected happened')).toBe('Something unexpected happened');
	});

	it('keeps the Turkish dictionary complete (every English key resolves)', () => {
		i18n.setLocale('tr');
		for (const key of Object.keys(en) as (keyof typeof en)[]) {
			expect(i18n.t(key), key).not.toBe('');
		}
	});
});
