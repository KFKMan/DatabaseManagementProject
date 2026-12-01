/**
 * Tiny reactive i18n layer. English is the source of truth: the `tr`
 * dictionary is typed as `Record<TranslationKey, string>`, so a missing or
 * misspelled Turkish key is a compile-time error, not a stray English label.
 * The `{placeholders}` in each message are extracted at the type level, so
 * `t('dashboard.stockLeft', { count: 3 })` type-checks while
 * `t('dashboard.stockLeft')` or `t('common.save', { count: 3 })` do not.
 */
import { browser } from '$app/env';
import { consent, readRaw, writeRaw } from './consent.svelte';
import { en, type TranslationKey } from './i18n/en';
import { tr } from './i18n/tr';

export { en, tr };
export type { TranslationKey };

/** Every `{name}` placeholder that appears in a message string. */
type PlaceholderKeys<S extends string> = S extends `${string}{${infer P}}${infer Rest}`
	? P | PlaceholderKeys<Rest>
	: never;

/** Placeholders of one key, e.g. `'from' | 'to' | 'total'`. */
export type ParamsOf<K extends TranslationKey> = PlaceholderKeys<(typeof en)[K]>;

/** `t()` arguments: none when the message has no placeholders, exact params
 * when it does. */
type ArgsOf<K extends TranslationKey> = [ParamsOf<K>] extends [never]
	? [params?: undefined]
	: [params: Record<ParamsOf<K>, string | number>];

export type Locale = 'en' | 'tr';

export const LOCALES: { code: Locale; label: string; short: string }[] = [
	{ code: 'en', label: 'English', short: 'EN' },
	{ code: 'tr', label: 'Türkçe', short: 'TR' }
];

const STORAGE_KEY = 'techmart.locale';

class I18nStore {
	locale = $state<Locale>('en');

	/** Restore the saved language on the client (never during SSR). */
	init(): void {
		if (!browser) return;
		// Reading is harmless, but only consenting visitors can have a value.
		const saved = readRaw(STORAGE_KEY);
		if (saved === 'en' || saved === 'tr') this.locale = saved;
	}

	/**
	 * Switch language. The choice is persisted only while the visitor allows
	 * the `preferences` cookie; otherwise it lives for the current page.
	 */
	setLocale(locale: Locale): void {
		this.locale = locale;
		if (typeof document !== 'undefined') document.documentElement.lang = locale;
		if (consent.allows('preferences')) writeRaw(STORAGE_KEY, locale);
	}

	/**
	 * Translate a key. `{placeholders}` are typed: a message that declares
	 * `{count}` *requires* `{ count: … }`, and a message without placeholders
	 * rejects extra params — both are compile errors, not runtime surprises.
	 */
	t<K extends TranslationKey>(
		key: K,
		// A *literal* key gets exactly its own placeholders. A widened type
		// (`TranslationKey`, e.g. a nav label) cannot know them, so it accepts
		// an optional generic record — without weakening literal calls.
		...args: [TranslationKey] extends [K] ? [params?: Record<string, string | number>] : ArgsOf<K>
	): string {
		const params = args[0] as Record<string, string | number> | undefined;
		return this.#interpolate(key, params);
	}

	/** Translate a key that might be an untranslated server message. */
	message(key: TranslationKey | string, params?: Record<string, string | number>): string {
		if (key in en) return this.#interpolate(key as TranslationKey, params);
		return key;
	}

	#interpolate(key: TranslationKey, params?: Record<string, string | number>): string {
		const dictionary = this.locale === 'tr' ? tr : en;
		let text: string = dictionary[key] ?? en[key];
		for (const [name, value] of Object.entries(params ?? {})) {
			text = text.replaceAll(`{${name}}`, String(value));
		}
		return text;
	}
}

export const i18n = new I18nStore();
