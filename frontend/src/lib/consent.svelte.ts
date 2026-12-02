/**
 * Cookie consent — a small, honest consent store.
 *
 * The application only ever writes two kinds of client-side data:
 *
 *   * `techmart.consent`       — the decision itself (strictly necessary, so it
 *                                is always allowed, otherwise the banner would
 *                                forget the answer on every reload);
 *   * `techmart.theme`         — the explicit light/dark/auto display choice
 *                                (strictly necessary: it is a functional UI
 *                                preference, not tracking);
 *   * `techmart.locale`        — the chosen interface language (functional).
 *
 * Nothing else is stored and no third-party script is loaded, so the banner
 * has exactly two categories: `necessary` (locked on) and `preferences`
 * (opt-in). `allows()` is the single gate every optional writer consults
 * before touching local storage.
 */

export type ConsentCategory = 'necessary' | 'preferences';

export type ConsentChoices = Record<Exclude<ConsentCategory, 'necessary'>, boolean>;

export const CONSENT_VERSION = 1;

const STORAGE_KEY = 'techmart.consent';

/** A decision plus the schema version, so a future change re-asks once. */
export interface ConsentRecord extends ConsentChoices {
	version: number;
	decidedAt: string;
}

/**
 * `localStorage` is unavailable during SSR, in Node unit tests and when the
 * browser blocks storage, so fall back to a process-local map. The store then
 * behaves identically for the lifetime of the tab.
 */
const memory: Record<string, string> = Object.create(null);

function readRaw(key: string): string | null {
	try {
		return globalThis.localStorage?.getItem(key) ?? memory[key] ?? null;
	} catch {
		return memory[key] ?? null;
	}
}

function writeRaw(key: string, value: string): void {
	memory[key] = value;
	try {
		globalThis.localStorage?.setItem(key, value);
	} catch {
		// Storage full or blocked — the in-memory copy still works.
	}
}

export function removeRaw(key: string): void {
	delete memory[key];
	try {
		globalThis.localStorage?.removeItem(key);
	} catch {
		// Ignore: nothing else to clean up.
	}
}

export { readRaw, writeRaw };

class ConsentStore {
	/** The saved decision, or `null` while the visitor has not answered yet. */
	record = $state<ConsentRecord | null>(null);
	/** Whether the banner (or its settings panel) is on screen. */
	open = $state(false);
	/** Which panel the banner shows: the short prompt or the category list. */
	detailed = $state(false);

	/** Read the saved decision; the banner opens only when there is none. */
	init(): void {
		this.record = this.#load();
		this.open = this.record === null;
	}

	/** True when the visitor allowed optional storage for this category. */
	allows(category: ConsentCategory): boolean {
		if (category === 'necessary') return true;
		return this.record?.preferences === true;
	}

	/** "Accept all" — every optional category on. */
	acceptAll(): void {
		this.#save({ preferences: true });
	}

	/** "Reject optional" — only the necessary storage stays. */
	rejectOptional(): void {
		this.#save({ preferences: false });
	}

	/** Save the switches from the settings panel. */
	save(choices: ConsentChoices): void {
		this.#save({ preferences: choices.preferences });
	}

	/** Re-open the banner from the footer ("Cookie settings"). */
	reopen(): void {
		this.detailed = this.record !== null;
		this.open = true;
	}

	/** Dismiss the panel without changing the stored decision. */
	close(): void {
		if (this.record === null) return;
		this.open = false;
		this.detailed = false;
	}

	/** Forget the decision — this is what a "reset" link in settings uses. */
	reset(): void {
		removeRaw(STORAGE_KEY);
		removeRaw('techmart.locale');
		removeRaw('techmart.table');
		removeRaw('techmart.theme');
		this.record = null;
		this.detailed = false;
		this.open = true;
	}

	#save(choices: ConsentChoices): void {
		const record: ConsentRecord = {
			version: CONSENT_VERSION,
			preferences: choices.preferences,
			decidedAt: new Date().toISOString()
		};
		this.record = record;
		writeRaw(STORAGE_KEY, JSON.stringify(record));
		// Withdrawing consent must actually revoke the optional data too.
		if (!record.preferences) {
			removeRaw('techmart.locale');
			removeRaw('techmart.table');
		}
		this.open = false;
		this.detailed = false;
	}

	#load(): ConsentRecord | null {
		const raw = readRaw(STORAGE_KEY);
		if (!raw) return null;
		try {
			const parsed = JSON.parse(raw) as Partial<ConsentRecord>;
			if (parsed.version !== CONSENT_VERSION) return null;
			return {
				version: CONSENT_VERSION,
				preferences: parsed.preferences === true,
				decidedAt:
					typeof parsed.decidedAt === 'string' ? parsed.decidedAt : new Date().toISOString()
			};
		} catch {
			// A corrupted value must not lock the visitor out of the banner.
			return null;
		}
	}
}

export const consent = new ConsentStore();
