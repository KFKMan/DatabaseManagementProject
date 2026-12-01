/**
 * Table preferences shared by every list page: how many rows a page holds and
 * how tightly they are packed. Stored only when the visitor allowed the
 * "preferences" storage category, otherwise they live for the session.
 */
import { consent, readRaw, writeRaw } from './consent.svelte';

export type Density = 'comfortable' | 'compact';

export const PAGE_SIZES = [10, 25, 50] as const;
export const DEFAULT_PAGE_SIZE = 10;

const STORAGE_KEY = 'techmart.table';

interface StoredPrefs {
	pageSize: number;
	density: Density;
}

class TablePrefs {
	pageSize = $state<number>(DEFAULT_PAGE_SIZE);
	density = $state<Density>('comfortable');
	#ready = false;

	/** Read the saved preferences once per session. */
	init(): void {
		if (this.#ready) return;
		this.#ready = true;
		const raw = readRaw(STORAGE_KEY);
		if (!raw) return;
		try {
			const parsed = JSON.parse(raw) as Partial<StoredPrefs>;
			if (PAGE_SIZES.includes(parsed.pageSize as (typeof PAGE_SIZES)[number])) {
				this.pageSize = parsed.pageSize as number;
			}
			if (parsed.density === 'compact') this.density = 'compact';
		} catch {
			// A corrupted value simply falls back to the defaults.
		}
	}

	setPageSize(size: number): void {
		if (!PAGE_SIZES.includes(size as (typeof PAGE_SIZES)[number])) return;
		this.pageSize = size;
		this.#save();
	}

	setDensity(density: Density): void {
		this.density = density;
		this.#save();
	}

	#save(): void {
		if (!consent.allows('preferences')) return;
		const value: StoredPrefs = { pageSize: this.pageSize, density: this.density };
		writeRaw(STORAGE_KEY, JSON.stringify(value));
	}
}

export const tablePrefs = new TablePrefs();
