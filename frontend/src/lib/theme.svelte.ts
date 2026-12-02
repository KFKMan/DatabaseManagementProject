/**
 * Colour-scheme preference. Three modes are offered: light, dark and auto
 * (follow the operating system).
 *
 * Unlike the language and table preferences, the theme is always persisted:
 * it is the visitor's explicit display choice (no tracking, no identifier),
 * and without persistence the toggle would silently fall back to the OS
 * setting on every reload. The FOUC-prevention script in `app.html` reads the
 * same key before the first paint; this store takes over after hydration and
 * keeps the document in sync with mode changes and OS switches.
 */
import { browser } from '$app/env';
import { readRaw, writeRaw } from './consent.svelte';

export type ThemeMode = 'light' | 'dark' | 'auto';
export type ResolvedTheme = 'light' | 'dark';

export const THEME_MODES: { code: ThemeMode; icon: string; labelKey: string }[] = [
	{ code: 'light', icon: 'sun', labelKey: 'topbar.theme.light' },
	{ code: 'dark', icon: 'moon', labelKey: 'topbar.theme.dark' },
	{ code: 'auto', icon: 'monitor', labelKey: 'topbar.theme.auto' }
];

const STORAGE_KEY = 'techmart.theme';

class ThemeStore {
	mode = $state<ThemeMode>('auto');
	resolved = $state<ResolvedTheme>('light');

	#media: MediaQueryList | null = null;
	#onMediaChange = (event: MediaQueryListEvent) => {
		if (this.mode === 'auto') this.#apply(event.matches ? 'dark' : 'light');
	};

	/** Restore the saved mode and start tracking the OS preference. */
	init(): void {
		if (!browser) return;
		const saved = readRaw(STORAGE_KEY);
		if (saved === 'light' || saved === 'dark' || saved === 'auto') this.mode = saved;

		this.#media = window.matchMedia('(prefers-color-scheme: dark)');
		this.#media.addEventListener('change', this.#onMediaChange);
		this.#apply(this.#resolve());
	}

	/** Switch mode and remember it across reloads. */
	setMode(mode: ThemeMode): void {
		this.mode = mode;
		writeRaw(STORAGE_KEY, mode);
		this.#apply(this.#resolve());
	}

	#resolve(): ResolvedTheme {
		if (this.mode === 'auto') {
			return this.#media?.matches ? 'dark' : 'light';
		}
		return this.mode;
	}

	#apply(resolved: ResolvedTheme): void {
		this.resolved = resolved;
		const root = document.documentElement;
		root.classList.toggle('dark', resolved === 'dark');
		root.style.colorScheme = resolved;
		// Keep the browser chrome (address bar) in step with the page.
		document
			.querySelector('meta[name="theme-color"]')
			?.setAttribute('content', resolved === 'dark' ? '#0b1220' : '#f8fafc');
	}
}

export const theme = new ThemeStore();
