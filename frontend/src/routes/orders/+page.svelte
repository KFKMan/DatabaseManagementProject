<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { api } from '#lib/api';
	import { describeProblem } from '#lib/problems';
	import Alert from '#lib/components/Alert.svelte';
	import BulkBar from '#lib/components/BulkBar.svelte';
	import ConfirmDelete from '#lib/components/ConfirmDelete.svelte';
	import DensityToggle from '#lib/components/DensityToggle.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import OrderDetailModal from '#lib/components/OrderDetailModal.svelte';
	import OrderWizard from '#lib/components/OrderWizard.svelte';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import Pagination from '#lib/components/Pagination.svelte';
	import SelectBox from '#lib/components/SelectBox.svelte';
	import SortTh from '#lib/components/SortTh.svelte';
	import StatusBadge from '#lib/components/StatusBadge.svelte';
	import { formatDateTime, formatMoney, moneyMeta } from '#lib/format';
	import { i18n } from '#lib/i18n.svelte';
	import { tablePrefs } from '#lib/table-prefs.svelte';
	import { toasts } from '#lib/toast.svelte';
	import type { Customer, Order, OrderDetail, OrderStatus, Product } from '#lib/types';
	import { ORDER_STATUSES } from '#lib/types';

	/** Enough rows for the product picker without paginating a modal. */
	const PRODUCT_PICKER_LIMIT = 100;

	let orders = $state<Order[]>([]);
	let total = $state(0);
	let currentPage = $state(1);
	let loading = $state(true);
	let error = $state<string | null>(null);

	let status = $state<OrderStatus | ''>('');
	/** `null` means "every customer"; the picker is filled by `loadReference`. */
	let customerId = $state<number | null>(null);
	type OrderSortField = 'date' | 'customer' | 'total';
	type OrderSortKey =
		'newest' | 'oldest' | 'total_desc' | 'total_asc' | 'customer' | 'customer_desc';
	let sortField = $state<OrderSortField>('date');
	let sortDir = $state<'asc' | 'desc'>('desc');

	/** Table column + direction → the sort key `/api/orders` understands. */
	const SORT_KEYS: Record<OrderSortField, Record<'asc' | 'desc', OrderSortKey>> = {
		date: { asc: 'oldest', desc: 'newest' },
		total: { asc: 'total_asc', desc: 'total_desc' },
		customer: { asc: 'customer', desc: 'customer_desc' }
	};
	let sort = $derived<OrderSortKey>(SORT_KEYS[sortField][sortDir]);
	let search = $state('');
	let searchTimer: ReturnType<typeof setTimeout> | undefined;

	let customers = $state<Customer[]>([]);
	let products = $state<Product[]>([]);

	let detail = $state<OrderDetail | null>(null);
	let detailOpen = $state(false);
	let detailLoading = $state(false);
	let statusSaving = $state(false);
	/**
	 * The status select's own value. It is reset from the loaded order when a
	 * change fails (a rejected reopen), because Svelte would otherwise keep
	 * showing the refused status while the badge still shows the old one.
	 */
	let statusDraft = $state<OrderStatus | ''>('');

	let createOpen = $state(false);

	let deleteTarget = $state<Order | null>(null);
	let deleting = $state(false);

	let selected = $state<number[]>([]);
	let bulkBusy = $state(false);
	let bulkStatus = $state<OrderStatus | ''>('');
	let bulkDeleteOpen = $state(false);
	let allSelected = $derived(orders.length > 0 && selected.length === orders.length);
	let someSelected = $derived(selected.length > 0 && !allSelected);

	/**
	 * Monotonic token: only the newest request may write state. Typing quickly
	 * starts several debounced requests, and without this an older, slower
	 * response could overwrite the table with stale results.
	 */
	let loadToken = 0;

	async function load(): Promise<void> {
		const token = ++loadToken;
		loading = true;
		error = null;
		try {
			const result = await api.orders({
				status,
				customer_id: customerId ?? undefined,
				sort,
				search: search.trim() || undefined,
				page: currentPage,
				per_page: tablePrefs.pageSize
			});
			if (token !== loadToken) return;
			orders = result.items;
			total = result.total;
			selected = [];
		} catch (cause) {
			if (token !== loadToken) return;
			error = describeProblem(cause);
		} finally {
			if (token === loadToken) loading = false;
		}
	}

	async function loadReference(): Promise<void> {
		try {
			const [customerPage, productPage] = await Promise.all([
				api.customers({ per_page: 100 }),
				api.products({ sort: 'name', per_page: PRODUCT_PICKER_LIMIT })
			]);
			customers = customerPage.items;
			products = productPage.items;
		} catch (cause) {
			toasts.error(describeProblem(cause));
		}
	}

	function onSearchInput(): void {
		currentPage = 1;
		clearTimeout(searchTimer);
		searchTimer = setTimeout(load, 300);
	}

	function applyFilters(): void {
		currentPage = 1;
		load();
	}

	function toggleSort(field: string): void {
		if (sortField === field) {
			sortDir = sortDir === 'asc' ? 'desc' : 'asc';
		} else {
			sortField = field as OrderSortField;
			// Dates and totals are most useful largest-first; names A→Z.
			sortDir = field === 'customer' ? 'asc' : 'desc';
		}
		currentPage = 1;
		load();
	}

	function clearFilters(): void {
		clearTimeout(searchTimer);
		search = '';
		status = '';
		customerId = null;
		sortField = 'date';
		sortDir = 'desc';
		currentPage = 1;
		load();
	}

	function toggleRow(id: number): void {
		selected = selected.includes(id) ? selected.filter((value) => value !== id) : [...selected, id];
	}

	function toggleAll(): void {
		selected = allSelected ? [] : orders.map((order) => order.id);
	}

	async function applyBulkStatus(): Promise<void> {
		const next = bulkStatus;
		if (!next || selected.length === 0) return;
		const ids = [...selected];
		bulkBusy = true;
		const results = await Promise.allSettled(ids.map((id) => api.setOrderStatus(id, next)));
		const updated = results.filter((result) => result.status === 'fulfilled').length;
		const failed = ids.length - updated;
		if (failed === 0) toasts.success(i18n.t('bulk.statusUpdated', { count: updated }));
		else if (updated === 0) toasts.error(i18n.t('bulk.failed', { count: failed }));
		else toasts.info(i18n.t('bulk.statusPartial', { updated, failed }));

		bulkStatus = '';
		bulkBusy = false;
		// Cancelling or reopening moves stock, so the product picker must
		// refresh just like it does after a single status change.
		await Promise.all([load(), loadReference()]);
	}

	async function confirmBulkDelete(): Promise<void> {
		const ids = [...selected];
		if (ids.length === 0) return;
		bulkBusy = true;
		const results = await Promise.allSettled(ids.map((id) => api.deleteOrder(id)));
		const deleted = results.filter((result) => result.status === 'fulfilled').length;
		const failed = ids.length - deleted;
		if (failed === 0) toasts.success(i18n.t('bulk.deleted', { count: deleted }));
		else if (deleted === 0) toasts.error(i18n.t('bulk.failed', { count: failed }));
		else toasts.info(i18n.t('bulk.partial', { deleted, failed }));

		// Close the detail panel when the order it shows is gone; a failed
		// delete keeps it open so the user can retry.
		const deletedIds = new Set(ids.filter((_, index) => results[index].status === 'fulfilled'));
		if (detail && deletedIds.has(detail.id)) {
			detailOpen = false;
			detail = null;
		}

		bulkBusy = false;
		bulkDeleteOpen = false;
		if (ids.length >= orders.length && currentPage > 1) currentPage -= 1;
		// Deleting a live order returns its units to the shelf.
		await Promise.all([load(), loadReference()]);
	}

	/** Same guard as the table: a slow response may not replace a newer one. */
	let detailToken = 0;

	async function openDetail(id: number): Promise<void> {
		const token = ++detailToken;
		detailOpen = true;
		detailLoading = true;
		detail = null;
		try {
			const loaded = await api.order(id);
			if (token === detailToken) {
				detail = loaded;
				statusDraft = loaded.status;
			}
		} catch (cause) {
			if (token !== detailToken) return;
			detailOpen = false;
			toasts.error(describeProblem(cause));
		} finally {
			if (token === detailToken) detailLoading = false;
		}
	}

	function closeDetail(): void {
		if (statusSaving) return;
		detailOpen = false;
	}

	async function changeStatus(next: OrderStatus): Promise<void> {
		if (!detail || detail.status === next) {
			statusDraft = detail?.status ?? '';
			return;
		}
		statusSaving = true;
		try {
			const updated = await api.setOrderStatus(detail.id, next);
			detail = updated;
			statusDraft = updated.status;
			toasts.success(i18n.t('orders.statusUpdated'));
			// Cancelling or reopening moves stock, so the picker must refresh.
			await Promise.all([load(), loadReference()]);
		} catch (cause) {
			// Put the select back on the stored status: the request was refused.
			statusDraft = detail.status;
			toasts.error(describeProblem(cause));
		} finally {
			statusSaving = false;
		}
	}

	function openCreate(): void {
		createOpen = true;
	}

	/**
	 * The wizard owns its own form, validation and API call; all this page
	 * has to do afterwards is refetch the table and the picker references.
	 */
	async function afterCreate(): Promise<void> {
		currentPage = 1;
		await Promise.all([load(), loadReference()]);
	}

	async function confirmDelete(): Promise<void> {
		const order = deleteTarget;
		if (!order) return;
		deleting = true;
		try {
			await api.deleteOrder(order.id);
			deleteTarget = null;
			if (detail?.id === order.id) {
				detailOpen = false;
				detail = null;
			}
			toasts.success(i18n.t('orders.deleted'));
			if (orders.length === 1 && currentPage > 1) currentPage -= 1;
			// Deleting a live order returns its units to the shelf.
			await loadReference();
			await load();
		} catch (cause) {
			toasts.error(describeProblem(cause));
		} finally {
			deleting = false;
		}
	}

	onMount(async () => {
		tablePrefs.init();
		const initialSearch = page.url.searchParams.get('search');
		if (initialSearch) search = initialSearch;

		await Promise.all([load(), loadReference()]);

		const initialOrder = Number(page.url.searchParams.get('order'));
		if (Number.isInteger(initialOrder) && initialOrder > 0) openDetail(initialOrder);
		if (page.url.searchParams.get('new') === '1') openCreate();
	});
</script>

<div class="animate-fade-up space-y-5">
	<PageHeader title={i18n.t('orders.title')}>
		{#snippet actions()}
			<button type="button" class="btn btn-primary" onclick={openCreate}>
				<Icon name="plus" class="size-4" />
				{i18n.t('orders.new')}
			</button>
		{/snippet}
	</PageHeader>

	{#if error}
		<Alert message={error} onretry={load} />
	{/if}

	<section class="card overflow-hidden">
		<div class="flex flex-col gap-3 border-b border-slate-100 p-4 lg:flex-row lg:items-center">
			<div class="relative flex-1 lg:max-w-sm">
				<Icon
					name="search"
					class="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-slate-500"
				/>
				<input
					type="search"
					class="input pl-9"
					placeholder={i18n.t('orders.searchPlaceholder')}
					aria-label={i18n.t('common.search')}
					bind:value={search}
					oninput={onSearchInput}
				/>
			</div>

			<div class="flex flex-wrap items-center gap-2 lg:ml-auto">
				<span class="mr-1 hidden text-xs font-medium text-slate-500 tabular-nums md:inline">
					{i18n.t('table.records', { count: total })}
				</span>
				<select
					class="input w-full py-2 text-xs sm:w-auto sm:min-w-40"
					aria-label={i18n.t('orders.statusFilter')}
					bind:value={status}
					onchange={applyFilters}
				>
					<option value="">{i18n.t('orders.allStatuses')}</option>
					{#each ORDER_STATUSES as value (value)}
						<option {value}>{i18n.t(`status.${value}`)}</option>
					{/each}
				</select>

				<select
					class="input w-full py-2 text-xs sm:w-auto sm:max-w-48 sm:min-w-40"
					aria-label={i18n.t('orders.customerFilter')}
					value={customerId ?? ''}
					onchange={(event) => {
						customerId = event.currentTarget.value ? Number(event.currentTarget.value) : null;
						applyFilters();
					}}
				>
					<option value="">{i18n.t('orders.allCustomers')}</option>
					{#each customers as customer (customer.id)}
						<option value={customer.id}>{customer.last_name} {customer.first_name}</option>
					{/each}
				</select>

				<DensityToggle />

				{#if search || status || customerId !== null || sortField !== 'date' || sortDir !== 'desc'}
					<button type="button" class="btn btn-ghost px-2.5 py-2 text-xs" onclick={clearFilters}>
						<Icon name="close" class="size-3.5" />
						{i18n.t('common.clear')}
					</button>
				{/if}
			</div>
		</div>

		{#if loading && orders.length === 0}
			<div class="space-y-2 p-4">
				{#each Array(6) as _, index (index)}
					<div class="skeleton h-12 w-full"></div>
				{/each}
			</div>
		{:else if orders.length === 0}
			<EmptyState icon="cart" title={i18n.t('orders.empty')} hint={i18n.t('orders.emptyHint')}>
				{#snippet action()}
					<button type="button" class="btn btn-primary" onclick={openCreate}>
						<Icon name="plus" class="size-4" />
						{i18n.t('orders.new')}
					</button>
				{/snippet}
			</EmptyState>
		{:else}
			<div
				class="table-scroll table-sticky"
				class:table-compact={tablePrefs.density === 'compact'}
				class:opacity-60={loading}
				role="region"
				aria-busy={loading}
				aria-label={i18n.t('orders.title')}
			>
				<table class="w-full min-w-[620px] border-collapse md:min-w-[860px]">
					<thead class="bg-slate-50/80">
						<tr>
							<th class="table-th w-10 pr-0">
								<SelectBox
									checked={allSelected}
									indeterminate={someSelected}
									label={i18n.t('table.selectAll')}
									onchange={toggleAll}
								/>
							</th>
							<th class="table-th">{i18n.t('orders.table.order')}</th>
							<SortTh
								label={i18n.t('orders.table.customer')}
								field="customer"
								sort={sortField}
								dir={sortDir}
								onsort={toggleSort}
							/>
							<SortTh
								label={i18n.t('orders.table.date')}
								field="date"
								sort={sortField}
								dir={sortDir}
								onsort={toggleSort}
								class="hidden md:table-cell"
							/>
							<th class="table-th">{i18n.t('orders.table.status')}</th>
							<th class="table-th hidden text-center lg:table-cell"
								>{i18n.t('orders.table.items')}</th
							>
							<SortTh
								label={i18n.t('orders.table.total')}
								field="total"
								sort={sortField}
								dir={sortDir}
								onsort={toggleSort}
								align="right"
							/>
							<th class="table-th text-right">{i18n.t('common.actions')}</th>
						</tr>
					</thead>
					<tbody class="divide-y divide-slate-100">
						{#each orders as order, index (order.id)}
							<tr
								class="table-row transition-colors duration-150 hover:bg-brand-50/50"
								style="--row: {index}"
								data-selected={selected.includes(order.id)}
							>
								<td class="table-td w-10 pr-0">
									<SelectBox
										checked={selected.includes(order.id)}
										label={i18n.t('table.selectRow', { name: `#${order.id}` })}
										onchange={() => toggleRow(order.id)}
									/>
								</td>
								<td class="table-td">
									<button
										type="button"
										class="font-semibold text-brand-700 hover:text-brand-800 hover:underline"
										onclick={() => openDetail(order.id)}
									>
										#{order.id}
									</button>
								</td>
								<td class="table-td">
									<p class="font-medium text-slate-900">
										{order.customer_first_name}
										{order.customer_last_name}
									</p>
									<p class="text-xs text-slate-500">{order.customer_email}</p>
								</td>
								<td class="table-td hidden whitespace-nowrap text-slate-500 md:table-cell">
									{formatDateTime(order.order_date, i18n.locale)}
								</td>
								<td class="table-td"><StatusBadge status={order.status} /></td>
								<td class="table-td hidden text-center lg:table-cell">
									<span class="chip">{order.item_count}</span>
								</td>
								<td class="table-td text-right font-semibold text-slate-900">
									{formatMoney(order.total_amount_minor, moneyMeta(order), i18n.locale)}
								</td>
								<td class="table-td">
									<div class="flex items-center justify-end gap-1">
										<button
											type="button"
											class="btn-icon"
											title={i18n.t('common.view')}
											aria-label={`${i18n.t('common.view')}: #${order.id}`}
											onclick={() => openDetail(order.id)}
										>
											<Icon name="arrowUpRight" class="size-4" />
										</button>
										<button
											type="button"
											class="btn-icon hover:bg-rose-50 hover:text-rose-600"
											title={i18n.t('common.delete')}
											aria-label={`${i18n.t('common.delete')}: #${order.id}`}
											onclick={() => (deleteTarget = order)}
										>
											<Icon name="trash" class="size-4" />
										</button>
									</div>
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>

			<Pagination
				page={currentPage}
				perPage={tablePrefs.pageSize}
				{total}
				onpage={(next) => {
					currentPage = next;
					load();
				}}
				onperpage={(size) => {
					tablePrefs.setPageSize(size);
					currentPage = 1;
					load();
				}}
			/>
		{/if}
	</section>
</div>

<OrderDetailModal
	open={detailOpen}
	{detail}
	loading={detailLoading}
	{statusDraft}
	{statusSaving}
	onclose={closeDetail}
	onstatus={changeStatus}
	ondelete={() => {
		if (detail) deleteTarget = detail;
	}}
/>

<OrderWizard bind:open={createOpen} {customers} {products} oncreated={afterCreate} />

<ConfirmDelete
	open={deleteTarget !== null}
	title={i18n.t('orders.deleteTitle')}
	message={i18n.t('orders.deleteMessage', { id: deleteTarget?.id ?? '' })}
	busy={deleting}
	onclose={() => (deleteTarget = null)}
	onconfirm={confirmDelete}
/>

<BulkBar count={selected.length} onclear={() => (selected = [])}>
	<select
		class="bulk-select"
		aria-label={i18n.t('bulk.statusPlaceholder')}
		bind:value={bulkStatus}
		disabled={bulkBusy}
		onchange={applyBulkStatus}
	>
		<option value="" disabled>{i18n.t('bulk.statusPlaceholder')}</option>
		{#each ORDER_STATUSES as value (value)}
			<option {value}>{i18n.t(`status.${value}`)}</option>
		{/each}
	</select>
	<button
		type="button"
		class="bulk-btn bulk-btn-danger"
		disabled={bulkBusy}
		onclick={() => (bulkDeleteOpen = true)}
	>
		{#if bulkBusy}
			<Icon name="refresh" class="size-3.5 animate-spin" />
		{:else}
			<Icon name="trash" class="size-3.5" />
		{/if}
		{i18n.t('bulk.delete')}
	</button>
</BulkBar>

<ConfirmDelete
	open={bulkDeleteOpen}
	title={i18n.t('bulk.deleteTitle')}
	message={i18n.t('bulk.deleteMessage', { count: selected.length })}
	busy={bulkBusy}
	onclose={() => (bulkDeleteOpen = false)}
	onconfirm={confirmBulkDelete}
/>
