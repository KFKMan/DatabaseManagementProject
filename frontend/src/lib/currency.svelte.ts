/**
 * Currency metadata, loaded **once** from `/api/currencies`.
 *
 * The API returns every amount as an integer count of minor units; this store
 * supplies the matching scale and ISO code so the UI can format aggregate
 * amounts (revenue, customer spend) without hard-coding "2 decimals for TRY".
 * Rows that carry their own `currency` + `minor_unit` (products, orders) use
 * those instead — see `formatMoney`.
 */
import { api, problemMessage } from './api';
import { DEFAULT_CURRENCY, type MoneyMeta } from './format';
import type { Currency } from './types';

class CurrencyStore {
	/** Every ISO-4217 row the API knows about. */
	list = $state<Currency[]>([]);
	/** The store's bookkeeping currency (the `is_base` row). */
	base = $state<Currency>(DEFAULT_CURRENCY);
	loaded = $state(false);
	#pending: Promise<void> | null = null;

	/** Fetch once; concurrent callers share the same request. */
	load(): Promise<void> {
		if (this.loaded) return Promise.resolve();
		this.#pending ??= this.#fetch();
		return this.#pending;
	}

	async #fetch(): Promise<void> {
		try {
			const rows = await api.currencies();
			this.list = rows;
			const base = rows.find((row) => row.is_base) ?? rows[0];
			if (base) this.base = base;
			this.loaded = true;
		} catch (cause) {
			// A missing currency table must not blank out the whole page: the
			// fallback (TRY, 2 decimals) keeps every amount readable.
			console.warn(`Could not load currencies: ${problemMessage(cause)}`);
		} finally {
			this.#pending = null;
		}
	}

	/** Money metadata of the base currency, ready for `formatMoney`. */
	meta(): MoneyMeta {
		return { currency: this.base.code, minor_unit: this.base.minor_unit };
	}
}

export const currency = new CurrencyStore();
