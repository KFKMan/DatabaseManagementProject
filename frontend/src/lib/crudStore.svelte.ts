/**
 * Shared CRUD state machine for list pages (products, customers, orders).
 *
 * Every list page repeats the same skeleton: load/search/sort/paginate a
 * collection, open a create/edit modal, validate and submit, delete one item,
 * bulk-delete selected items, track loading/error/selection.
 *
 * The store owns that skeleton. A page supplies the API calls, the form
 * definition, and the query/sort builders; the store owns state and
 * operations. Pages declare *what* their data looks like, not *how* a list
 * page behaves.
 */
import { SEARCH_DEBOUNCE_MS } from './constants';
import { describeProblem, fieldProblem } from './problems';
import { i18n } from './i18n.svelte';
import { toasts } from './toast.svelte';
import type { Page } from './types';

/** A page's create/edit form definition. */
export interface CrudForm<F, Item> {
	empty(): F;
	/** Copy a list row into editable form values (money included). */
	fromItem(item: Item): F;
	/** Empty object when valid, per-field messages otherwise. */
	validate(values: F): Partial<Record<string, string>>;
	/** Builds the API payload from a validated form (e.g. parsing money). */
	payload(values: F): unknown;
}

/** The API callbacks a page wires into the store. */
export interface CrudApi<Item, Query> {
	list(query: Query): Promise<Page<Item>>;
	create(payload: unknown): Promise<unknown>;
	update(id: number, payload: unknown): Promise<unknown>;
	remove(id: number): Promise<unknown>;
	/** Fresh row for the edit dialog; the table row is the fallback. */
	detail?(id: number): Promise<Item>;
	references?: () => Promise<void>;
}

/** Shared state and operations for one CRUD list page. */
export class CrudStore<Item, Query, Form> {
	// -------- list state --------
	items = $state<Item[]>([]);
	total = $state(0);
	currentPage = $state(1);
	loading = $state(true);
	error = $state<string | null>(null);
	search = $state('');
	sortDir = $state<'asc' | 'desc'>('asc');

	// -------- modal state --------
	modalOpen = $state(false);
	editing = $state<Item | null>(null);
	form = $state<Form>() as Form;
	fieldErrors = $state<Partial<Record<string, string>>>({});
	saving = $state(false);

	// -------- delete / bulk state --------
	deleteTarget = $state<Item | null>(null);
	deleting = $state(false);
	selected = $state<number[]>([]);
	bulkDeleteOpen = $state(false);
	bulkBusy = $state(false);

	/** Optional callback invoked when the user presses Mod+Enter with the
	 * modal open. Pages set this to trigger form submission from the
	 * keyboard. */
	onSubmitShortcut?: () => void;

	private loadToken = 0;
	private searchTimer: ReturnType<typeof setTimeout> | undefined;

	constructor(
		public formDef: CrudForm<Form, Item>,
		public api: CrudApi<Item, Query>,
		/** Builds the list query from current store state. */
		public buildQuery: () => Query,
		/** Computes the API sort key from current sort state. */
		public sortKey: () => string
	) {
		this.form = this.formDef.empty();
	}

	// -------- derived --------

	get allSelected(): boolean {
		return this.items.length > 0 && this.selected.length === this.items.length;
	}

	get someSelected(): boolean {
		return this.selected.length > 0 && !this.allSelected;
	}

	// -------- lifecycle --------

	async load(): Promise<void> {
		const token = ++this.loadToken;
		this.loading = true;
		this.error = null;
		try {
			const result = await this.api.list(this.buildQuery());
			if (token !== this.loadToken) return;
			this.items = result.items;
			this.total = result.total;
			this.selected = [];
		} catch (cause) {
			if (token !== this.loadToken) return;
			this.error = describeProblem(cause);
		} finally {
			if (token === this.loadToken) this.loading = false;
		}
	}

	// -------- search / sort --------

	onSearchInput(): void {
		this.currentPage = 1;
		clearTimeout(this.searchTimer);
		this.searchTimer = setTimeout(() => this.load(), SEARCH_DEBOUNCE_MS);
	}

	toggleSort(field: string): void {
		if (field === this.currentSortField) {
			this.sortDir = this.sortDir === 'asc' ? 'desc' : 'asc';
		} else {
			this.currentSortField = field;
			this.sortDir = 'asc';
		}
		this.currentPage = 1;
		this.load();
	}

	clearSearch(): void {
		this.search = '';
		this.currentPage = 1;
		this.load();
	}

	/** Keyboard shortcuts: Escape closes the modal, Mod+Enter submits it. */
	handleKeydown(event: KeyboardEvent): void {
		if (event.key === 'Escape') {
			this.closeModal();
		}
		if ((event.metaKey || event.ctrlKey) && event.key === 'Enter' && this.modalOpen) {
			event.preventDefault();
			this.onSubmitShortcut?.();
		}
	}

	/** The sort field currently active (tracked separately from sortKey). */
	currentSortField = $state('');

	// -------- modal --------

	openCreate(): void {
		this.editing = null;
		this.form = this.formDef.empty();
		this.fieldErrors = {};
		this.modalOpen = true;
	}

	async openEdit(item: Item): Promise<void> {
		const id = this.itemId(item);
		this.editing = item;
		// The table row and the form do not share a shape (money is minor units
		// and inputs are strings), so the page supplies the mapping. Without
		// this the edit dialog would silently open blank.
		this.form = this.formDef.fromItem(item);
		this.fieldErrors = {};
		this.modalOpen = true;

		// The list row may be a page behind a recent change. Refresh it from
		// the detail endpoint when the page provides one, but never let a
		// failed refresh block editing: the row is still a valid snapshot.
		if (!this.api.detail) return;
		try {
			const fresh = await this.api.detail(id);
			if (this.modalOpen && this.editing && this.itemId(this.editing) === id) {
				this.editing = fresh;
				this.form = this.formDef.fromItem(fresh);
			}
		} catch {
			// Keep the row-backed form.
		}
	}

	closeModal(): void {
		if (this.saving) return;
		this.modalOpen = false;
	}

	async submit(
		event: SubmitEvent,
		onCreatedKey: () => string,
		onUpdatedKey: () => string
	): Promise<void> {
		event.preventDefault();
		const errors = this.formDef.validate(this.form);
		if (Object.keys(errors).length > 0) {
			this.fieldErrors = errors;
			toasts.error(i18n.t('validation.fixErrors'));
			return;
		}

		this.saving = true;
		this.fieldErrors = {};
		try {
			const payload = this.formDef.payload(this.form);
			if (this.editing) {
				await this.api.update(this.itemId(this.editing), payload);
				toasts.success(i18n.t(onUpdatedKey() as Parameters<typeof i18n.t>[0]));
			} else {
				await this.api.create(payload);
				toasts.success(i18n.t(onCreatedKey() as Parameters<typeof i18n.t>[0]));
			}
			this.modalOpen = false;
			await this.load();
			await this.api.references?.();
		} catch (cause) {
			const field = fieldProblem(cause);
			if (field) this.fieldErrors = { ...this.fieldErrors, [field.field]: field.message };
			toasts.error(describeProblem(cause));
		} finally {
			this.saving = false;
		}
	}

	private itemId(item: Item): number {
		return (item as unknown as { id: number }).id;
	}

	// -------- delete --------

	async confirmDelete(): Promise<void> {
		const item = this.deleteTarget;
		if (!item) return;
		this.deleting = true;
		try {
			await this.api.remove(this.itemId(item));
			this.deleteTarget = null;
			if (this.items.length === 1 && this.currentPage > 1) this.currentPage -= 1;
			await this.load();
		} catch (cause) {
			toasts.error(describeProblem(cause));
		} finally {
			this.deleting = false;
		}
	}

	// -------- selection --------

	toggleRow(id: number): void {
		this.selected = this.selected.includes(id)
			? this.selected.filter((value) => value !== id)
			: [...this.selected, id];
	}

	toggleAll(): void {
		this.selected = this.allSelected ? [] : this.items.map((item) => this.itemId(item));
	}

	// -------- bulk delete --------

	async confirmBulkDelete(): Promise<void> {
		const ids = [...this.selected];
		if (ids.length === 0) return;
		this.bulkBusy = true;
		const results = await Promise.allSettled(ids.map((id) => this.api.remove(id)));
		const deleted = results.filter((result) => result.status === 'fulfilled').length;
		const failed = ids.length - deleted;
		if (failed === 0) toasts.success(i18n.t('bulk.deleted', { count: deleted }));
		else if (deleted === 0) toasts.error(i18n.t('bulk.failed', { count: failed }));
		else toasts.info(i18n.t('bulk.partial', { deleted, failed }));

		this.bulkBusy = false;
		this.bulkDeleteOpen = false;
		if (ids.length >= this.items.length && this.currentPage > 1) this.currentPage -= 1;
		await this.load();
		await this.api.references?.();
	}
}
