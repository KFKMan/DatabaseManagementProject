import { describe, expect, it } from 'vitest';
import { en, i18n, tr, type TranslationKey } from './i18n.svelte';
import { ORDER_STATUSES } from './types';

describe('ORDER_STATUSES', () => {
	it('lists the lifecycle in the order the backend expects', () => {
		expect(ORDER_STATUSES).toEqual(['PENDING', 'PAID', 'SHIPPED', 'DELIVERED', 'CANCELLED']);
	});

	it('has a distinct English label for every status', () => {
		const labels = ORDER_STATUSES.map((status) => i18n.t(`status.${status}` as TranslationKey));
		expect(new Set(labels).size).toBe(ORDER_STATUSES.length);
		expect(labels).toEqual(['Pending', 'Paid', 'Shipped', 'Delivered', 'Cancelled']);
	});

	it('labels every status in both dictionaries', () => {
		for (const status of ORDER_STATUSES) {
			const key = `status.${status}` as TranslationKey;
			expect(en[key], key).toBeTruthy();
			expect(tr[key], key).toBeTruthy();
		}
	});
});
