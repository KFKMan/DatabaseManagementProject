import { describe, expect, it } from 'vitest';
import { lockScroll } from './scroll-lock';

describe('lockScroll without a document', () => {
	it('returns a harmless release function during SSR', () => {
		expect(typeof document).toBe('undefined');
		const release = lockScroll();
		expect(() => release()).not.toThrow();
	});
});
