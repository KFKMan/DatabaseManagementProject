<script lang="ts">
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api';
	import Alert from '#lib/components/Alert.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import StatusBadge from '#lib/components/StatusBadge.svelte';
	import { currency } from '#lib/currency.svelte';
	import {
		formatDateTime,
		formatMoney,
		formatMoneyInput,
		formatNumber,
		moneyMeta
	} from '#lib/format';
	import { i18n } from '#lib/i18n.svelte';
	import { describeProblem } from '#lib/problems';
	import { toasts } from '#lib/toast.svelte';
	import type { CategorySales, OrderSearchQuery, OrderSearchRow, TopCustomer } from '#lib/types';
	import { ORDER_STATUSES } from '#lib/types';

	let sales = $state<CategorySales[]>([]);
	let topCustomers = $state<TopCustomer[]>([]);
	let summaryLoading = $state(true);
	let summaryError = $state<string | null>(null);

	let searchForm = $state<OrderSearchQuery>({
		search: '',
		status: '',
		from: '',
		to: ''
	});
	let resultSort = $state<
		'newest' | 'oldest' | 'customer' | 'product' | 'total_desc' | 'total_asc'
	>('newest');
	/** Mirrors the server's search cap; results beyond it are not returned. */
	const RESULT_LIMIT = 1000;
	let results = $state<OrderSearchRow[]>([]);
	let sortedResults = $derived.by(() => {
		const rows = [...results];
		const compareText = (left: string, right: string) => left.localeCompare(right, i18n.locale);
		switch (resultSort) {
			case 'oldest':
				return rows.sort((a, b) => a.order_date.localeCompare(b.order_date));
			case 'customer':
				return rows.sort((a, b) =>
					compareText(
						`${a.customer_last_name} ${a.customer_first_name}`,
						`${b.customer_last_name} ${b.customer_first_name}`
					)
				);
			case 'product':
				return rows.sort((a, b) => compareText(a.product_name, b.product_name));
			case 'total_desc':
				return rows.sort((a, b) => b.line_total_minor - a.line_total_minor);
			case 'total_asc':
				return rows.sort((a, b) => a.line_total_minor - b.line_total_minor);
			default:
				return rows.sort((a, b) => b.order_date.localeCompare(a.order_date));
		}
	});
	let searched = $state(false);
	let searching = $state(false);
	let searchError = $state<string | null>(null);
	/**
	 * Only the newest search may write state. A slow response that arrives
	 * after the user has cleared the form must not repopulate the table.
	 */
	let searchToken = 0;

	let revenueTotal = $derived(sales.reduce((sum, row) => sum + row.revenue_minor, 0));
	let unitsTotal = $derived(sales.reduce((sum, row) => sum + row.units_sold, 0));
	let topSpend = $derived(topCustomers[0]?.total_spent_minor ?? 0);

	async function loadSummary(): Promise<void> {
		summaryLoading = true;
		summaryError = null;
		try {
			const [salesRows, customerRows] = await Promise.all([
				api.salesByCategory(),
				api.topCustomers()
			]);
			sales = salesRows;
			topCustomers = customerRows;
		} catch (cause) {
			summaryError = describeProblem(cause);
		} finally {
			summaryLoading = false;
		}
	}

	async function runSearch(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		const token = ++searchToken;
		searching = true;
		searchError = null;
		try {
			const rows = await api.searchOrders(searchForm);
			if (token !== searchToken) return;
			results = rows;
			searched = true;
		} catch (cause) {
			if (token !== searchToken) return;
			searchError = describeProblem(cause);
		} finally {
			if (token === searchToken) searching = false;
		}
	}

	function clearSearch(): void {
		searchToken += 1;
		searching = false;
		searchForm = { search: '', status: '', from: '', to: '' };
		resultSort = 'newest';
		results = [];
		searched = false;
		searchError = null;
	}

	/** True when at least one filter box holds a value. */
	let filtersActive = $derived(
		!!(searchForm.search || searchForm.status || searchForm.from || searchForm.to)
	);

	/**
	 * Download the current result set as CSV (comma-separated, UTF-8 BOM so
	 * Excel opens Turkish characters correctly). The amounts are exported as
	 * plain dot-decimal numbers so spreadsheet software can aggregate them.
	 */
	function exportCsv(): void {
		if (sortedResults.length === 0) return;
		const header = [
			'order_id',
			'order_date',
			'status',
			'customer',
			'customer_email',
			'product',
			'category',
			'supplier',
			'quantity',
			'unit_price',
			'line_total',
			'currency'
		];
		const escape = (value: string): string =>
			/[",\n;]/.test(value) ? `"${value.replaceAll('"', '""')}"` : value;
		const lines = [header.join(',')];
		for (const row of sortedResults) {
			// A search may span several currencies, so every row brings its own
			// scale. `formatMoneyInput` keeps the conversion integer-only.
			const meta = moneyMeta(row);
			lines.push(
				[
					row.order_id,
					row.order_date,
					row.status,
					`${row.customer_first_name} ${row.customer_last_name}`,
					row.customer_email,
					row.product_name,
					row.product_category,
					row.product_supplier,
					row.quantity,
					formatMoneyInput(row.unit_price_minor, meta.minor_unit),
					formatMoneyInput(row.line_total_minor, meta.minor_unit),
					meta.currency
				]
					.map((value) => escape(String(value)))
					.join(',')
			);
		}
		const blob = new Blob(['\uFEFF', lines.join('\r\n')], { type: 'text/csv;charset=utf-8' });
		const url = URL.createObjectURL(blob);
		const anchor = document.createElement('a');
		anchor.href = url;
		anchor.download = `techmart-orders-${new Date().toISOString().slice(0, 10)}.csv`;
		anchor.click();
		URL.revokeObjectURL(url);
		toasts.success(i18n.t('reports.csvExported'));
	}

	/** "Save as PDF" via the browser's own print dialog. */
	function printReport(): void {
		window.print();
	}

	function share(value: number, total: number): string {
		if (total <= 0) return '0%';
		return `${Math.round((value / total) * 100)}%`;
	}

	function barWidth(value: number): number {
		return Math.max(2, (value / Math.max(1, revenueTotal)) * 100);
	}

	function initials(customer: TopCustomer): string {
		return `${customer.first_name.charAt(0)}${customer.last_name.charAt(0)}`.toUpperCase();
	}

	function rankTone(index: number): string {
		if (index === 0) return 'bg-amber-100 text-amber-800 ring-amber-500/20';
		if (index === 1) return 'bg-slate-200 text-slate-700 ring-slate-400/20';
		if (index === 2) return 'bg-orange-100 text-orange-800 ring-orange-500/20';
		return 'bg-slate-50 text-slate-500 ring-slate-200';
	}

	onMount(loadSummary);
</script>

<div class="animate-fade-up space-y-6">
	<PageHeader title={i18n.t('reports.title')}>
		{#snippet actions()}
			<button
				type="button"
				class="btn btn-secondary"
				onclick={loadSummary}
				disabled={summaryLoading}
			>
				<Icon name="refresh" class="size-4 {summaryLoading ? 'animate-spin' : ''}" />
				{i18n.t('common.refresh')}
			</button>
		{/snippet}
	</PageHeader>

	{#if summaryError}
		<Alert message={summaryError} onretry={loadSummary} />
	{/if}

	<section class="card overflow-hidden">
		<div class="flex items-center gap-3 border-b border-slate-100 px-5 py-4">
			<span
				class="grid size-9 shrink-0 place-items-center rounded-xl bg-brand-50 text-brand-700 ring-1 ring-brand-100 ring-inset"
			>
				<Icon name="search" class="size-4" />
			</span>
			<h3 class="text-sm font-semibold text-slate-900">{i18n.t('reports.multiSearch')}</h3>
		</div>

		<form
			class="grid gap-3 p-4 sm:grid-cols-2 lg:grid-cols-[minmax(0,1fr)_11rem_9rem_9rem_auto]"
			onsubmit={runSearch}
		>
			<div class="relative">
				<Icon
					name="search"
					class="pointer-events-none absolute top-1/2 left-3.5 size-4 -translate-y-1/2 text-slate-400"
				/>
				<input
					type="search"
					class="input pl-10"
					placeholder={i18n.t('reports.searchPlaceholder')}
					aria-label={i18n.t('common.search')}
					bind:value={searchForm.search}
				/>
			</div>
			<select class="input" aria-label={i18n.t('reports.status')} bind:value={searchForm.status}>
				<option value="">{i18n.t('orders.allStatuses')}</option>
				{#each ORDER_STATUSES as value (value)}
					<option {value}>{i18n.t(`status.${value}`)}</option>
				{/each}
			</select>
			<input
				type="date"
				class="input"
				aria-label={i18n.t('reports.fromDate')}
				title={i18n.t('reports.fromDate')}
				max={searchForm.to || undefined}
				bind:value={searchForm.from}
			/>
			<input
				type="date"
				class="input"
				aria-label={i18n.t('reports.toDate')}
				title={i18n.t('reports.toDate')}
				min={searchForm.from || undefined}
				bind:value={searchForm.to}
			/>
			<div class="flex items-center gap-2">
				<button type="submit" class="btn btn-primary flex-1 lg:flex-none" disabled={searching}>
					{#if searching}
						<Icon name="refresh" class="size-4 animate-spin" />
						{i18n.t('common.loading')}
					{:else}
						<Icon name="search" class="size-4" />
						{i18n.t('reports.search')}
					{/if}
				</button>
				{#if filtersActive || searched}
					<button
						type="button"
						class="btn btn-ghost px-3"
						aria-label={i18n.t('common.clear')}
						title={i18n.t('common.clear')}
						onclick={clearSearch}
					>
						<Icon name="close" class="size-4" />
					</button>
				{/if}
			</div>
		</form>
	</section>

	{#if searchError}
		<Alert message={searchError} />
	{/if}

	{#if searched}
		<section class="card overflow-hidden">
			<div
				class="flex flex-wrap items-center justify-between gap-3 border-b border-slate-100 px-5 py-4"
			>
				<div class="flex items-center gap-2.5">
					<h3 class="text-sm font-semibold text-slate-900">{i18n.t('reports.results')}</h3>
					<span
						class="inline-flex items-center rounded-full bg-brand-50 px-2.5 py-0.5 text-xs font-semibold text-brand-700 tabular-nums ring-1 ring-brand-100 ring-inset"
					>
						{results.length}
					</span>
				</div>
				<select
					class="input w-auto min-w-44 py-1.5 text-xs"
					aria-label={i18n.t('reports.sort')}
					bind:value={resultSort}
				>
					<option value="newest">{i18n.t('orders.sort.newest')}</option>
					<option value="oldest">{i18n.t('orders.sort.oldest')}</option>
					<option value="customer">{i18n.t('orders.sort.customer')}</option>
					<option value="product">{i18n.t('reports.sort.product')}</option>
					<option value="total_desc">{i18n.t('orders.sort.totalDesc')}</option>
					<option value="total_asc">{i18n.t('orders.sort.totalAsc')}</option>
				</select>
				<div class="no-print flex items-center gap-2">
					<button
						type="button"
						class="btn btn-secondary px-3 py-1.5 text-xs"
						disabled={sortedResults.length === 0}
						onclick={exportCsv}
					>
						<Icon name="download" class="size-3.5" />
						{i18n.t('reports.exportCsv')}
					</button>
					<button
						type="button"
						class="btn btn-secondary px-3 py-1.5 text-xs"
						disabled={sortedResults.length === 0}
						onclick={printReport}
					>
						<Icon name="print" class="size-3.5" />
						{i18n.t('reports.print')}
					</button>
				</div>
			</div>

			{#if results.length >= RESULT_LIMIT}
				<p class="border-b border-amber-100 bg-amber-50 px-5 py-2.5 text-xs text-amber-800">
					{i18n.t('reports.limitHint')}
				</p>
			{/if}

			{#if results.length === 0}
				<EmptyState
					icon="search"
					title={i18n.t('reports.noResults')}
					hint={i18n.t('reports.noResultsHint')}
				/>
			{:else}
				<div
					class="table-scroll"
					role="region"
					aria-busy={searching}
					aria-label={i18n.t('reports.results')}
				>
					<table class="w-full min-w-[1000px] border-collapse">
						<thead class="bg-slate-50/80">
							<tr>
								<th class="table-th">{i18n.t('reports.column.order')}</th>
								<th class="table-th">{i18n.t('reports.column.date')}</th>
								<th class="table-th">{i18n.t('reports.column.customer')}</th>
								<th class="table-th">{i18n.t('reports.column.product')}</th>
								<th class="table-th">{i18n.t('reports.column.category')}</th>
								<th class="table-th">{i18n.t('reports.column.supplier')}</th>
								<th class="table-th text-center">{i18n.t('reports.column.qty')}</th>
								<th class="table-th text-right">{i18n.t('reports.column.lineTotal')}</th>
								<th class="table-th">{i18n.t('orders.table.status')}</th>
							</tr>
						</thead>
						<tbody class="divide-y divide-slate-100">
							{#each sortedResults as row (`${row.order_id}-${row.product_id}`)}
								<tr class="transition-colors duration-150 hover:bg-brand-50/40">
									<td class="table-td">
										<a
											href={resolve(`/orders?order=${row.order_id}`)}
											class="font-semibold text-brand-700 hover:text-brand-800 hover:underline"
										>
											#{row.order_id}
										</a>
									</td>
									<td class="table-td whitespace-nowrap text-slate-500">
										{formatDateTime(row.order_date, i18n.locale)}
									</td>
									<td class="table-td">
										<p class="font-medium text-slate-800">
											{row.customer_first_name}
											{row.customer_last_name}
										</p>
										<p class="text-xs text-slate-500">{row.customer_email}</p>
									</td>
									<td class="table-td font-medium text-slate-800">{row.product_name}</td>
									<td class="table-td">
										<span
											class="inline-flex rounded-full bg-slate-100 px-2.5 py-0.5 text-xs font-medium text-slate-600"
										>
											{row.product_category}
										</span>
									</td>
									<td class="table-td text-slate-600">{row.product_supplier}</td>
									<td class="table-td text-center tabular-nums">{row.quantity}</td>
									<td class="table-td text-right font-semibold text-slate-900 tabular-nums">
										{formatMoney(row.line_total_minor, moneyMeta(row), i18n.locale)}
									</td>
									<td class="table-td"><StatusBadge status={row.status} /></td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
			{/if}
		</section>
	{/if}

	<div class="grid gap-6 lg:grid-cols-5">
		<section class="card overflow-hidden lg:col-span-3">
			<div class="flex items-start justify-between gap-3 border-b border-slate-100 px-5 py-4">
				<div>
					<h3 class="text-sm font-semibold text-slate-900">{i18n.t('reports.salesByCategory')}</h3>
					<p class="mt-0.5 text-xs text-slate-500">{i18n.t('reports.salesHint')}</p>
				</div>
				<span class="chip tabular-nums">
					{formatNumber(unitsTotal, i18n.locale)}
					{i18n.t('reports.unitsSold').toLocaleLowerCase(i18n.locale)}
				</span>
			</div>

			{#if summaryLoading}
				<div class="space-y-4 p-5">
					{#each Array(4) as _, index (index)}
						<div class="space-y-2">
							<div class="skeleton h-4 w-40"></div>
							<div class="skeleton h-2 w-full"></div>
						</div>
					{/each}
				</div>
			{:else if sales.length === 0}
				<EmptyState icon="chart" title={i18n.t('reports.noData')} />
			{:else}
				<div class="stagger space-y-6 p-5">
					{#each sales as row (row.category_id)}
						<div>
							<div class="flex items-baseline justify-between gap-3">
								<span class="truncate text-sm font-medium text-slate-800">
									{row.category_name}
								</span>
								<span class="shrink-0 text-sm font-semibold text-slate-900 tabular-nums">
									{formatMoney(row.revenue_minor, currency.meta(), i18n.locale)}
								</span>
							</div>
							<div class="mt-2 flex items-center gap-3">
								<div class="h-2 flex-1 overflow-hidden rounded-full bg-slate-100">
									<div class="bar" style="--bar-width: {barWidth(row.revenue_minor)}%"></div>
								</div>
								<span class="w-28 shrink-0 text-right text-[11px] text-slate-500 tabular-nums">
									{i18n.t('reports.unitsSold')}: {formatNumber(row.units_sold, i18n.locale)}
								</span>
								<span
									class="w-10 shrink-0 text-right text-[11px] font-semibold text-slate-600 tabular-nums"
								>
									{share(row.revenue_minor, revenueTotal)}
								</span>
							</div>
						</div>
					{/each}
				</div>

				<div
					class="flex items-center justify-between gap-3 border-t border-slate-100 bg-slate-50/60 px-5 py-3"
				>
					<span class="text-xs font-medium text-slate-500">{i18n.t('common.total')}</span>
					<span class="text-sm font-semibold text-slate-900 tabular-nums">
						{formatMoney(revenueTotal, currency.meta(), i18n.locale)}
					</span>
				</div>
			{/if}
		</section>

		<section class="card overflow-hidden lg:col-span-2">
			<div class="border-b border-slate-100 px-5 py-4">
				<h3 class="text-sm font-semibold text-slate-900">{i18n.t('reports.topCustomers')}</h3>
				<p class="mt-0.5 text-xs text-slate-500">{i18n.t('reports.topCustomersHint')}</p>
			</div>

			{#if summaryLoading}
				<div class="space-y-3 p-5">
					{#each Array(4) as _, index (index)}
						<div class="skeleton h-12 w-full"></div>
					{/each}
				</div>
			{:else if topCustomers.length === 0}
				<EmptyState icon="users" title={i18n.t('reports.noData')} />
			{:else}
				<ul class="stagger divide-y divide-slate-100">
					{#each topCustomers as customer, index (customer.customer_id)}
						<li class="flex items-center gap-3 px-5 py-3.5 transition-colors hover:bg-slate-50/70">
							<span
								class="grid size-7 shrink-0 place-items-center rounded-full text-xs font-bold ring-1 ring-inset {rankTone(
									index
								)}"
							>
								{index + 1}
							</span>
							<span
								class="grid size-9 shrink-0 place-items-center rounded-full bg-brand-50 text-xs font-bold text-brand-700 ring-1 ring-brand-100 ring-inset"
							>
								{initials(customer)}
							</span>
							<div class="min-w-0 flex-1">
								<p class="truncate text-sm font-medium text-slate-800">
									{customer.first_name}
									{customer.last_name}
								</p>
								<div class="mt-1 flex items-center gap-2">
									<div class="h-1 flex-1 overflow-hidden rounded-full bg-slate-100">
										<div
											class="bar"
											style="--bar-width: {Math.max(
												4,
												(customer.total_spent_minor / Math.max(1, topSpend)) * 100
											)}%"
										></div>
									</div>
									<span class="shrink-0 text-[11px] text-slate-500">
										{i18n.t('reports.orderCount', { count: customer.order_count })}
									</span>
								</div>
							</div>
							<span class="shrink-0 text-sm font-semibold text-slate-900 tabular-nums">
								{formatMoney(customer.total_spent_minor, currency.meta(), i18n.locale)}
							</span>
						</li>
					{/each}
				</ul>
			{/if}
		</section>
	</div>
</div>
