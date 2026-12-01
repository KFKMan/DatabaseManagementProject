import type { Locale } from './i18n.svelte';
import type { Currency } from './types';

const INTL_LOCALE: Record<Locale, string> = { en: 'en-US', tr: 'tr-TR' };

/** Fallback before `/api/currencies` has loaded (the store's base currency). */
export const DEFAULT_CURRENCY: Currency = {
	code: 'TRY',
	name: 'Turkish Lira',
	symbol: '₺',
	minor_unit: 2,
	is_base: true
};

/** The two pieces every API money value carries next to its integer amount. */
export interface MoneyMeta {
	currency: string;
	minor_unit: number;
}

/** Read the money metadata straight off an API row. */
export function moneyMeta(row: { currency: string; minor_unit: number }): MoneyMeta {
	return { currency: row.currency, minor_unit: row.minor_unit };
}

/**
 * Render an integer amount of minor units (2150 + TRY/2 → "₺21.50").
 *
 * The division by `10 ** minor_unit` happens here and nowhere else, purely for
 * display: 9 999 999 900 is far below `Number.MAX_SAFE_INTEGER`, and Intl
 * rounds to the currency's own number of decimals. All arithmetic and storage
 * stay integers.
 */
export function formatMoney(
	amountMinor: number | null | undefined,
	meta: MoneyMeta = { currency: DEFAULT_CURRENCY.code, minor_unit: DEFAULT_CURRENCY.minor_unit },
	locale: Locale = 'en'
): string {
	const amount = Number.isFinite(amountMinor) ? (amountMinor as number) : 0;
	const major = amount / 10 ** meta.minor_unit;
	return new Intl.NumberFormat(INTL_LOCALE[locale], {
		style: 'currency',
		currency: meta.currency,
		currencyDisplay: 'narrowSymbol',
		minimumFractionDigits: meta.minor_unit,
		maximumFractionDigits: meta.minor_unit
	}).format(major);
}

/** Pre-fill a form input with the exact decimal value (no float round-trip). */
export function formatMoneyInput(amountMinor: number, minorUnit: number): string {
	const sign = amountMinor < 0 ? '-' : '';
	const abs = Math.abs(Math.trunc(amountMinor));
	if (minorUnit === 0) return `${sign}${abs}`;
	const scale = 10 ** minorUnit;
	const whole = Math.floor(abs / scale);
	const fraction = String(abs % scale).padStart(minorUnit, '0');
	return `${sign}${whole}.${fraction}`;
}

/**
 * Parse a typed decimal ("24.99") into integer minor units (2499) using
 * integer arithmetic only. Returns `null` when the text is not a valid amount
 * for the given currency scale, so callers can show `validation.priceInvalid`.
 */
export function parseMoneyInput(input: string, minorUnit: number): number | null {
	const trimmed = input.trim();
	const pattern = new RegExp(`^(\\d{1,9})(?:\\.(\\d{1,${Math.max(minorUnit, 1)}}))?$`);
	const match = pattern.exec(trimmed);
	if (!match) return null;
	const [, whole = '0', fraction = ''] = match;
	if (fraction.length > minorUnit) return null;
	const scale = 10 ** minorUnit;
	const minor = Number(whole) * scale + Number(fraction.padEnd(minorUnit, '0') || '0');
	return Number.isSafeInteger(minor) ? minor : null;
}

export function formatNumber(value: number, locale: Locale = 'en'): string {
	return new Intl.NumberFormat(INTL_LOCALE[locale]).format(value);
}

/**
 * The API sends naive UTC timestamps (`2026-11-12T08:15:00`). Adding `Z`
 * makes the browser render them in the viewer's own time zone.
 */
function parseTimestamp(value: string): Date {
	const hasZone = /(Z|[+-]\d{2}:?\d{2})$/.test(value);
	return new Date(hasZone ? value : `${value}Z`);
}

export function formatDate(value: string, locale: Locale = 'en'): string {
	const date = parseTimestamp(value);
	if (Number.isNaN(date.getTime())) return value;
	return new Intl.DateTimeFormat(INTL_LOCALE[locale], {
		day: '2-digit',
		month: 'short',
		year: 'numeric'
	}).format(date);
}

export function formatDateTime(value: string, locale: Locale = 'en'): string {
	const date = parseTimestamp(value);
	if (Number.isNaN(date.getTime())) return value;
	return new Intl.DateTimeFormat(INTL_LOCALE[locale], {
		day: '2-digit',
		month: 'short',
		year: 'numeric',
		hour: '2-digit',
		minute: '2-digit'
	}).format(date);
}
