/**
 * Colour-scheme preference. Three modes are offered: light, dark and auto
 * (follow the operating system). The choice is persisted only while the
 * visitor allows the `preferences` cookie — mirroring the language store —
 * so a first-time visitor never leaves anything in storage.
 *
 * The FOUC-prevention script in `app.html` applies the class before the
 * first paint; this store takes over after hydration and keeps the document
 * in sync with mode changes and OS switches while the tab is open.
 */
import { browser } from '$app/env';
import { consent, readRaw, writeRaw } from './consent.svelte';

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

	/** Switch mode. Persisted only with the visitor's consent. */
	setMode(mode: ThemeMode): void {
		this.mode = mode;
		if (consent.allows('preferences')) writeRaw(STORAGE_KEY, mode);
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
