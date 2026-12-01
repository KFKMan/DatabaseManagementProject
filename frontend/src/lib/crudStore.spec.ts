import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiProblem } from './api';
import { SEARCH_DEBOUNCE_MS } from './constants';
import { CrudStore, type CrudApi, type CrudForm } from './crudStore.svelte';
import { toasts } from './toast.svelte';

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

function keyEvent(init: { key: string; metaKey?: boolean; ctrlKey?: boolean }) {
	let prevented = false;
	return {
		...init,
		preventDefault: () => {
			prevented = true;
		},
		get defaultPrevented() {
			return prevented;
		}
	} as unknown as KeyboardEvent;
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

	afterEach(() => {
		vi.useRealTimers();
		vi.restoreAllMocks();
	});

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

	it('onSearchInput resets the page and reloads once after the debounce', async () => {
		vi.useFakeTimers();
		await store.load();
		store.search = 'Alpha';
		store.onSearchInput();

		expect(store.currentPage).toBe(1);
		expect(api.list).toHaveBeenCalledTimes(1);
		await vi.advanceTimersByTimeAsync(SEARCH_DEBOUNCE_MS);
		expect(api.list).toHaveBeenCalledTimes(2);
	});

	it('toggleSort flips direction on the active field', async () => {
		await store.load();
		store.currentSortField = 'name';

		store.toggleSort('name');
		expect(store.sortDir).toBe('desc');
		store.toggleSort('name');
		expect(store.sortDir).toBe('asc');
	});

	it('toggleSort starts ascending on a newly chosen field', async () => {
		await store.load();
		store.currentSortField = 'name';

		store.toggleSort('email');
		expect(store.currentSortField).toBe('email');
		expect(store.sortDir).toBe('asc');

		store.toggleSort('email');
		expect(store.sortDir).toBe('desc');

		store.toggleSort('name');
		expect(store.currentSortField).toBe('name');
		expect(store.sortDir).toBe('asc');
	});

	it('openCreate clears form and opens modal', () => {
		store.form = { name: 'Dirty' };
		store.openCreate();
		expect(store.editing).toBeNull();
		expect(store.form).toEqual({ name: '' });
		expect(store.modalOpen).toBe(true);
		expect(store.fieldErrors).toEqual({});
	});

	it('openEdit loads item into form', async () => {
		store.items = [{ id: 7, name: 'Existing' }];
		await store.openEdit(store.items[0]);
		expect(store.editing).toEqual({ id: 7, name: 'Existing' });
		expect(store.form).toEqual({ name: 'Existing' });
		expect(store.modalOpen).toBe(true);
	});

	it('openEdit replaces the list row with the fresh detail', async () => {
		api.detail = vi.fn(async () => ({ id: 7, name: 'Fresh' }));
		await store.openEdit({ id: 7, name: 'Stale' });

		expect(api.detail).toHaveBeenCalledWith(7);
		expect(store.editing).toEqual({ id: 7, name: 'Fresh' });
		expect(store.form).toEqual({ name: 'Fresh' });
	});

	it('openEdit keeps the row when the detail request fails', async () => {
		api.detail = vi.fn(async () => {
			throw new ApiProblem(500, { detail: 'down' });
		});
		await store.openEdit({ id: 7, name: 'Row snapshot' });

		expect(store.modalOpen).toBe(true);
		expect(store.form).toEqual({ name: 'Row snapshot' });
	});

	it('does not let a stale detail response overwrite a newer edit', async () => {
		let resolveFirst: ((item: TestItem) => void) | undefined;
		const firstDetail = new Promise<TestItem>((resolve) => {
			resolveFirst = resolve;
		});
		api.detail = vi.fn((id: number) =>
			id === 1 ? firstDetail : Promise.resolve({ id: 2, name: 'Second fresh' })
		);

		const firstOpen = store.openEdit({ id: 1, name: 'First' });
		await store.openEdit({ id: 2, name: 'Second' });
		resolveFirst?.({ id: 1, name: 'First fresh' });
		await firstOpen;

		expect(store.editing).toEqual({ id: 2, name: 'Second fresh' });
		expect(store.form).toEqual({ name: 'Second fresh' });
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
		await store.openEdit(existing);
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

	// ------------------------------------------------------------------
	// Behaviour around the happy path: shortcuts, server field errors,
	// stale failures, page rollback and the three bulk outcomes.
	// ------------------------------------------------------------------

	it('starts with no rows selected', () => {
		expect(store.allSelected).toBe(false);
		expect(store.someSelected).toBe(false);
	});

	it('clearSearch resets the page and reloads', async () => {
		await store.load();
		store.search = 'Alpha';
		store.currentPage = 3;
		store.clearSearch();
		expect(store.search).toBe('');
		expect(store.currentPage).toBe(1);
		await vi.waitFor(() => expect(api.list).toHaveBeenCalledTimes(2));
	});

	it('Escape closes the modal and Mod+Enter submits only while it is open', async () => {
		const submit = vi.fn();
		store.onSubmitShortcut = submit;
		store.modalOpen = true;

		const escape = keyEvent({ key: 'Escape' });
		store.handleKeydown(escape);
		expect(store.modalOpen).toBe(false);

		const enterWhileClosed = keyEvent({ key: 'Enter', metaKey: true });
		store.handleKeydown(enterWhileClosed);
		expect(submit).not.toHaveBeenCalled();
		expect(enterWhileClosed.defaultPrevented).toBe(false);

		store.modalOpen = true;
		const enter = keyEvent({ key: 'Enter', ctrlKey: true });
		store.handleKeydown(enter);
		expect(submit).toHaveBeenCalledTimes(1);
		expect(enter.defaultPrevented).toBe(true);

		// An unrelated key must not close or submit anything.
		store.handleKeydown(keyEvent({ key: 'a' }));
		expect(store.modalOpen).toBe(true);
	});

	it('keeps the modal open and shows the server field error on a 422', async () => {
		const error = vi.spyOn(toasts, 'error').mockImplementation(() => {});
		vi.mocked(api.create).mockRejectedValueOnce(
			new ApiProblem(422, { detail: 'This name is already used', field: 'name' })
		);
		store.openCreate();
		store.form = { name: 'Duplicate' };

		await store.submit(
			{ preventDefault: vi.fn() } as unknown as SubmitEvent,
			() => 'items.created',
			() => 'items.updated'
		);

		expect(store.fieldErrors.name).toContain('This name is already used');
		expect(store.modalOpen).toBe(true);
		expect(store.saving).toBe(false);
		expect(error).toHaveBeenCalled();
	});

	it('reports a general API failure without inventing a field', async () => {
		const error = vi.spyOn(toasts, 'error').mockImplementation(() => {});
		vi.mocked(api.create).mockRejectedValueOnce(new ApiProblem(500, { detail: 'down' }));
		store.openCreate();
		store.form = { name: 'Valid' };

		await store.submit(
			{ preventDefault: vi.fn() } as unknown as SubmitEvent,
			() => 'items.created',
			() => 'items.updated'
		);

		expect(store.fieldErrors).toEqual({});
		expect(store.modalOpen).toBe(true);
		expect(error).toHaveBeenCalled();
	});

	it('warns about invalid input before calling the API', async () => {
		const error = vi.spyOn(toasts, 'error').mockImplementation(() => {});
		store.openCreate();
		store.form = { name: '   ' };

		await store.submit(
			{ preventDefault: vi.fn() } as unknown as SubmitEvent,
			() => 'items.created',
			() => 'items.updated'
		);

		expect(api.create).not.toHaveBeenCalled();
		expect(store.fieldErrors.name).toBe('validation.required');
		expect(error).toHaveBeenCalledTimes(1);
	});

	it('refreshes reference data after a successful create and update', async () => {
		const references = vi.fn(async () => {});
		api.references = references;
		store.openCreate();
		store.form = { name: 'New' };
		await store.submit(
			{ preventDefault: vi.fn() } as unknown as SubmitEvent,
			() => 'items.created',
			() => 'items.updated'
		);
		expect(references).toHaveBeenCalledTimes(1);

		await store.openEdit({ id: 1, name: 'Alpha' });
		store.form = { name: 'Changed' };
		await store.submit(
			{ preventDefault: vi.fn() } as unknown as SubmitEvent,
			() => 'items.created',
			() => 'items.updated'
		);
		expect(references).toHaveBeenCalledTimes(2);
	});

	it('ignores a stale failure that arrives after a newer load', async () => {
		let rejectFirst: ((reason: unknown) => void) | undefined;
		vi.mocked(api.list)
			.mockImplementationOnce(
				() =>
					new Promise((_resolve, reject) => {
						rejectFirst = reject;
					})
			)
			.mockResolvedValueOnce({ items: [], total: 0, page: 1, per_page: 10 });

		const first = store.load();
		const second = store.load();
		await second;
		rejectFirst?.(new Error('late failure'));
		await first;

		expect(store.error).toBeNull();
		expect(store.loading).toBe(false);
	});

	it('rolls back a page after deleting the only row on it', async () => {
		vi.mocked(api.list).mockResolvedValue({
			items: [{ id: 1, name: 'Alpha' }],
			total: 1,
			page: 2,
			per_page: 10
		});
		await store.load();
		store.currentPage = 2;
		store.deleteTarget = { id: 1, name: 'Alpha' };
		await store.confirmDelete();
		expect(store.currentPage).toBe(1);
	});

	it('keeps the delete target and reports a failed delete', async () => {
		const error = vi.spyOn(toasts, 'error').mockImplementation(() => {});
		vi.mocked(api.remove).mockRejectedValueOnce(new ApiProblem(409, { detail: 'in use' }));
		const target = { id: 2, name: 'Beta' };
		store.deleteTarget = target;
		await store.confirmDelete();
		expect(store.deleteTarget).toEqual(target);
		expect(store.deleting).toBe(false);
		expect(error).toHaveBeenCalled();
	});

	it('does nothing on an empty bulk selection', async () => {
		await store.confirmBulkDelete();
		expect(api.remove).not.toHaveBeenCalled();
		expect(store.bulkBusy).toBe(false);
	});

	it('reports a completely failed bulk delete and still refreshes', async () => {
		const error = vi.spyOn(toasts, 'error').mockImplementation(() => {});
		vi.mocked(api.remove).mockRejectedValue(new Error('down'));
		await store.load();
		store.selected = [1, 2];
		store.bulkDeleteOpen = true;
		await store.confirmBulkDelete();
		expect(error).toHaveBeenCalled();
		expect(store.bulkBusy).toBe(false);
		expect(store.bulkDeleteOpen).toBe(false);
		expect(api.list).toHaveBeenCalledTimes(2);
	});

	it('reports a partially successful bulk delete', async () => {
		const info = vi.spyOn(toasts, 'info').mockImplementation(() => {});
		vi.mocked(api.remove).mockResolvedValueOnce(undefined).mockRejectedValueOnce(new Error('nope'));
		await store.load();
		store.selected = [1, 2];
		await store.confirmBulkDelete();
		expect(info).toHaveBeenCalledTimes(1);
	});

	it('refreshes references and rolls back the page after a bulk delete', async () => {
		const references = vi.fn(async () => {});
		api.references = references;
		vi.mocked(api.list).mockResolvedValue({
			items: [{ id: 1, name: 'Alpha' }],
			total: 1,
			page: 2,
			per_page: 10
		});
		await store.load();
		store.currentPage = 2;
		store.selected = [1];
		await store.confirmBulkDelete();
		expect(references).toHaveBeenCalledTimes(1);
		expect(store.currentPage).toBe(1);
	});

	it('reloads when the sort changes', async () => {
		await store.load();
		store.toggleSort('name');
		await vi.waitFor(() => expect(api.list).toHaveBeenCalledTimes(2));
	});
});
