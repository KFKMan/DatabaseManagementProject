import { beforeEach, describe, expect, it } from 'vitest';
import { lockScroll } from './scroll-lock';

beforeEach(() => {
	document.body.style.overflow = '';
});

describe('lockScroll', () => {
	it('keeps the page locked until every overlay releases its lock', () => {
		document.body.style.overflow = 'auto';
		const releaseDrawer = lockScroll();
		const releaseModal = lockScroll();

		expect(document.body.style.overflow).toBe('hidden');

		releaseDrawer();
		expect(document.body.style.overflow).toBe('hidden');

		releaseModal();
		expect(document.body.style.overflow).toBe('auto');
	});

	it('restores the previous overflow, not an empty string', () => {
		document.body.style.overflow = 'scroll';
		const release = lockScroll();
		release();
		expect(document.body.style.overflow).toBe('scroll');
	});

	it('treats a double release as a no-op', () => {
		const release = lockScroll();
		release();
		release();
		expect(document.body.style.overflow).toBe('');
	});

	it('locks again after a full release', () => {
		const first = lockScroll();
		first();
		const second = lockScroll();
		expect(document.body.style.overflow).toBe('hidden');
		second();
		expect(document.body.style.overflow).toBe('');
	});
});
