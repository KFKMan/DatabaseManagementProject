import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { TOAST_DURATION_MS } from './constants';
import { toasts } from './toast.svelte';

beforeEach(() => {
	vi.useFakeTimers();
	while (toasts.items.length) toasts.dismiss(toasts.items[0].id);
});

afterEach(() => vi.useRealTimers());

describe('toast store', () => {
	it('pushes a toast with a unique id and auto-dismisses after 5s', () => {
		const id = toasts.push('success', 'Saved');
		expect(toasts.items).toHaveLength(1);
		expect(toasts.items[0]).toMatchObject({ id, kind: 'success', message: 'Saved' });

		// Just before the deadline it is still on screen, then it disappears.
		vi.advanceTimersByTime(TOAST_DURATION_MS - 1);
		expect(toasts.items).toHaveLength(1);
		vi.advanceTimersByTime(1);
		expect(toasts.items).toHaveLength(0);
	});

	it('dismisses on demand and keeps unrelated toasts', () => {
		const a = toasts.push('error', 'A');
		const b = toasts.push('info', 'B');
		toasts.dismiss(a);
		expect(toasts.items).toEqual([expect.objectContaining({ id: b, kind: 'info' })]);
	});

	it('exposes convenience shorthands', () => {
		toasts.success('ok');
		toasts.error('nope');
		toasts.info('note');
		expect(toasts.items.map((t) => t.kind)).toEqual(['success', 'error', 'info']);
	});

	it('reuses ids after all toasts are dismissed', () => {
		const first = toasts.push('info', 'x');
		toasts.dismiss(first);
		const second = toasts.push('info', 'y');
		expect(second).toBe(first + 1);
	});
});
