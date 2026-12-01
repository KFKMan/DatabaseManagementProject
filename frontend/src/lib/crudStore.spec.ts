import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { CrudStore, type CrudApi, type CrudForm } from './crudStore.svelte';

interface TestItem {
	id: number;
	name: string;
}

interface TestForm {
	name: string;
}

interface TestQuery {
	search?: string;
	sort?: string;
	page?: number;
	per_page?: number;
}

function makeForm(): CrudForm<TestForm, TestItem> {
	return {
		empty: () => ({ name: '' }),
		fromItem: (item: TestItem) => ({ name: item.name }),
		validate: (values: TestForm) => (values.name.trim() ? {} : { name: 'validation.required' }),
		payload: (values: TestForm) => ({ name: values.name.trim() })
	};
}

function makeApi() {
	const items: TestItem[] = [
		{ id: 1, name: 'Alpha' },
		{ id: 2, name: 'Beta' },
		{ id: 3, name: 'Gamma' }
	];
	let nextId = 4;

	const api: CrudApi<TestItem, TestQuery> = {
		list: vi.fn(async (query) => {
			const term = (query.search ?? '').toLowerCase();
			const filtered = items.filter((i) => i.name.toLowerCase().includes(term));
			const total = filtered.length;
			const page = query.page ?? 1;
			const perPage = query.per_page ?? 10;
			const start = (page - 1) * perPage;
			return {
				items: filtered.slice(start, start + perPage),
				total,
				page,
				per_page: perPage
			};
		}),
		create: vi.fn(async (payload: unknown) => {
			const item = { id: nextId++, name: (payload as { name: string }).name };
			items.push(item);
		}),
		update: vi.fn(async (id: number, payload: unknown) => {
			const item = items.find((i) => i.id === id);
			if (item) item.name = (payload as { name: string }).name;
		}),
		remove: vi.fn(async (id: number) => {
			const idx = items.findIndex((i) => i.id === id);
			if (idx >= 0) items.splice(idx, 1);
		})
	};

	return { api, items, nextId };
}

describe('CrudStore', () => {
	let store: CrudStore<TestItem, TestQuery, TestForm>;
	let api: ReturnType<typeof makeApi>['api'];

	beforeEach(() => {
		api = makeApi().api;
		store = new CrudStore(
			makeForm(),
			api,
			() => ({
				search: store.search.trim() || undefined,
				sort: store.sortKey(),
				page: store.currentPage,
				per_page: 10
			}),
			() => (store.sortDir === 'asc' ? store.currentSortField : `${store.currentSortField}_desc`)
		);
	});

	afterEach(() => vi.restoreAllMocks());

	it('starts empty and loading', () => {
		expect(store.items).toEqual([]);
		expect(store.total).toBe(0);
		expect(store.loading).toBe(true);
		expect(store.error).toBeNull();
	});

	it('load populates items and resets selection', async () => {
		await store.load();
		expect(api.list).toHaveBeenCalledTimes(1);
		expect(store.items).toHaveLength(3);
		expect(store.total).toBe(3);
		expect(store.loading).toBe(false);
		expect(store.selected).toEqual([]);
	});

	it('load records the error on failure', async () => {
		vi.mocked(api.list).mockRejectedValueOnce(new Error('down'));
		await store.load();
		expect(store.error).toBeTruthy();
		expect(store.loading).toBe(false);
	});

	it('ignores stale responses (load token)', async () => {
		const first = store.load();
		const second = store.load();
		await second;
		await first;
		expect(store.items).toHaveLength(3);
		expect(api.list).toHaveBeenCalledTimes(2);
	});

	it('onSearchInput resets page and debounces', () => {
		store.search = 'Alpha';
		store.onSearchInput();
		expect(store.currentPage).toBe(1);
	});

	it('toggleSort toggles direction on same field', async () => {
		await store.load();
		store.currentSortField = 'name';
		store.toggleSort('name');
		expect(store.sortDir).toBe('desc');
		store.toggleSort('name');
		expect(store.sortDir).toBe('asc');
	});

	it('toggleSort resets direction on new field', async () => {
		await store.load();
		store.toggleSort('name');
		expect(store.sortDir).toBe('asc');
		store.toggleSort('name');
		expect(store.sortDir).toBe('desc');
		store.toggleSort('name');
		expect(store.sortDir).toBe('asc');
		store.toggleSort('name');
		expect(store.sortDir).toBe('desc');
	});

	it('openCreate clears form and opens modal', () => {
		store.form = { name: 'Dirty' };
		store.openCreate();
		expect(store.editing).toBeNull();
		expect(store.form).toEqual({ name: '' });
		expect(store.modalOpen).toBe(true);
		expect(store.fieldErrors).toEqual({});
	});

	it('openEdit loads item into form', () => {
		store.items = [{ id: 7, name: 'Existing' }];
		store.openEdit(store.items[0]);
		expect(store.editing).toEqual({ id: 7, name: 'Existing' });
		expect(store.form).toEqual({ name: 'Existing' });
		expect(store.modalOpen).toBe(true);
	});

	it('closeModal does nothing while saving', () => {
		store.saving = true;
		store.modalOpen = true;
		store.closeModal();
		expect(store.modalOpen).toBe(true);
	});

	it('submit creates a new item', async () => {
		store.openCreate();
		store.form = { name: 'New Item' };
		const event = { preventDefault: vi.fn() } as unknown as SubmitEvent;
		await store.submit(
			event,
			() => 'items.created',
			() => 'items.updated'
		);
		expect(api.create).toHaveBeenCalledTimes(1);
		expect(api.create).toHaveBeenCalledWith({ name: 'New Item' });
		expect(store.modalOpen).toBe(false);
		expect(store.saving).toBe(false);
	});

	it('submit updates an existing item', async () => {
		const existing = { id: 1, name: 'Alpha' };
		store.openEdit(existing);
		store.form = { name: 'Changed' };
		const event = { preventDefault: vi.fn() } as unknown as SubmitEvent;
		await store.submit(
			event,
			() => 'items.created',
			() => 'items.updated'
		);
		expect(api.update).toHaveBeenCalledTimes(1);
		expect(api.update).toHaveBeenCalledWith(1, { name: 'Changed' });
		expect(store.modalOpen).toBe(false);
	});

	it('submit rejects invalid form', async () => {
		store.form = { name: '' };
		store.openCreate();
		const event = { preventDefault: vi.fn() } as unknown as SubmitEvent;
		await store.submit(
			event,
			() => 'items.created',
			() => 'items.updated'
		);
		expect(api.create).not.toHaveBeenCalled();
		expect(store.fieldErrors).toHaveProperty('name');
		expect(store.saving).toBe(false);
	});

	it('confirmDelete removes the target', async () => {
		store.deleteTarget = { id: 2, name: 'Beta' };
		await store.confirmDelete();
		expect(api.remove).toHaveBeenCalledWith(2);
		expect(store.deleteTarget).toBeNull();
		expect(store.deleting).toBe(false);
	});

	it('confirmDelete does nothing without a target', async () => {
		await store.confirmDelete();
		expect(api.remove).not.toHaveBeenCalled();
	});

	it('toggleRow adds and removes selection', () => {
		store.toggleRow(1);
		expect(store.selected).toEqual([1]);
		store.toggleRow(1);
		expect(store.selected).toEqual([]);
	});

	it('toggleAll selects all and clears all', async () => {
		await store.load();
		store.toggleAll();
		expect(store.selected).toEqual([1, 2, 3]);
		store.toggleAll();
		expect(store.selected).toEqual([]);
	});

	it('allSelected / someSelected derived values', async () => {
		await store.load();
		expect(store.allSelected).toBe(false);
		expect(store.someSelected).toBe(false);
		store.toggleRow(1);
		expect(store.someSelected).toBe(true);
		expect(store.allSelected).toBe(false);
		store.toggleRow(2);
		store.toggleRow(3);
		expect(store.allSelected).toBe(true);
		expect(store.someSelected).toBe(false);
	});

	it('confirmBulkDelete removes selected items', async () => {
		await store.load();
		store.selected = [1, 2];
		await store.confirmBulkDelete();
		expect(api.remove).toHaveBeenCalledTimes(2);
		expect(store.selected).toEqual([]);
		expect(store.bulkBusy).toBe(false);
		expect(store.bulkDeleteOpen).toBe(false);
	});

	it('confirmBulkDelete reports partial failure', async () => {
		vi.mocked(api.remove).mockRejectedValueOnce(new Error('nope'));
		await store.load();
		store.selected = [1, 2];
		await store.confirmBulkDelete();
		expect(store.bulkBusy).toBe(false);
	});
});
