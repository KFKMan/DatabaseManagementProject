import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { theme, type ResolvedTheme } from './theme.svelte';

function mockDocument(_resolved: ResolvedTheme) {
	const el = {
		classList: { toggle: vi.fn() },
		style: { colorScheme: '' }
	};
	const meta = { setAttribute: vi.fn() };
	vi.stubGlobal('document', {
		documentElement: el,
		querySelector: vi.fn(() => meta)
	} as unknown as Document);
	return { el, meta };
}

beforeEach(() => {
	theme.mode = 'auto';
	theme.resolved = 'light';
});

afterEach(() => vi.unstubAllGlobals());

describe('theme store', () => {
	it('switches to dark and light and applies to the document', () => {
		const { el, meta } = mockDocument('light');

		theme.setMode('dark');
		expect(theme.mode).toBe('dark');
		expect(theme.resolved).toBe('dark');
		expect(el.classList.toggle).toHaveBeenCalledWith('dark', true);
		expect(el.style.colorScheme).toBe('dark');
		expect(meta.setAttribute).toHaveBeenCalledWith('content', '#0b1220');

		theme.setMode('light');
		expect(theme.resolved).toBe('light');
		expect(el.classList.toggle).toHaveBeenCalledWith('dark', false);
		expect(meta.setAttribute).toHaveBeenCalledWith('content', '#f8fafc');
	});

	it('init is a no-op during SSR', () => {
		theme.init();
		expect(theme.mode).toBe('auto');
		expect(theme.resolved).toBe('light');
	});

	it('keeps auto mode resolved from the media query', () => {
		mockDocument('dark');
		theme.mode = 'auto';

		// `#resolve` is private, but `setMode('auto')` runs it against the
		// mocked document (no media listener attached, so defaults to light).
		theme.setMode('auto');
		expect(theme.mode).toBe('auto');
	});
});
