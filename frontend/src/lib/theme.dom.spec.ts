import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

// The store guards on SvelteKit's SSR flag; this file exercises the browser
// branch against happy-dom.
vi.mock('$app/env', () => ({ browser: true }));

const STORAGE_KEY = 'techmart.theme';

/** Deno's localStorage is process-wide; a private fake keeps test files apart. */
function memoryStorage(): Storage {
	const data = new Map<string, string>();
	return {
		get length() {
			return data.size;
		},
		clear: () => data.clear(),
		getItem: (key: string) => data.get(key) ?? null,
		key: (index: number) => [...data.keys()][index] ?? null,
		removeItem: (key: string) => data.delete(key),
		setItem: (key: string, value: string) => data.set(key, String(value))
	} as Storage;
}

let matches = false;
let listener: ((event: MediaQueryListEvent) => void) | undefined;

function stubMatchMedia() {
	const media = {
		get matches() {
			return matches;
		},
		media: '(prefers-color-scheme: dark)',
		onchange: null,
		addEventListener: (_type: string, callback: (event: MediaQueryListEvent) => void) => {
			listener = callback;
		},
		removeEventListener: vi.fn(),
		addListener: vi.fn(),
		removeListener: vi.fn(),
		dispatchEvent: vi.fn()
	};
	vi.stubGlobal(
		'matchMedia',
		vi.fn(() => media)
	);
	window.matchMedia = vi.fn(() => media) as unknown as typeof window.matchMedia;
	return media;
}

async function freshTheme() {
	vi.resetModules();
	const [{ theme }, { consent }] = await Promise.all([
		import('./theme.svelte'),
		import('./consent.svelte')
	]);
	return { theme, consent };
}

function metaContent(): string | null {
	return document.querySelector('meta[name="theme-color"]')?.getAttribute('content') ?? null;
}

beforeEach(() => {
	vi.stubGlobal('localStorage', memoryStorage());
	localStorage.clear();
	matches = false;
	listener = undefined;
	document.documentElement.className = '';
	document.documentElement.style.colorScheme = '';
	document.head.innerHTML = '<meta name="theme-color" content="#f8fafc">';
	stubMatchMedia();
});

afterEach(() => {
	vi.unstubAllGlobals();
	document.head.innerHTML = '';
});

describe('theme store in the browser', () => {
	it('restores a saved explicit mode and applies it to the document', async () => {
		localStorage.setItem(STORAGE_KEY, 'dark');
		const { theme } = await freshTheme();

		theme.init();

		expect(theme.mode).toBe('dark');
		expect(theme.resolved).toBe('dark');
		expect(document.documentElement.classList.contains('dark')).toBe(true);
		expect(document.documentElement.style.colorScheme).toBe('dark');
		expect(metaContent()).toBe('#0b1220');
	});

	it('resolves auto from the OS preference and follows live changes', async () => {
		matches = true;
		const { theme } = await freshTheme();

		theme.init();
		expect(theme.mode).toBe('auto');
		expect(theme.resolved).toBe('dark');

		matches = false;
		listener?.({ matches: false } as MediaQueryListEvent);
		expect(theme.resolved).toBe('light');
		expect(document.documentElement.classList.contains('dark')).toBe(false);
		expect(metaContent()).toBe('#f8fafc');

		// And back to dark when the OS switches again.
		matches = true;
		listener?.({ matches: true } as MediaQueryListEvent);
		expect(theme.resolved).toBe('dark');
		expect(metaContent()).toBe('#0b1220');
	});

	it('ignores an OS change once an explicit mode is selected', async () => {
		const { theme } = await freshTheme();
		theme.init();

		theme.setMode('light');
		matches = true;
		listener?.({ matches: true } as MediaQueryListEvent);

		expect(theme.resolved).toBe('light');
	});

	it('ignores an unknown saved value and falls back to auto', async () => {
		localStorage.setItem(STORAGE_KEY, 'sepia');
		const { theme } = await freshTheme();

		theme.init();
		expect(theme.mode).toBe('auto');
	});

	it('persists the explicit choice without waiting for preferences consent', async () => {
		const { theme, consent } = await freshTheme();

		// A display choice is functional, not tracking: it must survive a
		// reload even while the visitor has only allowed necessary storage.
		consent.rejectOptional();
		theme.setMode('dark');
		expect(localStorage.getItem(STORAGE_KEY)).toBe('dark');

		consent.acceptAll();
		theme.setMode('auto');
		expect(localStorage.getItem(STORAGE_KEY)).toBe('auto');
	});

	it('applies the theme even when the page has no theme-color meta tag', async () => {
		document.head.innerHTML = '';
		const { theme } = await freshTheme();

		expect(() => theme.init()).not.toThrow();
		expect(document.documentElement.style.colorScheme).toBe('light');
	});
});
