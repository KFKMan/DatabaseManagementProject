import { describe, expect, it } from 'vitest';
import {
	formatDate,
	formatDateTime,
	formatMoney,
	formatMoneyInput,
	formatNumber,
	moneyMeta,
	parseMoneyInput
} from './format';

const TRY = { currency: 'TRY', minor_unit: 2 };

describe('parseMoneyInput', () => {
	it('converts typed decimals into exact integer minor units', () => {
		expect(parseMoneyInput('24.99', 2)).toBe(2499);
		expect(parseMoneyInput(' 1234.5 ', 2)).toBe(123450);
		expect(parseMoneyInput('0.05', 2)).toBe(5);
		expect(parseMoneyInput('7', 2)).toBe(700);
	});

	it('rejects broken or over-precise amounts', () => {
		expect(parseMoneyInput('24.999', 2)).toBeNull();
		expect(parseMoneyInput('abc', 2)).toBeNull();
		expect(parseMoneyInput('', 2)).toBeNull();
		expect(parseMoneyInput('-5', 2)).toBeNull();
		expect(parseMoneyInput('1234567890', 2)).toBeNull();
	});

	it('respects a currency with no minor unit', () => {
		expect(parseMoneyInput('1250', 0)).toBe(1250);
		expect(parseMoneyInput('12.5', 0)).toBeNull();
	});
});

describe('formatMoneyInput', () => {
	it('renders minor units back into an exact input value', () => {
		expect(formatMoneyInput(2499, 2)).toBe('24.99');
		expect(formatMoneyInput(5, 2)).toBe('0.05');
		expect(formatMoneyInput(1250, 0)).toBe('1250');
	});

	it('keeps the sign and drops sub-unit noise', () => {
		expect(formatMoneyInput(-2499, 2)).toBe('-24.99');
		expect(formatMoneyInput(-1250, 0)).toBe('-1250');
		expect(formatMoneyInput(12.9, 0)).toBe('12');
	});
});

describe('money metadata', () => {
	it('copies only the fields formatting needs', () => {
		const apiRow = { currency: 'USD', minor_unit: 2, id: 7, name: 'Dollar' };
		expect(moneyMeta(apiRow)).toEqual({ currency: 'USD', minor_unit: 2 });
	});

	it('renders missing or non-finite amounts as zero', () => {
		expect(formatMoney(null, TRY, 'en')).toMatch(/0\.00/);
		expect(formatMoney(undefined, TRY, 'en')).toMatch(/0\.00/);
		expect(formatMoney(Number.NaN, TRY, 'en')).toMatch(/0\.00/);
	});
});

describe('locale formatting', () => {
	it('formats integer minor units in both supported locales', () => {
		expect(formatMoney(123450, TRY, 'en')).toMatch(/1,234\.50/);
		expect(formatMoney(123450, TRY, 'tr')).toMatch(/1\.234,50/);
	});

	it('uses the scale that comes with the amount', () => {
		expect(formatMoney(1250, { currency: 'JPY', minor_unit: 0 }, 'en')).toMatch(/1,250/);
	});

	it('formats counts with locale separators', () => {
		expect(formatNumber(1234, 'en')).toBe('1,234');
		expect(formatNumber(1234, 'tr')).toBe('1.234');
	});

	it('formats UTC timestamps and keeps invalid input untouched', () => {
		expect(formatDateTime('2026-06-15T12:00:00', 'en')).toContain('2026');
		expect(formatDate('2026-06-15T12:00:00', 'en')).toContain('2026');
		expect(formatDate('not-a-date', 'en')).toBe('not-a-date');
		expect(formatDateTime('not-a-date', 'en')).toBe('not-a-date');
	});

	it('accepts timestamps that already carry a time zone', () => {
		expect(formatDate('2026-06-15T12:00:00Z', 'en')).toContain('2026');
		expect(formatDate('2026-06-15T12:00:00+03:00', 'tr')).toContain('2026');
	});
});
